use std::collections::HashMap;
use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;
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
    file_path: String,
    started_at: Instant,
    stop_tx: watch::Sender<bool>,
    task: tokio::task::JoinHandle<Result<RecordingTickEvent, AppError>>,
}

pub struct RecorderManager {
    db: Arc<Database>,
    active: Mutex<HashMap<String, ActiveRecording>>,
}

impl RecorderManager {
    pub fn new(db: Arc<Database>) -> Self {
        Self {
            db,
            active: Mutex::new(HashMap::new()),
        }
    }

    pub async fn is_recording(&self, camera_id: &str) -> bool {
        self.active.lock().await.contains_key(camera_id)
    }

    pub async fn start(
        &self,
        app: &AppHandle,
        media: &MediaManager,
        camera_id: &str,
    ) -> Result<RecordingTickEvent, AppError> {
        {
            let guard = self.active.lock().await;
            if guard.contains_key(camera_id) {
                return Err(AppError::Validation(
                    "Recording is already active for this camera".into(),
                ));
            }
        }

        let camera = self
            .db
            .get_camera(camera_id)?
            .ok_or_else(|| AppError::NotFound(format!("Camera {camera_id} not found")))?;

        let bus = media.ensure_bus_for_camera(app, camera_id).await?;
        let root = resolve_output_dir(app, &self.db, "recording_dir", "videos")?;
        let template = self.db.get_setting("filename_template").ok().flatten();
        let (path, file) =
            allocate_unique_file_with_template(&root, &camera.name, "mp4", template.as_deref())?;

        let file_path_str = path.to_string_lossy().into_owned();
        let (stop_tx, stop_rx) = watch::channel(false);

        let initial_tick = RecordingTickEvent {
            camera_id: camera_id.to_string(),
            active: true,
            elapsed_secs: 0,
            bytes_written: 0,
            file_path: file_path_str.clone(),
        };
        let _ = app.emit("recording:tick", initial_tick.clone());

        let app_clone = app.clone();
        let cam_id_clone = camera_id.to_string();
        let path_clone = path.clone();
        let task = tokio::spawn(run_recording_loop(
            app_clone,
            cam_id_clone,
            path_clone,
            file,
            bus,
            stop_rx,
        ));

        self.active.lock().await.insert(
            camera_id.to_string(),
            ActiveRecording {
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

async fn run_recording_loop(
    app: AppHandle,
    camera_id: String,
    path: PathBuf,
    file: File,
    bus: Arc<MediaBus>,
    mut stop_rx: watch::Receiver<bool>,
) -> Result<RecordingTickEvent, AppError> {
    let mut rx = bus.subscribe();
    let started_at = Instant::now();
    let mut tick_interval = tokio::time::interval(Duration::from_secs(1));
    tick_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    let mut writer: Option<Mp4ClipWriter<BufWriter<File>>> = None;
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
                let _ = app.emit("recording:tick", RecordingTickEvent {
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
                                Ok(w) => writer = Some(w),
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
        let (final_bytes, buf_writer) = w.finalize()?;
        if let Ok(raw_file) = buf_writer.into_inner() {
            let _ = raw_file.sync_data();
        }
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

    let _ = app.emit("recording:tick", final_event.clone());
    if let Some(err) = mux_error {
        return Err(err);
    }
    Ok(final_event)
}
