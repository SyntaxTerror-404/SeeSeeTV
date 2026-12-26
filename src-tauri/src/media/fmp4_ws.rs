use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use futures_util::{SinkExt, StreamExt};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::Serialize;
use tokio::net::TcpListener;
use tokio::sync::{mpsc, watch, Mutex};
use tokio_tungstenite::accept_hdr_async;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::{HeaderValue, StatusCode};
use tokio_tungstenite::tungstenite::Message;
use url::Url;

use crate::error::AppError;
use crate::media::mp4_muxer::{
    annex_b_to_avcc_video_sample, extract_sps_pps_nalus, Fmp4Sample, Fmp4Segmenter,
};
use crate::media::rtsp_replay::{
    clamp_replay_speed, extract_rtp_h264_payload, parse_replay_sdp, send_replay_play,
    H264RtpDepacketizer, RtspPacket, RtspTcpConn,
};
use crate::media::snapshot::validate_camera_host_url;
use crate::onvif::OnvifClientContext;
use crate::storage::{strip_url_credentials, CredentialStore, Database};

const ALLOWED_ORIGINS: &[&str] = &[
    "http://localhost:1420",
    "http://127.0.0.1:1420",
    "tauri://localhost",
    "https://tauri.localhost",
    "http://tauri.localhost",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplaySessionDto {
    pub session_id: String,
    pub ws_url: String,
    pub bearer_token: String,
}

#[derive(Debug, Clone)]
enum WsOutMsg {
    Text(String),
    Binary(Vec<u8>),
}

#[derive(Debug, Clone)]
enum ReplayCmd {
    Seek { start_iso: String, speed: f32 },
    SetSpeed { speed: f32 },
    SetPaused { paused: bool },
}

struct ActiveReplay {
    cmd_tx: mpsc::Sender<ReplayCmd>,
    stop_tx: watch::Sender<bool>,
    task: tokio::task::JoinHandle<()>,
}

impl ActiveReplay {
    async fn stop(self) {
        let _ = self.stop_tx.send(true);
        let _ = self.task.await;
    }
}

pub struct ReplayManager {
    db: Arc<Database>,
    credentials: Arc<dyn CredentialStore>,
    onvif: Arc<OnvifClientContext>,
    sessions: Mutex<HashMap<String, ActiveReplay>>,
}

impl ReplayManager {
    pub fn new(
        db: Arc<Database>,
        credentials: Arc<dyn CredentialStore>,
        onvif: Arc<OnvifClientContext>,
    ) -> Self {
        Self {
            db,
            credentials,
            onvif,
            sessions: Mutex::new(HashMap::new()),
        }
    }

    pub async fn start(
        &self,
        camera_id: &str,
        recording_token: &str,
        start_iso: &str,
        speed: f32,
    ) -> Result<ReplaySessionDto, AppError> {
        self.stop(camera_id).await?;

        let camera = self
            .db
            .get_camera(camera_id)?
            .ok_or_else(|| AppError::NotFound(format!("Camera {camera_id} not found")))?;

        let start_dt = DateTime::parse_from_rfc3339(start_iso.trim())
            .map_err(|e| AppError::Validation(format!("Invalid replay timestamp: {e}")))?
            .with_timezone(&Utc);

        let raw_replay_uri = self
            .onvif
            .get_replay_rtsp_uri(camera_id, recording_token)
            .await?;
        let clean = strip_url_credentials(&raw_replay_uri)?;
        let replay_url = validate_camera_host_url(&clean.sanitized, &camera, &["rtsp"])?;

        let username = if !camera.username.trim().is_empty() {
            camera.username.trim().to_string()
        } else {
            clean.username.unwrap_or_default()
        };
        let password = self
            .credentials
            .get_password(camera_id)?
            .or(clean.password)
            .unwrap_or_default();

        let bind_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0);
        let listener = TcpListener::bind(bind_addr)
            .await
            .map_err(|e| AppError::Network(format!("Failed binding loopback WS port: {e}")))?;
        let local_addr = listener
            .local_addr()
            .map_err(|e| AppError::Network(format!("Failed reading WS address: {e}")))?;

        let session_id = uuid::Uuid::new_v4().to_string();
        let bearer_token = generate_bearer_token();
        let ws_url = format!("ws://127.0.0.1:{}/replay/{session_id}", local_addr.port());

        let (cmd_tx, cmd_rx) = mpsc::channel::<ReplayCmd>(16);
        let (stop_tx, stop_rx) = watch::channel(false);

        let token_clone = bearer_token.clone();
        let task = tokio::spawn(run_replay_ws_server(
            listener,
            token_clone,
            replay_url,
            username,
            password,
            start_dt,
            clamp_replay_speed(speed),
            cmd_rx,
            stop_rx,
        ));

        self.sessions.lock().await.insert(
            camera_id.to_string(),
            ActiveReplay {
                cmd_tx,
                stop_tx,
                task,
            },
        );

        Ok(ReplaySessionDto {
            session_id,
            ws_url,
            bearer_token,
        })
    }

    pub async fn seek(
        &self,
        camera_id: &str,
        start_iso: &str,
        speed: f32,
    ) -> Result<(), AppError> {
        let tx = self
            .sessions
            .lock()
            .await
            .get(camera_id)
            .map(|s| s.cmd_tx.clone())
            .ok_or_else(|| AppError::NotFound("No active replay session".into()))?;
        tx.send(ReplayCmd::Seek {
            start_iso: start_iso.to_string(),
            speed: clamp_replay_speed(speed),
        })
        .await
        .map_err(|_| AppError::Rtsp("Replay session closed".into()))
    }

    pub async fn set_speed(&self, camera_id: &str, speed: f32) -> Result<(), AppError> {
        let tx = self
            .sessions
            .lock()
            .await
            .get(camera_id)
            .map(|s| s.cmd_tx.clone())
            .ok_or_else(|| AppError::NotFound("No active replay session".into()))?;
        tx.send(ReplayCmd::SetSpeed {
            speed: clamp_replay_speed(speed),
        })
        .await
        .map_err(|_| AppError::Rtsp("Replay session closed".into()))
    }

    pub async fn set_paused(&self, camera_id: &str, paused: bool) -> Result<(), AppError> {
        let tx = self
            .sessions
            .lock()
            .await
            .get(camera_id)
            .map(|s| s.cmd_tx.clone())
            .ok_or_else(|| AppError::NotFound("No active replay session".into()))?;
        tx.send(ReplayCmd::SetPaused { paused })
            .await
            .map_err(|_| AppError::Rtsp("Replay session closed".into()))
    }

    pub async fn stop(&self, camera_id: &str) -> Result<(), AppError> {
        if let Some(handle) = self.sessions.lock().await.remove(camera_id) {
            handle.stop().await;
        }
        Ok(())
    }

    pub async fn shutdown_all(&self) {
        let handles: Vec<_> = self
            .sessions
            .lock()
            .await
            .drain()
            .map(|(_, h)| h)
            .collect();
        for h in handles {
            h.stop().await;
        }
    }
}

pub fn generate_bearer_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    let mut hex = String::with_capacity(64);
    for b in bytes {
        hex.push_str(&format!("{b:02x}"));
    }
    hex
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn reject_ws(status: StatusCode, msg: &str) -> ErrorResponse {
    let mut err = ErrorResponse::new(Some(msg.to_string()));
    *err.status_mut() = status;
    err
}

#[allow(clippy::result_large_err)]
pub fn validate_ws_request(
    req: &Request,
    mut resp: Response,
    expected_token: &str,
) -> Result<Response, ErrorResponse> {
    if let Some(origin_hdr) = req.headers().get("origin") {
        let Ok(origin_str) = origin_hdr.to_str() else {
            return Err(reject_ws(StatusCode::FORBIDDEN, "Invalid Origin"));
        };
        let normalized = origin_str.trim().trim_end_matches('/').to_ascii_lowercase();
        if !ALLOWED_ORIGINS.iter().any(|&o| o == normalized) {
            return Err(reject_ws(StatusCode::FORBIDDEN, "Origin not allowed"));
        }
    }

    let mut authorized = false;
    if let Some(auth_hdr) = req.headers().get("authorization") {
        if let Ok(auth_str) = auth_hdr.to_str() {
            if let Some(token) = auth_str.trim().strip_prefix("Bearer ") {
                if constant_time_eq(token.trim().as_bytes(), expected_token.as_bytes()) {
                    authorized = true;
                }
            }
        }
    }

    let mut matched_subprotocol: Option<String> = None;
    if !authorized {
        if let Some(proto_hdr) = req.headers().get("sec-websocket-protocol") {
            if let Ok(proto_str) = proto_hdr.to_str() {
                for item in proto_str.split(',') {
                    let trimmed = item.trim();
                    if let Some(token) = trimmed.strip_prefix("bearer.") {
                        if constant_time_eq(token.as_bytes(), expected_token.as_bytes()) {
                            authorized = true;
                            matched_subprotocol = Some(trimmed.to_string());
                            break;
                        }
                    }
                }
            }
        }
    }

    if !authorized {
        return Err(reject_ws(StatusCode::UNAUTHORIZED, "Unauthorized"));
    }

    if let Some(subproto) = matched_subprotocol {
        if let Ok(val) = HeaderValue::from_str(&subproto) {
            resp.headers_mut().insert("Sec-WebSocket-Protocol", val);
        }
    }

    Ok(resp)
}

#[allow(clippy::too_many_arguments)]
async fn run_replay_ws_server(
    listener: TcpListener,
    expected_token: String,
    replay_url: Url,
    username: String,
    password: String,
    initial_start: DateTime<Utc>,
    initial_speed: f32,
    cmd_rx: mpsc::Receiver<ReplayCmd>,
    mut stop_rx: watch::Receiver<bool>,
) {
    let accept_deadline = tokio::time::sleep(Duration::from_secs(20));
    tokio::pin!(accept_deadline);

    let ws_stream = loop {
        tokio::select! {
            changed = stop_rx.changed() => {
                if changed.is_err() || *stop_rx.borrow() {
                    return;
                }
            }
            () = &mut accept_deadline => {
                return;
            }
            res = listener.accept() => {
                let Ok((tcp, _)) = res else { return; };
                let token_ref = expected_token.clone();
                match accept_hdr_async(tcp, |req: &Request, resp: Response| {
                    validate_ws_request(req, resp, &token_ref)
                }).await {
                    Ok(ws) => break ws,
                    Err(_) => continue,
                }
            }
        }
    };

    let (mut ws_sink, mut ws_source) = ws_stream.split();
    let (out_tx, mut out_rx) = mpsc::channel::<WsOutMsg>(64);
    let (ws_stop_tx, ws_stop_rx) = watch::channel(false);

    let rtsp_task = tokio::spawn(run_rtsp_replay_session(
        replay_url,
        username,
        password,
        initial_start,
        initial_speed,
        cmd_rx,
        stop_rx.clone(),
        ws_stop_rx,
        out_tx,
    ));

    loop {
        tokio::select! {
            changed = stop_rx.changed() => {
                if changed.is_err() || *stop_rx.borrow() {
                    break;
                }
            }
            incoming = ws_source.next() => {
                match incoming {
                    Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                    Some(Ok(_)) => {}
                }
            }
            maybe_out = out_rx.recv() => {
                let Some(msg) = maybe_out else { break; };
                let ws_msg = match msg {
                    WsOutMsg::Text(t) => Message::Text(t.into()),
                    WsOutMsg::Binary(b) => Message::Binary(b.into()),
                };
                if ws_sink.send(ws_msg).await.is_err() {
                    break;
                }
            }
        }
    }

    let _ = ws_sink.close().await;
    let _ = ws_stop_tx.send(true);
    let _ = tokio::time::timeout(Duration::from_secs(1), rtsp_task).await;
    while out_rx.try_recv().is_ok() {}
}

fn current_playback_dt(
    current_start: DateTime<Utc>,
    base_decode_90khz: u64,
    current_speed: f32,
) -> DateTime<Utc> {
    let play_ms = ((base_decode_90khz as f64 / 90.0) * f64::from(current_speed)) as i64;
    current_start + chrono::Duration::milliseconds(play_ms)
}

async fn send_ws_error(out_tx: &mpsc::Sender<WsOutMsg>, message: impl Into<String>) {
    let _ = out_tx
        .send(WsOutMsg::Text(
            serde_json::json!({ "type": "error", "message": message.into() }).to_string(),
        ))
        .await;
}

async fn emit_reset_and_init(
    out_tx: &mpsc::Sender<WsOutMsg>,
    start_dt: DateTime<Utc>,
    speed: f32,
    sps_pps: Option<&(Vec<u8>, Vec<u8>)>,
    init_sent: bool,
) {
    let _ = out_tx
        .send(WsOutMsg::Text(
            serde_json::json!({
                "type": "reset",
                "startIso": start_dt.to_rfc3339(),
                "speed": speed
            })
            .to_string(),
        ))
        .await;
    if init_sent {
        if let Some((sps, pps)) = sps_pps {
            let (mime, init) = Fmp4Segmenter::build_init_segment(sps, pps, 1920, 1080);
            let _ = out_tx
                .send(WsOutMsg::Text(
                    serde_json::json!({ "type": "init", "mimeCodec": mime }).to_string(),
                ))
                .await;
            let _ = out_tx.send(WsOutMsg::Binary(init)).await;
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn flush_media_segment(
    out_tx: &mpsc::Sender<WsOutMsg>,
    seq_num: &mut u32,
    base_decode_90khz: &mut u64,
    pending_samples: &mut Vec<Fmp4Sample>,
    current_start: DateTime<Utc>,
    current_speed: f32,
) -> bool {
    let seg = Fmp4Segmenter::build_media_segment(*seq_num, *base_decode_90khz, pending_samples);
    *seq_num += 1;
    let seg_dur: u64 = pending_samples
        .iter()
        .map(|s| u64::from(s.duration_90khz))
        .sum();
    *base_decode_90khz += seg_dur;
    pending_samples.clear();
    if out_tx.send(WsOutMsg::Binary(seg)).await.is_err() {
        return false;
    }
    let cur_iso = current_playback_dt(current_start, *base_decode_90khz, current_speed).to_rfc3339();
    let _ = out_tx.try_send(WsOutMsg::Text(
        serde_json::json!({ "type": "time", "currentIso": cur_iso }).to_string(),
    ));
    true
}

#[allow(clippy::too_many_arguments)]
async fn run_rtsp_replay_session(
    replay_url: Url,
    username: String,
    password: String,
    mut current_start: DateTime<Utc>,
    mut current_speed: f32,
    mut cmd_rx: mpsc::Receiver<ReplayCmd>,
    mut stop_rx: watch::Receiver<bool>,
    mut ws_stop_rx: watch::Receiver<bool>,
    out_tx: mpsc::Sender<WsOutMsg>,
) {
    let base_uri = replay_url.to_string();
    let mut conn = match RtspTcpConn::connect(&replay_url, username, password).await {
        Ok(c) => c,
        Err(e) => {
            let _ = out_tx
                .send(WsOutMsg::Text(
                    serde_json::json!({ "type": "error", "message": e.to_string() }).to_string(),
                ))
                .await;
            return;
        }
    };

    let desc_resp = match conn
        .send_request("DESCRIBE", &base_uri, &[("Accept", "application/sdp")])
        .await
    {
        Ok(r) if r.status == 200 => r,
        Ok(r) => {
            let _ = out_tx
                .send(WsOutMsg::Text(
                    serde_json::json!({
                        "type": "error",
                        "message": format!("RTSP replay DESCRIBE returned {}", r.status)
                    })
                    .to_string(),
                ))
                .await;
            return;
        }
        Err(e) => {
            let _ = out_tx
                .send(WsOutMsg::Text(
                    serde_json::json!({ "type": "error", "message": e.to_string() }).to_string(),
                ))
                .await;
            return;
        }
    };

    let sdp_str = String::from_utf8_lossy(&desc_resp.body);
    let content_base = desc_resp
        .headers
        .get("content-base")
        .or_else(|| desc_resp.headers.get("content-location"))
        .and_then(|s| Url::parse(s).ok())
        .unwrap_or_else(|| replay_url.clone());
    let parsed_sdp = parse_replay_sdp(&sdp_str, &content_base);

    let setup_resp = match conn
        .send_request(
            "SETUP",
            &parsed_sdp.control_uri,
            &[("Transport", "RTP/AVP/TCP;unicast;interleaved=0-1")],
        )
        .await
    {
        Ok(r) if r.status == 200 => r,
        Ok(r) => {
            let _ = out_tx
                .send(WsOutMsg::Text(
                    serde_json::json!({
                        "type": "error",
                        "message": format!("RTSP replay SETUP returned {}", r.status)
                    })
                    .to_string(),
                ))
                .await;
            return;
        }
        Err(e) => {
            let _ = out_tx
                .send(WsOutMsg::Text(
                    serde_json::json!({ "type": "error", "message": e.to_string() }).to_string(),
                ))
                .await;
            return;
        }
    };
    let _ = setup_resp;

    if let Err(e) = send_replay_play(&mut conn, &base_uri, current_start, current_speed).await {
        let _ = out_tx
            .send(WsOutMsg::Text(
                serde_json::json!({ "type": "error", "message": e.to_string() }).to_string(),
            ))
            .await;
        return;
    }

    let mut depacketizer = H264RtpDepacketizer::default();
    let mut sps_pps = parsed_sdp.sps_pps;
    let mut init_sent = false;
    let mut paused = false;
    let mut seq_num: u32 = 1;
    let mut base_decode_90khz: u64 = 0;
    let mut pending_samples: Vec<Fmp4Sample> = Vec::with_capacity(16);
    let mut last_rtp_ts: Option<u32> = None;

    if let Some((ref sps, ref pps)) = sps_pps {
        let (mime, init) = Fmp4Segmenter::build_init_segment(sps, pps, 1920, 1080);
        let _ = out_tx
            .send(WsOutMsg::Text(
                serde_json::json!({ "type": "init", "mimeCodec": mime }).to_string(),
            ))
            .await;
        let _ = out_tx.send(WsOutMsg::Binary(init)).await;
        init_sent = true;
    }

    loop {
        tokio::select! {
            changed = stop_rx.changed() => {
                if changed.is_err() || *stop_rx.borrow() {
                    let _ = conn.send_request("TEARDOWN", &base_uri, &[]).await;
                    break;
                }
            }
            changed = ws_stop_rx.changed() => {
                if changed.is_err() || *ws_stop_rx.borrow() {
                    let _ = conn.send_request("TEARDOWN", &base_uri, &[]).await;
                    break;
                }
            }
            maybe_cmd = cmd_rx.recv() => {
                let Some(cmd) = maybe_cmd else { break; };
                match cmd {
                    ReplayCmd::Seek { start_iso, speed } => {
                        if let Ok(dt) = DateTime::parse_from_rfc3339(&start_iso) {
                            current_start = dt.with_timezone(&Utc);
                            current_speed = speed;
                            paused = false;
                            depacketizer.reset();
                            pending_samples.clear();
                            last_rtp_ts = None;
                            base_decode_90khz = 0;
                            seq_num = 1;
                            emit_reset_and_init(
                                &out_tx,
                                current_start,
                                current_speed,
                                sps_pps.as_ref(),
                                init_sent,
                            )
                            .await;
                            if let Err(e) =
                                send_replay_play(&mut conn, &base_uri, current_start, current_speed)
                                    .await
                            {
                                send_ws_error(&out_tx, e.to_string()).await;
                            }
                        }
                    }
                    ReplayCmd::SetSpeed { speed } => {
                        current_start =
                            current_playback_dt(current_start, base_decode_90khz, current_speed);
                        current_speed = speed;
                        depacketizer.reset();
                        pending_samples.clear();
                        last_rtp_ts = None;
                        base_decode_90khz = 0;
                        seq_num = 1;
                        if !paused {
                            emit_reset_and_init(
                                &out_tx,
                                current_start,
                                current_speed,
                                sps_pps.as_ref(),
                                init_sent,
                            )
                            .await;
                            if let Err(e) =
                                send_replay_play(&mut conn, &base_uri, current_start, current_speed)
                                    .await
                            {
                                send_ws_error(&out_tx, e.to_string()).await;
                            }
                        }
                    }
                    ReplayCmd::SetPaused { paused: next_paused } => {
                        if paused == next_paused {
                            continue;
                        }
                        paused = next_paused;
                        if paused {
                            current_start = current_playback_dt(
                                current_start,
                                base_decode_90khz,
                                current_speed,
                            );
                            base_decode_90khz = 0;
                            let _ = conn.send_request("PAUSE", &base_uri, &[]).await;
                        } else {
                            depacketizer.reset();
                            pending_samples.clear();
                            last_rtp_ts = None;
                            base_decode_90khz = 0;
                            seq_num = 1;
                            emit_reset_and_init(
                                &out_tx,
                                current_start,
                                current_speed,
                                sps_pps.as_ref(),
                                init_sent,
                            )
                            .await;
                            if let Err(e) =
                                send_replay_play(&mut conn, &base_uri, current_start, current_speed)
                                    .await
                            {
                                send_ws_error(&out_tx, e.to_string()).await;
                            }
                        }
                    }
                }
            }
            pkt_res = conn.read_next_packet(), if !paused => {
                let Ok(pkt) = pkt_res else { break; };
                let RtspPacket::Interleaved { channel: 0, payload } = pkt else {
                    continue;
                };
                let Some((rtp_ts, marker, rtp_payload)) =
                    extract_rtp_h264_payload(&payload, parsed_sdp.payload_type)
                else {
                    continue;
                };

                for (au_annex_b, au_ts, is_keyframe) in
                    depacketizer.push_rtp_packet(rtp_payload, rtp_ts, marker)
                {
                    if sps_pps.is_none() {
                        sps_pps = extract_sps_pps_nalus(&au_annex_b);
                    }
                    if !init_sent {
                        let Some((ref sps, ref pps)) = sps_pps else {
                            continue;
                        };
                        let (mime, init) = Fmp4Segmenter::build_init_segment(sps, pps, 1920, 1080);
                        let _ = out_tx.send(WsOutMsg::Text(
                            serde_json::json!({ "type": "init", "mimeCodec": mime }).to_string()
                        )).await;
                        let _ = out_tx.send(WsOutMsg::Binary(init)).await;
                        init_sent = true;
                    }

                    let avcc_data = annex_b_to_avcc_video_sample(&au_annex_b);
                    if avcc_data.is_empty() {
                        continue;
                    }

                    let dur = match last_rtp_ts {
                        Some(prev) => {
                            let d = au_ts.wrapping_sub(prev);
                            if d > 0 && d <= 90_000 * 5 { d } else { 3_000 }
                        }
                        None => 3_000,
                    };
                    last_rtp_ts = Some(au_ts);

                    if is_keyframe
                        && !pending_samples.is_empty()
                        && !flush_media_segment(
                            &out_tx,
                            &mut seq_num,
                            &mut base_decode_90khz,
                            &mut pending_samples,
                            current_start,
                            current_speed,
                        )
                        .await
                    {
                        return;
                    }

                    pending_samples.push(Fmp4Sample {
                        avcc_data,
                        duration_90khz: dur,
                        is_keyframe,
                    });

                    if pending_samples.len() >= 15
                        && !flush_media_segment(
                            &out_tx,
                            &mut seq_num,
                            &mut base_decode_90khz,
                            &mut pending_samples,
                            current_start,
                            current_speed,
                        )
                        .await
                    {
                        return;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use futures_util::{SinkExt, StreamExt};
    use tokio::net::TcpListener;
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};
    use tokio_tungstenite::tungstenite::http::HeaderValue;
    use tokio_tungstenite::tungstenite::Message;
    use tokio_tungstenite::{accept_hdr_async, connect_async};

    use super::{generate_bearer_token, validate_ws_request};

    #[tokio::test]
    async fn localhost_ws_rejects_invalid_tokens_and_bad_origin_and_accepts_valid_bearer() {
        let token = generate_bearer_token();
        assert_eq!(token.len(), 64);

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let expected = token.clone();

        let server = tokio::spawn(async move {
            for _ in 0..5 {
                let (tcp, _) = listener.accept().await.unwrap();
                let exp = expected.clone();
                if let Ok(mut ws) = accept_hdr_async(tcp, |req: &Request, resp: Response| {
                    validate_ws_request(req, resp, &exp)
                })
                .await
                {
                    let _ = ws.send(Message::Binary(vec![1, 2, 3, 4].into())).await;
                    let _ = ws.close(None).await;
                }
            }
        });

        let ws_url = format!("ws://127.0.0.1:{port}/replay/test");

        // 1. Missing token -> rejected
        assert!(connect_async(&ws_url).await.is_err());

        // 2. Wrong bearer token -> rejected
        let mut bad_req = ws_url.clone().into_client_request().unwrap();
        bad_req
            .headers_mut()
            .insert("Authorization", HeaderValue::from_static("Bearer wrongtoken"));
        assert!(connect_async(bad_req).await.is_err());

        // 3. Valid token + disallowed Origin -> rejected
        let mut evil_origin_req = ws_url.clone().into_client_request().unwrap();
        evil_origin_req.headers_mut().insert(
            "Authorization",
            HeaderValue::from_str(&format!("Bearer {token}")).unwrap(),
        );
        evil_origin_req
            .headers_mut()
            .insert("Origin", HeaderValue::from_static("https://evil.example"));
        assert!(connect_async(evil_origin_req).await.is_err());

        // 4. Valid Authorization: Bearer <token> -> accepted
        let mut good_auth_req = ws_url.clone().into_client_request().unwrap();
        good_auth_req.headers_mut().insert(
            "Authorization",
            HeaderValue::from_str(&format!("Bearer {token}")).unwrap(),
        );
        let (mut ws1, _) = connect_async(good_auth_req).await.unwrap();
        let msg = ws1.next().await.unwrap().unwrap();
        assert_eq!(msg.into_data().as_ref(), &[1, 2, 3, 4]);

        // 5. Valid Sec-WebSocket-Protocol: bearer.<token> + Tauri origin -> accepted
        let mut subproto_req = ws_url.into_client_request().unwrap();
        subproto_req.headers_mut().insert(
            "Sec-WebSocket-Protocol",
            HeaderValue::from_str(&format!("bearer.{token}")).unwrap(),
        );
        subproto_req
            .headers_mut()
            .insert("Origin", HeaderValue::from_static("http://localhost:1420"));
        let (mut ws2, resp2) = connect_async(subproto_req).await.unwrap();
        assert_eq!(
            resp2
                .headers()
                .get("Sec-WebSocket-Protocol")
                .unwrap()
                .to_str()
                .unwrap(),
            format!("bearer.{token}")
        );
        let msg2 = ws2.next().await.unwrap().unwrap();
        assert_eq!(msg2.into_data().as_ref(), &[1, 2, 3, 4]);

        server.await.unwrap();
    }
}
