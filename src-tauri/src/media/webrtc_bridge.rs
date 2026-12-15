use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Instant;

use str0m::change::SdpOffer;
use str0m::format::Codec;
use str0m::media::{Frequency, MediaKind, MediaTime, Mid};
use str0m::net::{Protocol, Receive};
use str0m::{Candidate, Event, Input, Output, Rtc, RtcConfig};
use tokio::net::UdpSocket;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::watch;

use crate::error::AppError;
use crate::media::audio_codec::AacToPcmuTranscoder;
use crate::media::bus::{AudioCodec, MediaBus, MediaFrame, VideoCodec};

pub struct WebRtcPeerHandle {
    stop_tx: watch::Sender<bool>,
    task: tokio::task::JoinHandle<()>,
}

impl WebRtcPeerHandle {
    pub async fn stop(self) {
        let _ = self.stop_tx.send(true);
        let _ = self.task.await;
    }
}

pub fn accept_loopback_offer(
    sdp_offer: &str,
    local_addr: SocketAddr,
    now: Instant,
) -> Result<(Rtc, String), AppError> {
    let offer = SdpOffer::from_sdp_string(sdp_offer)
        .map_err(|e| AppError::WebRtc(format!("Invalid SDP offer: {e}")))?;

    let mut rtc = RtcConfig::new()
        .clear_codecs()
        .enable_h264(true)
        .enable_pcmu(true, false)
        .enable_pcma(true, false)
        .enable_opus(true, false)
        .build(now);

    let candidate = Candidate::host(local_addr, "udp")
        .map_err(|e| AppError::WebRtc(format!("Failed creating loopback ICE candidate: {e}")))?;
    rtc.add_local_candidate(candidate);

    let answer = rtc
        .sdp_api()
        .accept_offer(offer)
        .map_err(|e| AppError::WebRtc(format!("Failed accepting SDP offer: {e}")))?;

    Ok((rtc, answer.to_sdp_string()))
}

pub async fn start_loopback_peer(
    sdp_offer: &str,
    bus: Arc<MediaBus>,
) -> Result<(String, WebRtcPeerHandle), AppError> {
    let bind_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0);
    let socket = UdpSocket::bind(bind_addr)
        .await
        .map_err(|e| AppError::WebRtc(format!("Failed binding loopback UDP socket: {e}")))?;
    let local_addr = socket
        .local_addr()
        .map_err(|e| AppError::WebRtc(format!("Failed reading loopback socket address: {e}")))?;

    let (rtc, answer_sdp) = accept_loopback_offer(sdp_offer, local_addr, Instant::now())?;
    let (stop_tx, stop_rx) = watch::channel(false);

    let task = tokio::spawn(run_peer_loop(rtc, socket, local_addr, bus, stop_rx));

    Ok((answer_sdp, WebRtcPeerHandle { stop_tx, task }))
}

async fn drain_outputs(
    rtc: &mut Rtc,
    socket: &UdpSocket,
    video_mid: &mut Option<Mid>,
    audio_mid: &mut Option<Mid>,
    connected: &mut bool,
) -> Option<Instant> {
    loop {
        match rtc.poll_output() {
            Ok(Output::Timeout(timeout)) => return Some(timeout),
            Ok(Output::Transmit(transmit)) => {
                let _ = socket.send_to(&transmit.contents, transmit.destination).await;
            }
            Ok(Output::Event(event)) => match event {
                Event::Connected => {
                    *connected = true;
                }
                Event::IceConnectionStateChange(state) => {
                    use str0m::IceConnectionState;
                    if matches!(
                        state,
                        IceConnectionState::Connected | IceConnectionState::Completed
                    ) {
                        *connected = true;
                    } else if matches!(state, IceConnectionState::Disconnected) {
                        *connected = false;
                    }
                }
                Event::MediaAdded(added) => match added.kind {
                    MediaKind::Video => *video_mid = Some(added.mid),
                    MediaKind::Audio => *audio_mid = Some(added.mid),
                },
                _ => {}
            },
            Err(_) => return None,
        }
    }
}

const DEFAULT_FRAME_STEP_90KHZ: u64 = 3_000;
const MAX_NORMAL_TS_DELTA_90KHZ: u64 = 90_000 * 10;

pub fn advance_monotonic_90khz_ts(
    prev_raw: Option<u64>,
    accum: u64,
    current_raw: u64,
) -> (Option<u64>, u64) {
    let Some(prev) = prev_raw else {
        return (Some(current_raw), 0);
    };
    let delta = current_raw.wrapping_sub(prev) & 0xFFFF_FFFF;
    let step = if delta > 0 && delta <= MAX_NORMAL_TS_DELTA_90KHZ {
        delta
    } else if delta == 0 {
        0
    } else {
        DEFAULT_FRAME_STEP_90KHZ
    };
    (Some(current_raw), accum.saturating_add(step))
}

pub fn update_dimensions_needs_keyframe(
    last_dimensions: &mut Option<(u32, u32)>,
    width: u32,
    height: u32,
) -> bool {
    if width == 0 || height == 0 {
        return false;
    }
    let next = (width, height);
    let changed = matches!(*last_dimensions, Some(prev) if prev != next);
    *last_dimensions = Some(next);
    changed
}

async fn run_peer_loop(
    mut rtc: Rtc,
    socket: UdpSocket,
    local_addr: SocketAddr,
    bus: Arc<MediaBus>,
    mut stop_rx: watch::Receiver<bool>,
) {
    let mut rx = bus.subscribe();
    let mut buf = vec![0u8; 65_536];
    let mut video_mid: Option<Mid> = None;
    let mut audio_mid: Option<Mid> = None;
    let mut connected = false;
    let mut awaiting_keyframe = true;
    let mut last_dimensions: Option<(u32, u32)> = None;
    let mut prev_raw_ts: Option<u64> = None;
    let mut accum_ts_90khz: u64 = 0;
    let mut accum_audio_ts_8khz: u64 = 0;
    let mut accum_opus_ts_48khz: u64 = 0;
    let mut aac_transcoder: Option<(u32, u16, Option<AacToPcmuTranscoder>)> = None;

    loop {
        let Some(timeout) = drain_outputs(
            &mut rtc,
            &socket,
            &mut video_mid,
            &mut audio_mid,
            &mut connected,
        )
        .await
        else {
            break;
        };

        let sleep_dur = timeout.saturating_duration_since(Instant::now());
        tokio::select! {
            changed = stop_rx.changed() => {
                if changed.is_err() || *stop_rx.borrow() {
                    break;
                }
            }
            _ = tokio::time::sleep(sleep_dur) => {
                if rtc.handle_input(Input::Timeout(Instant::now())).is_err() {
                    break;
                }
            }
            recv = socket.recv_from(&mut buf) => {
                match recv {
                    Ok((len, source)) => {
                        if let Ok(contents) = (&buf[..len]).try_into() {
                            let input = Input::Receive(
                                Instant::now(),
                                Receive {
                                    proto: Protocol::Udp,
                                    source,
                                    destination: local_addr,
                                    contents,
                                },
                            );
                            if rtc.handle_input(input).is_err() {
                                break;
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
            frame_res = rx.recv() => {
                match frame_res {
                    Ok(MediaFrame::Video(au)) => {
                        if au.codec != VideoCodec::H264 || !connected {
                            awaiting_keyframe = true;
                            continue;
                        }
                        if update_dimensions_needs_keyframe(&mut last_dimensions, au.width, au.height) {
                            awaiting_keyframe = true;
                        }
                        if awaiting_keyframe {
                            if !au.is_keyframe {
                                continue;
                            }
                            awaiting_keyframe = false;
                        }

                        let Some(mid) = video_mid else {
                            continue;
                        };
                        let Some(writer) = rtc.writer(mid) else {
                            continue;
                        };
                        let Some(pt) = writer
                            .payload_params()
                            .find(|p| p.spec().codec == Codec::H264)
                            .map(|p| p.pt())
                        else {
                            continue;
                        };

                        let (next_prev, next_accum) =
                            advance_monotonic_90khz_ts(prev_raw_ts, accum_ts_90khz, au.timestamp_90khz);
                        prev_raw_ts = next_prev;
                        accum_ts_90khz = next_accum;
                        let media_time = MediaTime::new(accum_ts_90khz, Frequency::NINETY_KHZ);
                        if writer.write(pt, Instant::now(), media_time, &*au.data).is_err() {
                            awaiting_keyframe = true;
                        }
                    }
                    Ok(MediaFrame::Audio(chunk)) => {
                        if !connected {
                            continue;
                        }
                        let Some(mid) = audio_mid else {
                            continue;
                        };
                        let needs_aac_rebuild = chunk.codec == AudioCodec::Aac
                            && !matches!(
                                aac_transcoder,
                                Some((sr, ch, _)) if sr == chunk.sample_rate && ch == chunk.channels
                            );
                        if needs_aac_rebuild {
                            let built = if let Some(cfg) = bus.audio_config().await {
                                AacToPcmuTranscoder::new(
                                    cfg.sample_rate,
                                    cfg.channels,
                                    &cfg.extra_data,
                                )
                                .ok()
                            } else {
                                AacToPcmuTranscoder::new(chunk.sample_rate, chunk.channels, &[])
                                    .ok()
                            };
                            aac_transcoder = Some((chunk.sample_rate, chunk.channels, built));
                        }

                        match chunk.codec {
                            AudioCodec::Pcmu | AudioCodec::Pcma => {
                                let target_codec = if chunk.codec == AudioCodec::Pcma {
                                    Codec::PCMA
                                } else {
                                    Codec::PCMU
                                };
                                let pt = {
                                    let Some(writer) = rtc.writer(mid) else {
                                        continue;
                                    };
                                    let Some(pt) = writer
                                        .payload_params()
                                        .find(|p| p.spec().codec == target_codec)
                                        .map(|p| p.pt())
                                    else {
                                        continue;
                                    };
                                    pt
                                };
                                for slice in chunk.data.chunks(160) {
                                    if slice.is_empty() {
                                        continue;
                                    }
                                    let Some(writer) = rtc.writer(mid) else {
                                        break;
                                    };
                                    let media_time =
                                        MediaTime::new(accum_audio_ts_8khz, Frequency::EIGHT_KHZ);
                                    let _ = writer.write(pt, Instant::now(), media_time, slice);
                                    accum_audio_ts_8khz =
                                        accum_audio_ts_8khz.saturating_add(slice.len() as u64);
                                }
                            }
                            AudioCodec::Opus => {
                                let Some(writer) = rtc.writer(mid) else {
                                    continue;
                                };
                                let Some(pt) = writer
                                    .payload_params()
                                    .find(|p| p.spec().codec == Codec::Opus)
                                    .map(|p| p.pt())
                                else {
                                    continue;
                                };
                                let step = if chunk.frame_length > 0 {
                                    u64::from(chunk.frame_length)
                                } else {
                                    960
                                };
                                let media_time =
                                    MediaTime::new(accum_opus_ts_48khz, Frequency::FORTY_EIGHT_KHZ);
                                let _ = writer.write(pt, Instant::now(), media_time, &*chunk.data);
                                accum_opus_ts_48khz = accum_opus_ts_48khz.saturating_add(step);
                            }
                            AudioCodec::Aac => {
                                let Some((_, _, Some(ref mut transcoder))) = aac_transcoder else {
                                    continue;
                                };
                                let Ok(pcmu_bytes) = transcoder.decode_to_pcmu_8khz(&chunk.data)
                                else {
                                    continue;
                                };
                                let pt = {
                                    let Some(writer) = rtc.writer(mid) else {
                                        continue;
                                    };
                                    let Some(pt) = writer
                                        .payload_params()
                                        .find(|p| p.spec().codec == Codec::PCMU)
                                        .map(|p| p.pt())
                                    else {
                                        continue;
                                    };
                                    pt
                                };
                                for slice in pcmu_bytes.chunks(160) {
                                    if slice.is_empty() {
                                        continue;
                                    }
                                    let Some(writer) = rtc.writer(mid) else {
                                        break;
                                    };
                                    let media_time =
                                        MediaTime::new(accum_audio_ts_8khz, Frequency::EIGHT_KHZ);
                                    let _ = writer.write(pt, Instant::now(), media_time, slice);
                                    accum_audio_ts_8khz =
                                        accum_audio_ts_8khz.saturating_add(slice.len() as u64);
                                }
                            }
                            AudioCodec::Other => {}
                        }
                    }
                    Err(RecvError::Lagged(_)) => {
                        awaiting_keyframe = true;
                    }
                    Err(RecvError::Closed) => break,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};
    use std::time::Instant;

    use super::{accept_loopback_offer, advance_monotonic_90khz_ts};

    const SAMPLE_BROWSER_H264_OFFER: &str = "\
v=0\r\n\
o=- 123456789 2 IN IP4 127.0.0.1\r\n\
s=-\r\n\
t=0 0\r\n\
a=group:BUNDLE 0\r\n\
a=msid-semantic: WMS\r\n\
m=video 9 UDP/TLS/RTP/SAVPF 96 97\r\n\
c=IN IP4 0.0.0.0\r\n\
a=rtcp:9 IN IP4 0.0.0.0\r\n\
a=ice-ufrag:testufrag\r\n\
a=ice-pwd:testpassword123456789012\r\n\
a=ice-options:trickle\r\n\
a=fingerprint:sha-256 00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF\r\n\
a=setup:actpass\r\n\
a=mid:0\r\n\
a=recvonly\r\n\
a=rtcp-mux\r\n\
a=rtpmap:96 H264/90000\r\n\
a=fmtp:96 level-asymmetry-allowed=1;packetization-mode=1;profile-level-id=42e01f\r\n\
a=rtpmap:97 H264/90000\r\n\
a=fmtp:97 level-asymmetry-allowed=1;packetization-mode=1;profile-level-id=42001f\r\n";

    #[test]
    fn accepts_browser_h264_recvonly_offer_with_loopback_candidate() {
        let local = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 54321);
        let (_rtc, answer) =
            accept_loopback_offer(SAMPLE_BROWSER_H264_OFFER, local, Instant::now()).unwrap();
        assert!(answer.contains("127.0.0.1"));
        assert!(answer.contains("54321"));
        assert!(answer.contains("H264/90000"));
        assert!(answer.contains("a=sendonly"));
    }

    #[test]
    fn accepts_browser_video_and_audio_recvonly_offer() {
        let dual_offer = "\
v=0\r\n\
o=- 123456789 2 IN IP4 127.0.0.1\r\n\
s=-\r\n\
t=0 0\r\n\
a=group:BUNDLE 0 1\r\n\
a=msid-semantic: WMS\r\n\
m=video 9 UDP/TLS/RTP/SAVPF 96\r\n\
c=IN IP4 0.0.0.0\r\n\
a=rtcp:9 IN IP4 0.0.0.0\r\n\
a=ice-ufrag:testufrag\r\n\
a=ice-pwd:testpassword123456789012\r\n\
a=fingerprint:sha-256 00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF\r\n\
a=setup:actpass\r\n\
a=mid:0\r\n\
a=recvonly\r\n\
a=rtcp-mux\r\n\
a=rtpmap:96 H264/90000\r\n\
a=fmtp:96 level-asymmetry-allowed=1;packetization-mode=1;profile-level-id=42e01f\r\n\
m=audio 9 UDP/TLS/RTP/SAVPF 111 0 8\r\n\
c=IN IP4 0.0.0.0\r\n\
a=rtcp:9 IN IP4 0.0.0.0\r\n\
a=ice-ufrag:testufrag\r\n\
a=ice-pwd:testpassword123456789012\r\n\
a=fingerprint:sha-256 00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF\r\n\
a=setup:actpass\r\n\
a=mid:1\r\n\
a=recvonly\r\n\
a=rtcp-mux\r\n\
a=rtpmap:111 opus/48000/2\r\n\
a=rtpmap:0 PCMU/8000\r\n\
a=rtpmap:8 PCMA/8000\r\n";

        let local = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 54322);
        let (_rtc, answer) = accept_loopback_offer(dual_offer, local, Instant::now()).unwrap();
        assert!(answer.contains("m=video"));
        assert!(answer.contains("m=audio"));
        assert!(answer.contains("PCMU/8000") || answer.contains("opus/48000"));
        assert_eq!(answer.matches("a=sendonly").count(), 2);
    }

    #[test]
    fn monotonic_90khz_ts_handles_wraparound_and_profile_switch_jumps() {
        let (prev, ts) = advance_monotonic_90khz_ts(None, 0, 0xFFFF_F000);
        assert_eq!(ts, 0);

        // Wrap past 32-bit boundary (+6000 ticks)
        let (prev, ts) = advance_monotonic_90khz_ts(prev, ts, 0x0000_0770);
        assert_eq!(ts, 6_000);

        // Large backward jump (e.g. profile switch to new substream RTP clock)
        let (_prev, ts) = advance_monotonic_90khz_ts(prev, ts, 500_000_000);
        assert_eq!(ts, 9_000);
    }

    #[test]
    fn dimension_change_requires_keyframe_resync() {
        use super::update_dimensions_needs_keyframe;

        let mut last = None;
        // First non-zero frame initializes dimensions without forcing extra resync
        assert!(!update_dimensions_needs_keyframe(&mut last, 1920, 1080));
        assert_eq!(last, Some((1920, 1080)));
        // Same dimensions keep normal flow
        assert!(!update_dimensions_needs_keyframe(&mut last, 1920, 1080));
        // Switching to substream resolution triggers keyframe resync
        assert!(update_dimensions_needs_keyframe(&mut last, 640, 360));
        assert_eq!(last, Some((640, 360)));
        // Zero dimensions do not clobber known dimensions
        assert!(!update_dimensions_needs_keyframe(&mut last, 0, 0));
        assert_eq!(last, Some((640, 360)));
    }
}
