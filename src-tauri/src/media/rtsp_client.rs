use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::Bytes;
use futures_util::StreamExt;
use retina::client::{
    Credentials, PlayOptions, Session, SessionOptions, SetupOptions, StreamDirection,
    TcpTransportOptions, Transport, UdpTransportOptions,
};
use retina::codec::{CodecItem, ParametersRef};
use tokio::sync::watch;
use url::Url;

use crate::media::bus::{
    avcc_to_annex_b, extract_avcc_sps_pps, prepare_keyframe_annex_b, AudioChunk, AudioCodec,
    AudioStreamConfig, MediaBus, MediaFrame, VideoAccessUnit, VideoCodec, VideoStreamConfig,
};
use crate::models::TransportProtocol;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RtspError {
    Auth(String),
    Transient(String),
}

impl std::fmt::Display for RtspError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Auth(msg) => write!(f, "Authentication failed: {msg}"),
            Self::Transient(msg) => write!(f, "{msg}"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct StreamTelemetry {
    pub codec: VideoCodec,
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    pub bitrate_kbps: u32,
}

fn classify_retina_error(err: &impl std::fmt::Display) -> RtspError {
    let msg = err.to_string();
    let lower = msg.to_ascii_lowercase();
    if lower.contains("401")
        || lower.contains("403")
        || lower.contains("unauthorized")
        || lower.contains("authentication")
    {
        RtspError::Auth("Camera rejected RTSP credentials".into())
    } else {
        RtspError::Transient(msg)
    }
}

fn codec_from_rfc6381(rfc: &str) -> VideoCodec {
    let lower = rfc.to_ascii_lowercase();
    if lower.starts_with("hvc1") || lower.starts_with("hev1") || lower.contains("265") {
        VideoCodec::H265
    } else if lower.starts_with("avc1") || lower.contains("264") {
        VideoCodec::H264
    } else {
        VideoCodec::Other
    }
}

pub async fn run_rtsp_ingest<F>(
    rtsp_uri: &str,
    username: &str,
    password: Option<&str>,
    transport: TransportProtocol,
    bus: Arc<MediaBus>,
    mut stop_rx: watch::Receiver<bool>,
    mut on_telemetry: F,
) -> Result<(), RtspError>
where
    F: FnMut(StreamTelemetry) + Send,
{
    let parsed_url = Url::parse(rtsp_uri)
        .map_err(|e| RtspError::Transient(format!("Invalid RTSP URL: {e}")))?;

    let mut options = SessionOptions::default();
    if !username.trim().is_empty() || password.is_some() {
        options = options.creds(Some(Credentials {
            username: username.trim().to_string(),
            password: password.unwrap_or_default().to_string(),
        }));
    }

    let mut session = tokio::time::timeout(
        Duration::from_secs(8),
        Session::describe(parsed_url, options),
    )
    .await
    .map_err(|_| RtspError::Transient("RTSP DESCRIBE timed out".into()))?
    .map_err(|e| classify_retina_error(&e))?;

    let mut video_idx: Option<usize> = None;
    let mut audio_idx: Option<usize> = None;
    let mut codec = VideoCodec::H264;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut cached_sps_pps = None;
    let mut video_config: Option<VideoStreamConfig> = None;
    let mut audio_config: Option<AudioStreamConfig> = None;

    for (idx, stream) in session.streams().iter().enumerate() {
        if stream.direction() != StreamDirection::Receiving {
            continue;
        }
        if stream.media() == "video" && video_idx.is_none() {
            video_idx = Some(idx);
            if let Some(ParametersRef::Video(vp)) = stream.parameters() {
                codec = codec_from_rfc6381(vp.rfc6381_codec());
                let (w, h) = vp.pixel_dimensions();
                width = w;
                height = h;
                if codec == VideoCodec::H264 {
                    cached_sps_pps = extract_avcc_sps_pps(vp.extra_data());
                }
                video_config = Some(VideoStreamConfig {
                    codec,
                    width,
                    height,
                    rfc6381_codec: vp.rfc6381_codec().to_string(),
                    avcc_extra_data: Bytes::copy_from_slice(vp.extra_data()),
                });
            }
        } else if stream.media() == "audio" && audio_idx.is_none() {
            let detected_codec = AudioCodec::from_encoding_name(stream.encoding_name());
            if detected_codec != AudioCodec::Other {
                audio_idx = Some(idx);
                let channels = stream.channels().map(|c| c.get()).unwrap_or(1);
                let sample_rate = stream.clock_rate_hz().max(8_000);
                let (extra_data, mp4_sample_entry) =
                    if let Some(ParametersRef::Audio(ap)) = stream.parameters() {
                        let se = ap.mp4_sample_entry().build().ok().map(Bytes::from);
                        (Bytes::copy_from_slice(ap.extra_data()), se)
                    } else {
                        (Bytes::new(), None)
                    };
                audio_config = Some(AudioStreamConfig {
                    codec: detected_codec,
                    sample_rate,
                    channels,
                    extra_data,
                    mp4_sample_entry,
                });
            }
        }
    }

    let video_stream_idx = video_idx
        .ok_or_else(|| RtspError::Transient("RTSP stream has no video track".into()))?;

    bus.set_video_config(video_config).await;
    bus.set_audio_config(audio_config.clone()).await;

    let make_transport = || match transport {
        TransportProtocol::Tcp => Transport::Tcp(TcpTransportOptions::default()),
        TransportProtocol::Udp => Transport::Udp(UdpTransportOptions::default()),
    };

    tokio::time::timeout(
        Duration::from_secs(8),
        session.setup(
            video_stream_idx,
            SetupOptions::default().transport(make_transport()),
        ),
    )
    .await
    .map_err(|_| RtspError::Transient("RTSP SETUP timed out".into()))?
    .map_err(|e| classify_retina_error(&e))?;

    let mut active_audio_idx: Option<usize> = None;
    if let Some(a_idx) = audio_idx {
        let audio_setup = tokio::time::timeout(
            Duration::from_secs(8),
            session.setup(a_idx, SetupOptions::default().transport(make_transport())),
        )
        .await;
        if matches!(audio_setup, Ok(Ok(()))) {
            active_audio_idx = Some(a_idx);
        } else {
            bus.set_audio_config(None).await;
        }
    }

    let session = tokio::time::timeout(Duration::from_secs(8), session.play(PlayOptions::default()))
        .await
        .map_err(|_| RtspError::Transient("RTSP PLAY timed out".into()))?
        .map_err(|e| classify_retina_error(&e))?;

    let mut demuxed = session.demuxed().map_err(|e| classify_retina_error(&e))?;

    on_telemetry(StreamTelemetry {
        codec,
        width,
        height,
        fps: 0.0,
        bitrate_kbps: 0,
    });

    let mut window_start = Instant::now();
    let mut frames_in_window = 0u32;
    let mut bytes_in_window = 0u64;
    let stall_timeout = Duration::from_secs(15);
    let stall = tokio::time::sleep(stall_timeout);
    tokio::pin!(stall);

    loop {
        tokio::select! {
            changed = stop_rx.changed() => {
                if changed.is_err() || *stop_rx.borrow() {
                    return Ok(());
                }
            }
            () = &mut stall => {
                return Err(RtspError::Transient("RTSP stream stalled (no media for 15s)".into()));
            }
            item = demuxed.next() => {
                let Some(res) = item else {
                    return Err(RtspError::Transient("RTSP stream ended".into()));
                };
                stall.as_mut().reset(tokio::time::Instant::now() + stall_timeout);
                let codec_item = res.map_err(|e| classify_retina_error(&e))?;
                match codec_item {
                    CodecItem::VideoFrame(vf) => {
                        if vf.stream_id() != video_stream_idx {
                            continue;
                        }

                        if vf.has_new_parameters() {
                            if let Some(ParametersRef::Video(vp)) =
                                demuxed.streams()[video_stream_idx].parameters()
                            {
                                codec = codec_from_rfc6381(vp.rfc6381_codec());
                                let (w, h) = vp.pixel_dimensions();
                                width = w;
                                height = h;
                                if codec == VideoCodec::H264 {
                                    cached_sps_pps = extract_avcc_sps_pps(vp.extra_data());
                                }
                                bus.set_video_config(Some(VideoStreamConfig {
                                    codec,
                                    width,
                                    height,
                                    rfc6381_codec: vp.rfc6381_codec().to_string(),
                                    avcc_extra_data: Bytes::copy_from_slice(vp.extra_data()),
                                }))
                                .await;
                            }
                        }

                        let is_keyframe = vf.is_random_access_point();
                        let ts_90khz = vf.timestamp().timestamp() as u64;
                        let mut annex_b = avcc_to_annex_b(vf.data());
                        if is_keyframe && codec == VideoCodec::H264 {
                            annex_b = prepare_keyframe_annex_b(annex_b, cached_sps_pps.as_deref());
                        }

                        bytes_in_window += annex_b.len() as u64;
                        frames_in_window += 1;

                        let au = VideoAccessUnit {
                            data: annex_b,
                            timestamp_90khz: ts_90khz,
                            is_keyframe,
                            codec,
                            width,
                            height,
                        };
                        bus.publish(MediaFrame::Video(au));

                        let elapsed = window_start.elapsed();
                        if elapsed >= Duration::from_secs(1) {
                            let secs = elapsed.as_secs_f32().max(0.001);
                            let fps = frames_in_window as f32 / secs;
                            let bitrate_kbps = ((bytes_in_window as f32 * 8.0) / 1000.0 / secs) as u32;
                            on_telemetry(StreamTelemetry {
                                codec,
                                width,
                                height,
                                fps,
                                bitrate_kbps,
                            });
                            window_start = Instant::now();
                            frames_in_window = 0;
                            bytes_in_window = 0;
                        }
                    }
                    CodecItem::AudioFrame(af) => {
                        if Some(af.stream_id()) != active_audio_idx {
                            continue;
                        }
                        if let Some(ref cfg) = audio_config {
                            let ts = af.timestamp().timestamp() as u64;
                            let frame_len = af.frame_length().get();
                            let data = Bytes::copy_from_slice(af.data());
                            bus.publish(MediaFrame::Audio(AudioChunk {
                                data,
                                timestamp: ts,
                                sample_rate: cfg.sample_rate,
                                channels: cfg.channels,
                                codec: cfg.codec,
                                frame_length: frame_len,
                            }));
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}
