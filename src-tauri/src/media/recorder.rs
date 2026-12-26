use std::collections::HashMap;
use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{watch, Mutex};

use crate::error::AppError;
use crate::media::bus::{AudioCodec, MediaBus, MediaFrame, VideoCodec};
use crate::media::mp4_muxer::{
    build_avcc_record, extract_sps_pps_nalus, Mp4AudioTrackConfig, Mp4ClipWriter,
    Mp4VideoTrackConfig,
};
use crate::media::paths::{allocate_unique_file_with_template, resolve_output_dir};
use crate::media::supervisor::MediaManager;
use crate::storage::Database;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingTickEvent {
    pub camera_id: String,
    pub active: bool,
    pub elapsed_secs: u64,
    pub bytes_written: u64,
    pub file_path: String,
}

struct ActiveRecording {
    rec_id: u64,
    file_path: String,
    started_at: Instant,
    stop_tx: watch::Sender<bool>,
    task: tokio::task::JoinHandle<Result<RecordingTickEvent, AppError>>,
}

pub struct RecorderManager {
    db: Arc<Database>,
    active: Arc<Mutex<HashMap<String, ActiveRecording>>>,
    next_id: AtomicU64,
}

type TickEmitter = Arc<dyn Fn(RecordingTickEvent) + Send + Sync>;
type FinishedCallback = Arc<dyn Fn(String) + Send + Sync>;

impl RecorderManager {
    pub fn new(db: Arc<Database>) -> Self {
        Self {
            db,
            active: Arc::new(Mutex::new(HashMap::new())),
            next_id: AtomicU64::new(1),
        }
    }

    pub async fn is_recording(&self, camera_id: &str) -> bool {
        self.active.lock().await.contains_key(camera_id)
    }

    pub async fn start(
        &self,
        app: &AppHandle,
        media: Arc<MediaManager>,
        camera_id: &str,
    ) -> Result<RecordingTickEvent, AppError> {
        let camera = self
            .db
            .get_camera(camera_id)?
            .ok_or_else(|| AppError::NotFound(format!("Camera {camera_id} not found")))?;

        let bus = media.ensure_bus_for_camera(app, camera_id).await?;
        let root = resolve_output_dir(app, &self.db, "recording_dir", "videos")?;
        let template = self.db.get_setting("filename_template").ok().flatten();
        let app_for_emit = app.clone();
        let emit: TickEmitter = Arc::new(move |ev| {
            let _ = app_for_emit.emit("recording:tick", ev);
        });
        let app_for_cleanup = app.clone();
        let on_finished: FinishedCallback = Arc::new(move |cam_id| {
            let app_c = app_for_cleanup.clone();
            let media_c = Arc::clone(&media);
            tokio::spawn(async move {
                media_c.stop_if_unused(&app_c, &cam_id).await;
            });
        });
        self.start_with_bus(
            camera_id,
            &camera.name,
            root,
            template,
            bus,
            emit,
            Some(on_finished),
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn start_with_bus(
        &self,
        camera_id: &str,
        camera_name: &str,
        root: PathBuf,
        template: Option<String>,
        bus: Arc<MediaBus>,
        emit: TickEmitter,
        on_finished: Option<FinishedCallback>,
    ) -> Result<RecordingTickEvent, AppError> {
        // Hold active lock across check, file creation, spawn, and insert so a fast exit cannot race remove before insert.
        let mut guard = self.active.lock().await;
        if guard.contains_key(camera_id) {
            return Err(AppError::Validation(
                "Recording is already active for this camera".into(),
            ));
        }

        let (path, file) =
            allocate_unique_file_with_template(&root, camera_name, "mp4", template.as_deref())?;

        let file_path_str = path.to_string_lossy().into_owned();
        let (stop_tx, stop_rx) = watch::channel(false);
        let rec_id = self.next_id.fetch_add(1, Ordering::Relaxed);

        let initial_tick = RecordingTickEvent {
            camera_id: camera_id.to_string(),
            active: true,
            elapsed_secs: 0,
            bytes_written: 0,
            file_path: file_path_str.clone(),
        };
        emit(initial_tick.clone());

        let active_map = Arc::clone(&self.active);
        let cam_id_clone = camera_id.to_string();
        let cam_name_clone = camera_name.to_string();
        let task = tokio::spawn(async move {
            let res = run_recording_loop(
                emit,
                cam_id_clone.clone(),
                cam_name_clone,
                root,
                template,
                path,
                file,
                bus,
                stop_rx,
            )
            .await;
            let mut active_guard = active_map.lock().await;
            if active_guard
                .get(&cam_id_clone)
                .is_some_and(|r| r.rec_id == rec_id)
            {
                active_guard.remove(&cam_id_clone);
            }
            drop(active_guard);
            if let Some(cb) = on_finished {
                cb(cam_id_clone);
            }
            res
        });

        guard.insert(
            camera_id.to_string(),
            ActiveRecording {
                rec_id,
                file_path: file_path_str,
                started_at: Instant::now(),
                stop_tx,
                task,
            },
        );

        Ok(initial_tick)
    }

    pub async fn stop(&self, camera_id: &str) -> Result<RecordingTickEvent, AppError> {
        let handle = self.active.lock().await.remove(camera_id);
        let Some(rec) = handle else {
            return Err(AppError::NotFound(format!(
                "No active recording for camera {camera_id}"
            )));
        };
        let elapsed = rec.started_at.elapsed().as_secs();
        let fallback_path = rec.file_path.clone();
        let _ = rec.stop_tx.send(true);
        match rec.task.await {
            Ok(Ok(tick)) => Ok(tick),
            Ok(Err(e)) => Err(e),
            Err(_) => Ok(RecordingTickEvent {
                camera_id: camera_id.to_string(),
                active: false,
                elapsed_secs: elapsed,
                bytes_written: 0,
                file_path: fallback_path,
            }),
        }
    }

    pub async fn finalize_all(&self) {
        let handles: Vec<ActiveRecording> = self
            .active
            .lock()
            .await
            .drain()
            .map(|(_, rec)| rec)
            .collect();

        for rec in &handles {
            let _ = rec.stop_tx.send(true);
        }
        for rec in handles {
            let _ = rec.task.await;
        }
    }
}

fn finalize_writer(w: Mp4ClipWriter<BufWriter<File>>) -> Result<u64, AppError> {
    let (final_bytes, buf_writer) = w.finalize()?;
    if let Ok(raw_file) = buf_writer.into_inner() {
        let _ = raw_file.sync_data();
    }
    Ok(final_bytes)
}

#[allow(clippy::too_many_arguments)]
async fn run_recording_loop(
    emit: TickEmitter,
    camera_id: String,
    camera_name: String,
    root: PathBuf,
    template: Option<String>,
    mut path: PathBuf,
    file: File,
    bus: Arc<MediaBus>,
    mut stop_rx: watch::Receiver<bool>,
) -> Result<RecordingTickEvent, AppError> {
    let mut rx = bus.subscribe();
    let started_at = Instant::now();
    let mut tick_interval = tokio::time::interval(Duration::from_secs(1));
    tick_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    let mut writer: Option<Mp4ClipWriter<BufWriter<File>>> = None;
    let mut active_dims: Option<(u32, u32)> = None;
    let mut file_opt = Some(file);
    let mut mux_error: Option<AppError> = None;

    loop {
        tokio::select! {
            changed = stop_rx.changed() => {
                if changed.is_err() || *stop_rx.borrow() {
                    break;
                }
            }
            _ = tick_interval.tick() => {
                let bytes_written = writer.as_ref().map_or(0, |w| w.bytes_written());
                emit(RecordingTickEvent {
                    camera_id: camera_id.clone(),
                    active: true,
                    elapsed_secs: started_at.elapsed().as_secs(),
                    bytes_written,
                    file_path: path.to_string_lossy().into_owned(),
                });
            }
            frame_res = rx.recv() => {
                match frame_res {
                    Ok(MediaFrame::Video(au)) => {
                        if au.codec != VideoCodec::H264 {
                            if writer.is_none() {
                                mux_error = Some(AppError::UnsupportedCodec(
                                    "MP4 clip recording requires an H.264 stream profile".into(),
                                ));
                                break;
                            }
                            continue;
                        }

                        // Rotate to a new MP4 file if stream resolution changes mid-recording (e.g. HD <-> SD switch).
                        if writer.is_some()
                            && au.width > 0
                            && au.height > 0
                            && active_dims.is_some_and(|d| d != (au.width, au.height))
                        {
                            if let Some(prev_writer) = writer.take() {
                                if let Err(e) = finalize_writer(prev_writer) {
                                    mux_error = Some(e);
                                    break;
                                }
                            }
                            active_dims = None;
                            match allocate_unique_file_with_template(
                                &root,
                                &camera_name,
                                "mp4",
                                template.as_deref(),
                            ) {
                                Ok((next_path, next_file)) => {
                                    path = next_path;
                                    file_opt = Some(next_file);
                                    emit(RecordingTickEvent {
                                        camera_id: camera_id.clone(),
                                        active: true,
                                        elapsed_secs: started_at.elapsed().as_secs(),
                                        bytes_written: 0,
                                        file_path: path.to_string_lossy().into_owned(),
                                    });
                                }
                                Err(e) => {
                                    mux_error = Some(e);
                                    break;
                                }
                            }
                        }

                        if writer.is_none() {
                            if !au.is_keyframe {
                                continue;
                            }

                            let v_cfg = bus.video_config().await;
                            let avcc_extra = v_cfg
                                .as_ref()
                                .map(|c| c.avcc_extra_data.to_vec())
                                .filter(|b| b.len() >= 7)
                                .or_else(|| {
                                    extract_sps_pps_nalus(&au.data)
                                        .map(|(sps, pps)| build_avcc_record(&sps, &pps))
                                });

                            let Some(avcc_extra_data) = avcc_extra else {
                                continue;
                            };

                            let (width, height) = match (au.width, au.height, v_cfg.as_ref()) {
                                (w, h, _) if w > 0 && h > 0 => (w, h),
                                (_, _, Some(cfg)) if cfg.width > 0 && cfg.height > 0 => {
                                    (cfg.width, cfg.height)
                                }
                                _ => (1920, 1080),
                            };

                            // Windows Media Player & MP4 muxer support AAC (`mp4a`) natively; skip G.711 audio in MP4.
                            let a_cfg = bus.audio_config().await.and_then(|cfg| {
                                if cfg.codec == AudioCodec::Aac {
                                    cfg.mp4_sample_entry.map(|se| Mp4AudioTrackConfig {
                                        sample_rate: cfg.sample_rate,
                                        mp4_sample_entry: se.to_vec(),
                                    })
                                } else {
                                    None
                                }
                            });

                            let Some(raw_file) = file_opt.take() else {
                                break;
                            };
                            match Mp4ClipWriter::create(
                                BufWriter::with_capacity(64 * 1024, raw_file),
                                Mp4VideoTrackConfig {
                                    width,
                                    height,
                                    avcc_extra_data,
                                },
                                a_cfg,
                            ) {
                                Ok(w) => {
                                    writer = Some(w);
                                    active_dims = Some((width, height));
                                }
                                Err(e) => {
                                    mux_error = Some(e);
                                    break;
                                }
                            }
                        }

                        if let Some(ref mut w) = writer {
                            if let Err(e) = w.write_video_sample(&au.data, au.timestamp_90khz, au.is_keyframe) {
                                mux_error = Some(e);
                                break;
                            }
                        }
                    }
                    Ok(MediaFrame::Audio(chunk)) => {
                        if chunk.codec != AudioCodec::Aac {
                            continue;
                        }
                        if let Some(ref mut w) = writer {
                            if let Err(e) = w.write_audio_sample(&chunk.data, chunk.timestamp, chunk.frame_length) {
                                mux_error = Some(e);
                                break;
                            }
                        }
                    }
                    Err(RecvError::Lagged(_)) => continue,
                    Err(RecvError::Closed) => break,
                }
            }
        }
    }

    let elapsed_secs = started_at.elapsed().as_secs();
    let final_event = if let Some(w) = writer {
        let final_bytes = finalize_writer(w)?;
        RecordingTickEvent {
            camera_id: camera_id.clone(),
            active: false,
            elapsed_secs,
            bytes_written: final_bytes,
            file_path: path.to_string_lossy().into_owned(),
        }
    } else {
        drop(file_opt);
        let _ = std::fs::remove_file(&path);
        RecordingTickEvent {
            camera_id: camera_id.clone(),
            active: false,
            elapsed_secs,
            bytes_written: 0,
            file_path: String::new(),
        }
    };

    emit(final_event.clone());
    if let Some(err) = mux_error {
        return Err(err);
    }
    Ok(final_event)
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use bytes::Bytes;

    use super::{RecorderManager, RecordingTickEvent, TickEmitter};
    use crate::error::AppError;
    use crate::media::bus::{MediaBus, MediaFrame, VideoAccessUnit, VideoCodec};
    use crate::storage::Database;

    fn collect_emitter() -> (Arc<Mutex<Vec<RecordingTickEvent>>>, TickEmitter) {
        let events = Arc::new(Mutex::new(Vec::new()));
        let clone = Arc::clone(&events);
        let cb: TickEmitter = Arc::new(move |ev| {
            clone.lock().unwrap().push(ev);
        });
        (events, cb)
    }

    fn keyframe_1080p() -> Bytes {
        Bytes::from_static(&[
            0, 0, 0, 1, 0x67, 0x4D, 0x40, 0x1F, 0, 0, 0, 1, 0x68, 0xEE, 0x3C, 0x80, 0, 0, 0, 1,
            0x65, 0x88, 0x84,
        ])
    }

    #[tokio::test]
    async fn h265_error_removes_active_entry_and_deletes_empty_file() {
        let dir = std::env::temp_dir().join(format!("seeseetv-rec-err-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = Arc::new(Database::open_in_memory().unwrap());
        let recorder = RecorderManager::new(db);
        let bus = Arc::new(MediaBus::new());
        let (events, emit) = collect_emitter();

        let initial = recorder
            .start_with_bus("cam-1", "Porch", dir.clone(), None, Arc::clone(&bus), emit, None)
            .await
            .unwrap();
        assert!(recorder.is_recording("cam-1").await);

        tokio::task::yield_now().await;
        bus.publish(MediaFrame::Video(VideoAccessUnit {
            data: Bytes::from_static(&[0, 0, 0, 1, 0x26, 0x01]),
            timestamp_90khz: 90_000,
            is_keyframe: true,
            codec: VideoCodec::H265,
            width: 1920,
            height: 1080,
        }));

        // Wait until cleanup clears active state
        for _ in 0..50 {
            if !recorder.is_recording("cam-1").await {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert!(!recorder.is_recording("cam-1").await);
        assert!(!std::path::Path::new(&initial.file_path).exists());
        assert!(matches!(
            recorder.stop("cam-1").await,
            Err(AppError::NotFound(_))
        ));
        assert!(!events.lock().unwrap().last().unwrap().active);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn resolution_change_rotates_to_second_valid_mp4() {
        let dir = std::env::temp_dir().join(format!("seeseetv-rec-rot-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = Arc::new(Database::open_in_memory().unwrap());
        let recorder = RecorderManager::new(db);
        let bus = Arc::new(MediaBus::new());
        let (_events, emit) = collect_emitter();

        let first = recorder
            .start_with_bus("cam-1", "Porch", dir.clone(), None, Arc::clone(&bus), emit, None)
            .await
            .unwrap();
        tokio::task::yield_now().await;

        bus.publish(MediaFrame::Video(VideoAccessUnit {
            data: keyframe_1080p(),
            timestamp_90khz: 90_000,
            is_keyframe: true,
            codec: VideoCodec::H264,
            width: 1920,
            height: 1080,
        }));
        bus.publish(MediaFrame::Video(VideoAccessUnit {
            data: keyframe_1080p(),
            timestamp_90khz: 93_000,
            is_keyframe: true,
            codec: VideoCodec::H264,
            width: 640,
            height: 360,
        }));

        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        let final_tick = recorder.stop("cam-1").await.unwrap();

        assert_ne!(first.file_path, final_tick.file_path);
        assert!(final_tick.bytes_written > 0);
        let first_bytes = std::fs::read(&first.file_path).unwrap();
        assert!(first_bytes.windows(4).any(|w| w == b"moov"));
        let second_bytes = std::fs::read(&final_tick.file_path).unwrap();
        assert!(second_bytes.windows(4).any(|w| w == b"moov"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn concurrent_start_for_same_camera_allows_only_one_recording() {
        let dir = std::env::temp_dir().join(format!("seeseetv-rec-race-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = Arc::new(Database::open_in_memory().unwrap());
        let recorder = Arc::new(RecorderManager::new(db));
        let bus = Arc::new(MediaBus::new());
        let (_events, emit) = collect_emitter();

        let (r1, r2) = tokio::join!(
            recorder.start_with_bus(
                "cam-1",
                "Porch",
                dir.clone(),
                None,
                Arc::clone(&bus),
                Arc::clone(&emit),
                None
            ),
            recorder.start_with_bus("cam-1", "Porch", dir.clone(), None, bus, emit, None),
        );

        let ok_count = usize::from(r1.is_ok()) + usize::from(r2.is_ok());
        let err_count = usize::from(matches!(r1, Err(AppError::Validation(_))))
            + usize::from(matches!(r2, Err(AppError::Validation(_))));
        assert_eq!(ok_count, 1);
        assert_eq!(err_count, 1);

        let _ = recorder.stop("cam-1").await;
        let _ = std::fs::remove_dir_all(&dir);
    }
}
