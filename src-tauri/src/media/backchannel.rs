use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use retina::client::{
    Credentials, PlayOptions, Session, SessionOptions, SetupOptions, StreamDirection,
    TcpTransportOptions, Transport,
};
use retina::rtp::SendingPacket;
use serde::Serialize;
use tokio::sync::{mpsc, watch, Mutex};
use url::Url;

use crate::error::AppError;
use crate::media::audio_codec::encode_pcm_i16_le_for_backchannel;
use crate::media::supervisor::MediaManager;
use crate::storage::{CredentialStore, Database};

const BACKCHANNEL_INACTIVITY_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TalkbackSessionDto {
    pub camera_id: String,
    pub codec: String,
    pub sample_rate: u32,
}

struct ActiveBackchannel {
    session_id: u64,
    audio_tx: mpsc::Sender<Vec<u8>>,
    stop_tx: watch::Sender<bool>,
    task: tokio::task::JoinHandle<()>,
}

impl ActiveBackchannel {
    async fn stop(self) {
        let _ = self.stop_tx.send(true);
        let _ = self.task.await;
    }
}

pub struct BackchannelManager {
    db: Arc<Database>,
    credentials: Arc<dyn CredentialStore>,
    sessions: Arc<Mutex<HashMap<String, ActiveBackchannel>>>,
    next_id: AtomicU64,
}

impl BackchannelManager {
    pub fn new(db: Arc<Database>, credentials: Arc<dyn CredentialStore>) -> Self {
        Self {
            db,
            credentials,
            sessions: Arc::new(Mutex::new(HashMap::new())),
            next_id: AtomicU64::new(1),
        }
    }

    pub async fn start(&self, camera_id: &str) -> Result<TalkbackSessionDto, AppError> {
        // Only one active talkback channel at a time to prevent mic/speaker contention.
        self.shutdown_all().await;

        let camera = self
            .db
            .get_camera(camera_id)?
            .ok_or_else(|| AppError::NotFound(format!("Camera {camera_id} not found")))?;

        let (_, rtsp_uri) = MediaManager::resolve_profile(&camera, camera.preferred_profile_token.as_deref())?;
        let parsed_url = Url::parse(&rtsp_uri)
            .map_err(|e| AppError::Rtsp(format!("Invalid RTSP URL for backchannel: {e}")))?;

        let password = self.credentials.get_password(camera_id)?;
        let mut options = SessionOptions::default().backchannel(true);
        if !camera.username.trim().is_empty() || password.is_some() {
            options = options.creds(Some(Credentials {
                username: camera.username.trim().to_string(),
                password: password.unwrap_or_default(),
            }));
        }

        let mut session = tokio::time::timeout(
            Duration::from_secs(6),
            Session::describe(parsed_url, options),
        )
        .await
        .map_err(|_| AppError::Rtsp("RTSP backchannel DESCRIBE timed out".into()))?
        .map_err(|e| {
            let msg = e.to_string();
            let lower = msg.to_ascii_lowercase();
            if lower.contains("401") || lower.contains("403") || lower.contains("unauthorized") {
                AppError::Auth("Camera rejected RTSP backchannel credentials".into())
            } else {
                AppError::Onvif(format!("Backchannel DESCRIBE failed: {msg}"))
            }
        })?;

        let (stream_id, encoding_name, clock_rate) = session
            .streams()
            .iter()
            .enumerate()
            .find(|(_, s)| s.direction() == StreamDirection::Sending && s.media() == "audio")
            .map(|(idx, s)| (idx, s.encoding_name().to_string(), s.clock_rate_hz().max(8_000)))
            .ok_or_else(|| {
                AppError::Onvif("Camera does not advertise an ONVIF audio backchannel".into())
            })?;

        tokio::time::timeout(
            Duration::from_secs(6),
            session.setup(
                stream_id,
                SetupOptions::default().transport(Transport::Tcp(TcpTransportOptions::default())),
            ),
        )
        .await
        .map_err(|_| AppError::Rtsp("Backchannel SETUP timed out".into()))?
        .map_err(|e| AppError::Rtsp(format!("Backchannel SETUP failed: {e}")))?;

        let session = tokio::time::timeout(
            Duration::from_secs(6),
            session.play(PlayOptions::default()),
        )
        .await
        .map_err(|_| AppError::Rtsp("Backchannel PLAY timed out".into()))?
        .map_err(|e| AppError::Rtsp(format!("Backchannel PLAY failed: {e}")))?;

        let (audio_tx, audio_rx) = mpsc::channel::<Vec<u8>>(32);
        let (stop_tx, stop_rx) = watch::channel(false);
        let session_id = self.next_id.fetch_add(1, Ordering::Relaxed);

        let enc_clone = encoding_name.clone();
        let sessions_ref = Arc::clone(&self.sessions);
        let cam_id_clone = camera_id.to_string();
        // Hold sessions lock across spawn and insert so immediate exit cannot race remove before insert.
        let mut guard = self.sessions.lock().await;
        let task = tokio::spawn(async move {
            run_backchannel_loop(
                session,
                stream_id,
                enc_clone,
                clock_rate,
                audio_rx,
                stop_rx,
            )
            .await;
            let mut active_guard = sessions_ref.lock().await;
            if active_guard
                .get(&cam_id_clone)
                .is_some_and(|s| s.session_id == session_id)
            {
                active_guard.remove(&cam_id_clone);
            }
        });

        guard.insert(
            camera_id.to_string(),
            ActiveBackchannel {
                session_id,
                audio_tx,
                stop_tx,
                task,
            },
        );
        drop(guard);

        Ok(TalkbackSessionDto {
            camera_id: camera_id.to_string(),
            codec: encoding_name,
            sample_rate: clock_rate,
        })
    }

    pub async fn send_audio(&self, camera_id: &str, pcm_i16_le: Vec<u8>) -> Result<(), AppError> {
        if pcm_i16_le.is_empty() {
            return Ok(());
        }
        let sender = {
            let guard = self.sessions.lock().await;
            guard.get(camera_id).map(|s| s.audio_tx.clone())
        };
        let Some(tx) = sender else {
            return Err(AppError::NotFound(format!(
                "No active talkback session for camera {camera_id}"
            )));
        };
        match tx.try_send(pcm_i16_le) {
            Ok(()) | Err(mpsc::error::TrySendError::Full(_)) => Ok(()),
            Err(mpsc::error::TrySendError::Closed(_)) => {
                self.sessions.lock().await.remove(camera_id);
                Err(AppError::Rtsp("Talkback session closed".into()))
            }
        }
    }

    pub async fn stop(&self, camera_id: &str) -> Result<(), AppError> {
        let handle = self.sessions.lock().await.remove(camera_id);
        if let Some(h) = handle {
            h.stop().await;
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

fn rtp_chunk_bytes_for_20ms(encoding_name: &str, clock_rate: u32) -> usize {
    let samples_20ms = (clock_rate as usize / 50).max(160);
    if encoding_name.eq_ignore_ascii_case("l16") {
        samples_20ms * 2
    } else {
        samples_20ms
    }
}

async fn run_backchannel_loop(
    session: retina::client::Session<retina::client::Playing>,
    stream_id: usize,
    encoding_name: String,
    clock_rate: u32,
    mut audio_rx: mpsc::Receiver<Vec<u8>>,
    mut stop_rx: watch::Receiver<bool>,
) {
    tokio::pin!(session);
    let chunk_size = rtp_chunk_bytes_for_20ms(&encoding_name, clock_rate);
    let bytes_per_sample: u32 = if encoding_name.eq_ignore_ascii_case("l16") {
        2
    } else {
        1
    };
    let mut rtp_ts: u32 = 0;
    let mut first_packet = true;
    let inactivity = tokio::time::sleep(BACKCHANNEL_INACTIVITY_TIMEOUT);
    tokio::pin!(inactivity);

    loop {
        tokio::select! {
            changed = stop_rx.changed() => {
                if changed.is_err() || *stop_rx.borrow() {
                    break;
                }
            }
            () = &mut inactivity => {
                break;
            }
            item = session.next() => {
                match item {
                    Some(Ok(_)) => {}
                    Some(Err(_)) | None => break,
                }
            }
            maybe_pcm = audio_rx.recv() => {
                let Some(pcm_le) = maybe_pcm else {
                    break;
                };
                inactivity
                    .as_mut()
                    .reset(tokio::time::Instant::now() + BACKCHANNEL_INACTIVITY_TIMEOUT);

                let encoded = encode_pcm_i16_le_for_backchannel(
                    &pcm_le,
                    &encoding_name,
                    clock_rate,
                    clock_rate,
                );
                if encoded.is_empty() {
                    continue;
                }

                let mut offset = 0usize;
                while offset < encoded.len() {
                    let end = (offset + chunk_size).min(encoded.len());
                    let slice = encoded.slice(offset..end);
                    let sample_count = (slice.len() as u32 / bytes_per_sample).max(1);
                    let pkt = SendingPacket::new(stream_id, rtp_ts, slice).mark(first_packet);
                    first_packet = false;
                    rtp_ts = rtp_ts.wrapping_add(sample_count);
                    if session.as_mut().send(pkt).await.is_err() {
                        return;
                    }
                    offset = end;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{rtp_chunk_bytes_for_20ms, ActiveBackchannel, BackchannelManager};
    use crate::error::AppError;
    use crate::storage::credentials::test_support::MemoryCredentialStore;
    use crate::storage::Database;
    use std::sync::Arc;
    use std::time::Instant;
    use tokio::sync::{mpsc, watch};

    #[test]
    fn computes_20ms_rtp_payload_size_for_g711_and_l16() {
        assert_eq!(rtp_chunk_bytes_for_20ms("PCMU", 8_000), 160);
        assert_eq!(rtp_chunk_bytes_for_20ms("PCMA", 8_000), 160);
        assert_eq!(rtp_chunk_bytes_for_20ms("L16", 16_000), 640);
    }

    #[tokio::test]
    async fn send_audio_clears_closed_session_and_returns_error() {
        let mgr = BackchannelManager::new(
            Arc::new(Database::open_in_memory().unwrap()),
            Arc::new(MemoryCredentialStore::default()),
        );
        let (audio_tx, audio_rx) = mpsc::channel(4);
        let (stop_tx, _stop_rx) = watch::channel(false);
        drop(audio_rx);
        mgr.sessions.lock().await.insert(
            "cam-1".into(),
            ActiveBackchannel {
                session_id: 1,
                audio_tx,
                stop_tx,
                task: tokio::spawn(async {}),
            },
        );
        let err = mgr.send_audio("cam-1", vec![1, 2, 3, 4]).await.unwrap_err();
        assert!(matches!(err, AppError::Rtsp(_)));
        assert!(!mgr.sessions.lock().await.contains_key("cam-1"));
        let _ = Instant::now();
    }
}
