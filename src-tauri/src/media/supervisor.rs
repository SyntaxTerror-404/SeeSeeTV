use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Emitter};
use tokio::sync::{watch, Mutex};

use crate::error::AppError;
use crate::media::bus::{MediaBus, VideoCodec};
use crate::media::rtsp_client::{run_rtsp_ingest, RtspError};
use crate::media::webrtc_bridge::{start_loopback_peer, WebRtcPeerHandle};
use crate::models::{
    CameraProfileDto, CameraRecordDto, CameraStatusEvent, HevcUnsupportedEvent,
    StreamStartResponse, StreamState, TransportProtocol,
};
use crate::storage::{CredentialStore, Database};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SupervisorState {
    Disconnected,
    Connecting,
    Streaming,
    Reconnecting { attempt: u32, next_retry_ms: u64 },
    AuthError,
}

impl SupervisorState {
    pub fn as_stream_state(&self) -> StreamState {
        match self {
            Self::Disconnected => StreamState::Disconnected,
            Self::Connecting => StreamState::Connecting,
            Self::Streaming => StreamState::Streaming,
            Self::Reconnecting { .. } => StreamState::Reconnecting,
            Self::AuthError => StreamState::AuthError,
        }
    }
}

pub fn backoff_delay_ms(attempt: u32) -> u64 {
    let shift = attempt.saturating_sub(1).min(10);
    let delay = 1000u64.saturating_mul(1u64 << shift);
    delay.min(30_000)
}

pub fn next_state_on_error(err: &RtspError, next_attempt: u32) -> SupervisorState {
    match err {
        RtspError::Auth(_) => SupervisorState::AuthError,
        RtspError::Transient(_) => SupervisorState::Reconnecting {
            attempt: next_attempt,
            next_retry_ms: backoff_delay_ms(next_attempt),
        },
    }
}

struct CameraSupervisorHandle {
    bus: Arc<MediaBus>,
    active_profile_token: String,
    profile_tx: watch::Sender<String>,
    stop_tx: watch::Sender<bool>,
    task: tokio::task::JoinHandle<()>,
}

pub struct MediaManager {
    db: Arc<Database>,
    credentials: Arc<dyn CredentialStore>,
    host_hevc_supported: Arc<AtomicBool>,
    supervisors: Mutex<HashMap<String, CameraSupervisorHandle>>,
    peers: Mutex<HashMap<String, WebRtcPeerHandle>>,
}

impl MediaManager {
    pub fn new(
        db: Arc<Database>,
        credentials: Arc<dyn CredentialStore>,
        host_hevc_supported: Arc<AtomicBool>,
    ) -> Self {
        Self {
            db,
            credentials,
            host_hevc_supported,
            supervisors: Mutex::new(HashMap::new()),
            peers: Mutex::new(HashMap::new()),
        }
    }

    pub(crate) fn resolve_profile(
        camera: &CameraRecordDto,
        requested_token: Option<&str>,
    ) -> Result<(String, String), AppError> {
        if let Some(token) = requested_token {
            if let Some(profile) = camera.profiles.iter().find(|p| p.token == token) {
                return Ok((profile.token.clone(), profile.rtsp_uri.clone()));
            }
        }
        if let Some(ref pref) = camera.preferred_profile_token {
            if let Some(profile) = camera.profiles.iter().find(|p| p.token == *pref) {
                return Ok((profile.token.clone(), profile.rtsp_uri.clone()));
            }
        }
        if let Some(profile) = camera.profiles.first() {
            return Ok((profile.token.clone(), profile.rtsp_uri.clone()));
        }
        if let Some(ref rtsp) = camera.rtsp_url {
            return Ok(("direct".into(), rtsp.clone()));
        }
        Err(AppError::Rtsp(
            "Camera has no configured RTSP stream URI".into(),
        ))
    }

    pub async fn start_stream(
        &self,
        app: &AppHandle,
        camera_id: &str,
        requested_profile: Option<&str>,
        sdp_offer: &str,
    ) -> Result<StreamStartResponse, AppError> {
        let camera = self
            .db
            .get_camera(camera_id)?
            .ok_or_else(|| AppError::NotFound(format!("Camera {camera_id} not found")))?;

        let (profile_token, _) = Self::resolve_profile(&camera, requested_profile)?;

        // Replace any existing WebRTC peer for this camera cleanly
        if let Some(prev_peer) = self.peers.lock().await.remove(camera_id) {
            prev_peer.stop().await;
        }

        let (bus, spawned_new) = {
            let mut sup_map = self.supervisors.lock().await;
            let reuse_bus = sup_map
                .get_mut(camera_id)
                .filter(|existing| !existing.task.is_finished())
                .map(|existing| {
                    if existing.active_profile_token != profile_token {
                        existing.active_profile_token = profile_token.clone();
                        let _ = existing.profile_tx.send(profile_token.clone());
                    }
                    Arc::clone(&existing.bus)
                });

            if let Some(bus) = reuse_bus {
                (bus, false)
            } else {
                sup_map.remove(camera_id);
                let bus = Arc::new(MediaBus::new());
                let (profile_tx, profile_rx) = watch::channel(profile_token.clone());
                let (stop_tx, stop_rx) = watch::channel(false);

                let task = tokio::spawn(run_supervisor(
                    app.clone(),
                    camera_id.to_string(),
                    Arc::clone(&self.db),
                    Arc::clone(&self.credentials),
                    Arc::clone(&self.host_hevc_supported),
                    Arc::clone(&bus),
                    profile_rx,
                    stop_rx,
                ));

                sup_map.insert(
                    camera_id.to_string(),
                    CameraSupervisorHandle {
                        bus: Arc::clone(&bus),
                        active_profile_token: profile_token.clone(),
                        profile_tx,
                        stop_tx,
                        task,
                    },
                );
                (bus, true)
            }
        };

        let (sdp_answer, peer_handle) = match start_loopback_peer(sdp_offer, bus).await {
            Ok(pair) => pair,
            Err(err) => {
                if spawned_new {
                    if let Some(sup) = self.supervisors.lock().await.remove(camera_id) {
                        let _ = sup.stop_tx.send(true);
                        let _ = sup.task.await;
                    }
                }
                return Err(err);
            }
        };
        self.peers
            .lock()
            .await
            .insert(camera_id.to_string(), peer_handle);

        Ok(StreamStartResponse {
            camera_id: camera_id.to_string(),
            profile_token,
            sdp_answer,
        })
    }

    pub async fn ensure_bus_for_camera(
        &self,
        app: &AppHandle,
        camera_id: &str,
    ) -> Result<Arc<MediaBus>, AppError> {
        let camera = self
            .db
            .get_camera(camera_id)?
            .ok_or_else(|| AppError::NotFound(format!("Camera {camera_id} not found")))?;
        let (profile_token, _) = Self::resolve_profile(&camera, None)?;

        let mut sup_map = self.supervisors.lock().await;
        if let Some(existing) = sup_map.get(camera_id).filter(|e| !e.task.is_finished()) {
            return Ok(Arc::clone(&existing.bus));
        }
        sup_map.remove(camera_id);

        let bus = Arc::new(MediaBus::new());
        let (profile_tx, profile_rx) = watch::channel(profile_token.clone());
        let (stop_tx, stop_rx) = watch::channel(false);

        let task = tokio::spawn(run_supervisor(
            app.clone(),
            camera_id.to_string(),
            Arc::clone(&self.db),
            Arc::clone(&self.credentials),
            Arc::clone(&self.host_hevc_supported),
            Arc::clone(&bus),
            profile_rx,
            stop_rx,
        ));

        sup_map.insert(
            camera_id.to_string(),
            CameraSupervisorHandle {
                bus: Arc::clone(&bus),
                active_profile_token: profile_token,
                profile_tx,
                stop_tx,
                task,
            },
        );
        Ok(bus)
    }

    pub async fn stop_stream(&self, app: &AppHandle, camera_id: &str) -> Result<(), AppError> {
        self.stop_stream_with_options(app, camera_id, false).await
    }

    pub async fn stop_stream_with_options(
        &self,
        app: &AppHandle,
        camera_id: &str,
        keep_supervisor_if_recording: bool,
    ) -> Result<(), AppError> {
        if let Some(peer) = self.peers.lock().await.remove(camera_id) {
            peer.stop().await;
        }
        if keep_supervisor_if_recording {
            return Ok(());
        }
        if let Some(sup) = self.supervisors.lock().await.remove(camera_id) {
            let _ = sup.stop_tx.send(true);
            let _ = sup.task.await;
            emit_status(
                app,
                camera_id,
                SupervisorState::Disconnected,
                Some(sup.active_profile_token),
                0,
                0.0,
                None,
                None,
                None,
            );
        }
        Ok(())
    }

    pub async fn stop_if_unused(&self, app: &AppHandle, camera_id: &str) {
        if self.peers.lock().await.contains_key(camera_id) {
            return;
        }
        if let Some(sup) = self.supervisors.lock().await.remove(camera_id) {
            let _ = sup.stop_tx.send(true);
            let _ = sup.task.await;
            emit_status(
                app,
                camera_id,
                SupervisorState::Disconnected,
                Some(sup.active_profile_token),
                0,
                0.0,
                None,
                None,
                None,
            );
        }
    }

    pub async fn switch_profile(&self, camera_id: &str, profile_token: &str) -> Result<(), AppError> {
        let trimmed = profile_token.trim();
        if trimmed.is_empty() {
            return Err(AppError::Validation("Profile token is required".into()));
        }
        let mut sup_map = self.supervisors.lock().await;
        if let Some(sup) = sup_map.get_mut(camera_id) {
            if sup.active_profile_token == trimmed {
                return Ok(());
            }
            sup.active_profile_token = trimmed.to_string();
            let _ = sup.profile_tx.send(trimmed.to_string());
        }
        Ok(())
    }

    pub async fn shutdown_all(&self) {
        let peers: Vec<_> = self.peers.lock().await.drain().map(|(_, p)| p).collect();
        for peer in peers {
            peer.stop().await;
        }
        let sups: Vec<_> = self
            .supervisors
            .lock()
            .await
            .drain()
            .map(|(_, s)| s)
            .collect();
        for sup in sups {
            let _ = sup.stop_tx.send(true);
            let _ = sup.task.await;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_status(
    app: &AppHandle,
    camera_id: &str,
    state: SupervisorState,
    profile_token: Option<String>,
    bitrate_kbps: u32,
    fps: f32,
    codec: Option<VideoCodec>,
    resolution: Option<String>,
    error: Option<String>,
) {
    let payload = CameraStatusEvent {
        camera_id: camera_id.to_string(),
        state: state.as_stream_state(),
        profile_token,
        bitrate_kbps,
        fps,
        codec: codec.map(|c| c.as_str().to_string()),
        resolution,
        error,
    };
    let _ = app.emit("camera:status", payload);
}

pub fn evaluate_hevc_compatibility(
    camera_id: &str,
    active_profile_token: &str,
    detected_codec: VideoCodec,
    profiles: &[CameraProfileDto],
    _host_hevc_supported: bool,
) -> Option<HevcUnsupportedEvent> {
    // shortcut: loopback WebRTC bridge only packetizes H.264, always warn on H.265 until H.265 RTP is added
    if detected_codec != VideoCodec::H265 {
        return None;
    }

    let suggested_h264_profile = profiles
        .iter()
        .filter(|p| p.codec.eq_ignore_ascii_case("H264") && p.token != active_profile_token)
        .max_by_key(|p| u64::from(p.width) * u64::from(p.height))
        .cloned();

    Some(HevcUnsupportedEvent {
        camera_id: camera_id.to_string(),
        active_profile: active_profile_token.to_string(),
        suggested_h264_profile,
    })
}

#[allow(clippy::too_many_arguments)]
async fn run_supervisor(
    app: AppHandle,
    camera_id: String,
    db: Arc<Database>,
    credentials: Arc<dyn CredentialStore>,
    host_hevc_supported: Arc<AtomicBool>,
    bus: Arc<MediaBus>,
    mut profile_rx: watch::Receiver<String>,
    mut stop_rx: watch::Receiver<bool>,
) {
    let mut attempt: u32 = 0;

    loop {
        if *stop_rx.borrow() {
            break;
        }

        let active_profile = profile_rx.borrow().clone();
        let camera = match db.get_camera(&camera_id) {
            Ok(Some(c)) => c,
            Ok(None) => {
                emit_status(
                    &app,
                    &camera_id,
                    SupervisorState::Disconnected,
                    Some(active_profile),
                    0,
                    0.0,
                    None,
                    None,
                    Some("Camera removed".into()),
                );
                break;
            }
            Err(e) => {
                emit_status(
                    &app,
                    &camera_id,
                    SupervisorState::Disconnected,
                    Some(active_profile),
                    0,
                    0.0,
                    None,
                    None,
                    Some(e.to_string()),
                );
                break;
            }
        };

        let Ok((resolved_token, rtsp_uri)) =
            MediaManager::resolve_profile(&camera, Some(&active_profile))
        else {
            emit_status(
                &app,
                &camera_id,
                SupervisorState::Disconnected,
                Some(active_profile),
                0,
                0.0,
                None,
                None,
                Some("Missing RTSP URI".into()),
            );
            break;
        };

        let password = credentials.get_password(&camera_id).ok().flatten();
        let transport: TransportProtocol = camera.transport;

        if attempt == 0 {
            emit_status(
                &app,
                &camera_id,
                SupervisorState::Connecting,
                Some(resolved_token.clone()),
                0,
                0.0,
                None,
                None,
                None,
            );
        }

        let (ingest_stop_tx, ingest_stop_rx) = watch::channel(false);
        let bus_clone = Arc::clone(&bus);
        let app_clone = app.clone();
        let cam_id_clone = camera_id.clone();
        let token_clone = resolved_token.clone();
        let uri_clone = rtsp_uri.clone();
        let user_clone = camera.username.clone();
        let profiles_clone = camera.profiles.clone();
        let hevc_flag = Arc::clone(&host_hevc_supported);
        let mut hevc_alert_emitted = false;
        let streamed_frames = Arc::new(AtomicBool::new(false));
        let streamed_frames_cb = Arc::clone(&streamed_frames);

        let mut ingest_fut = Box::pin(run_rtsp_ingest(
            &uri_clone,
            &user_clone,
            password.as_deref(),
            transport,
            bus_clone,
            ingest_stop_rx,
            |telemetry| {
                if telemetry.fps > 0.0 || telemetry.bitrate_kbps > 0 {
                    streamed_frames_cb.store(true, Ordering::Relaxed);
                }
                if !hevc_alert_emitted {
                    if let Some(ev) = evaluate_hevc_compatibility(
                        &cam_id_clone,
                        &token_clone,
                        telemetry.codec,
                        &profiles_clone,
                        hevc_flag.load(Ordering::Relaxed),
                    ) {
                        hevc_alert_emitted = true;
                        let _ = app_clone.emit("camera:hevc_unsupported", ev);
                    }
                }
                let res_label = if telemetry.height > 0 {
                    Some(format!("{}p", telemetry.height))
                } else {
                    None
                };
                emit_status(
                    &app_clone,
                    &cam_id_clone,
                    SupervisorState::Streaming,
                    Some(token_clone.clone()),
                    telemetry.bitrate_kbps,
                    telemetry.fps,
                    Some(telemetry.codec),
                    res_label,
                    None,
                );
            },
        ));

        let mut switched_profile = false;
        let ingest_result = loop {
            tokio::select! {
                res = &mut ingest_fut => break res,
                changed = stop_rx.changed() => {
                    if changed.is_err() || *stop_rx.borrow() {
                        let _ = ingest_stop_tx.send(true);
                        let _ = ingest_fut.await;
                        return;
                    }
                }
                changed = profile_rx.changed() => {
                    if changed.is_ok() {
                        switched_profile = true;
                        let _ = ingest_stop_tx.send(true);
                        break ingest_fut.await;
                    }
                }
            }
        };

        if *stop_rx.borrow() {
            break;
        }
        if switched_profile {
            attempt = 0;
            continue;
        }

        match ingest_result {
            Ok(()) => break,
            Err(err) => {
                if streamed_frames.swap(false, Ordering::Relaxed) {
                    attempt = 0;
                }
                attempt = attempt.saturating_add(1);
                let next_state = next_state_on_error(&err, attempt);
                let is_auth = matches!(next_state, SupervisorState::AuthError);
                let delay_ms = match next_state {
                    SupervisorState::Reconnecting { next_retry_ms, .. } => next_retry_ms,
                    _ => 0,
                };
                emit_status(
                    &app,
                    &camera_id,
                    next_state,
                    Some(resolved_token),
                    0,
                    0.0,
                    None,
                    None,
                    Some(err.to_string()),
                );

                if is_auth {
                    // Wait until stopped or profile changed rather than hammering camera with bad creds
                    tokio::select! {
                        _ = stop_rx.changed() => break,
                        _ = profile_rx.changed() => {
                            attempt = 0;
                            continue;
                        }
                    }
                }

                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_millis(delay_ms)) => {}
                    _ = stop_rx.changed() => {
                        if *stop_rx.borrow() {
                            break;
                        }
                    }
                    _ = profile_rx.changed() => {
                        attempt = 0;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        backoff_delay_ms, evaluate_hevc_compatibility, next_state_on_error, SupervisorState,
    };
    use crate::media::bus::VideoCodec;
    use crate::media::rtsp_client::RtspError;
    use crate::models::CameraProfileDto;

    fn profile(token: &str, codec: &str, width: u32, height: u32) -> CameraProfileDto {
        CameraProfileDto {
            token: token.into(),
            name: token.into(),
            codec: codec.into(),
            width,
            height,
            fps: 30.0,
            rtsp_uri: format!("rtsp://192.168.1.50/{token}"),
        }
    }

    #[test]
    fn exponential_backoff_clamps_between_1s_and_30s() {
        assert_eq!(backoff_delay_ms(1), 1_000);
        assert_eq!(backoff_delay_ms(2), 2_000);
        assert_eq!(backoff_delay_ms(3), 4_000);
        assert_eq!(backoff_delay_ms(4), 8_000);
        assert_eq!(backoff_delay_ms(5), 16_000);
        assert_eq!(backoff_delay_ms(6), 30_000);
        assert_eq!(backoff_delay_ms(10), 30_000);
    }

    #[test]
    fn transitions_transient_errors_to_reconnecting_and_auth_errors_to_terminal_auth_error() {
        let transient = next_state_on_error(&RtspError::Transient("reset".into()), 3);
        assert_eq!(
            transient,
            SupervisorState::Reconnecting {
                attempt: 3,
                next_retry_ms: 4_000
            }
        );

        let auth = next_state_on_error(&RtspError::Auth("401".into()), 1);
        assert_eq!(auth, SupervisorState::AuthError);
    }

    #[test]
    fn hevc_unsupported_suggests_highest_res_h264_profile() {
        let profiles = vec![
            profile("main_h265", "H265", 2560, 1440),
            profile("sub_h264", "H264", 640, 360),
            profile("mid_h264", "H264", 1280, 720),
        ];

        let ev = evaluate_hevc_compatibility(
            "cam-1",
            "main_h265",
            VideoCodec::H265,
            &profiles,
            false,
        )
        .unwrap();

        assert_eq!(ev.camera_id, "cam-1");
        assert_eq!(ev.active_profile, "main_h265");
        assert_eq!(ev.suggested_h264_profile.unwrap().token, "mid_h264");
    }

    #[test]
    fn hevc_unsupported_returns_none_suggestion_when_no_h264_profile_exists() {
        let profiles = vec![profile("main_h265", "H265", 2560, 1440)];
        let ev = evaluate_hevc_compatibility(
            "cam-1",
            "main_h265",
            VideoCodec::H265,
            &profiles,
            false,
        )
        .unwrap();
        assert!(ev.suggested_h264_profile.is_none());
    }

    #[test]
    fn hevc_stream_always_alerts_and_h264_emits_nothing() {
        let profiles = vec![
            profile("main_h265", "H265", 2560, 1440),
            profile("sub_h264", "H264", 640, 360),
        ];
        assert!(evaluate_hevc_compatibility(
            "cam-1",
            "main_h265",
            VideoCodec::H265,
            &profiles,
            true,
        )
        .is_some());
        assert!(evaluate_hevc_compatibility(
            "cam-1",
            "sub_h264",
            VideoCodec::H264,
            &profiles,
            false,
        )
        .is_none());
    }

    #[test]
    fn resolve_profile_selects_requested_main_or_substream_with_fallback() {
        use super::MediaManager;
        use crate::models::{CameraCapabilitiesDto, CameraRecordDto, TransportProtocol};

        let camera = CameraRecordDto {
            id: "cam-1".into(),
            name: "Cam".into(),
            ip: "192.168.1.50".into(),
            onvif_port: 80,
            xaddr: None,
            rtsp_url: None,
            username: String::new(),
            transport: TransportProtocol::Tcp,
            preferred_profile_token: Some("main".into()),
            substream_profile_token: Some("sub".into()),
            capabilities: CameraCapabilitiesDto::default(),
            profiles: vec![
                profile("main", "H264", 1920, 1080),
                profile("sub", "H264", 640, 360),
            ],
            sort_order: 0,
            created_at: "2026-12-13T00:00:00Z".into(),
        };

        let (tok, uri) = MediaManager::resolve_profile(&camera, Some("sub")).unwrap();
        assert_eq!(tok, "sub");
        assert_eq!(uri, "rtsp://192.168.1.50/sub");

        let (tok, _) = MediaManager::resolve_profile(&camera, Some("missing")).unwrap();
        assert_eq!(tok, "main");
    }
}
