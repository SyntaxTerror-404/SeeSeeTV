use bytes::{BufMut, Bytes, BytesMut};
use tokio::sync::{broadcast, RwLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoCodec {
    H264,
    H265,
    Other,
}

impl VideoCodec {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::H264 => "H264",
            Self::H265 => "H265",
            Self::Other => "OTHER",
        }
    }

    pub fn from_rfc6381(rfc: &str) -> Self {
        let lower = rfc.to_ascii_lowercase();
        if lower.starts_with("hvc1") || lower.starts_with("hev1") || lower.contains("265") {
            Self::H265
        } else if lower.starts_with("avc1") || lower.contains("264") {
            Self::H264
        } else {
            Self::Other
        }
    }
}

pub fn is_rtsp_auth_error(msg: &str) -> bool {
    let lower = msg.to_ascii_lowercase();
    lower.contains("401")
        || lower.contains("403")
        || lower.contains("unauthorized")
        || lower.contains("authentication")
}

#[derive(Debug, Clone)]
pub struct VideoAccessUnit {
    pub data: Bytes,
    pub timestamp_90khz: u64,
    pub is_keyframe: bool,
    pub codec: VideoCodec,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioCodec {
    Pcmu,
    Pcma,
    Aac,
    Opus,
    Other,
}

impl AudioCodec {
    pub fn from_encoding_name(name: &str) -> Self {
        let lower = name.trim().to_ascii_lowercase();
        if lower == "pcmu" || lower.contains("ulaw") {
            Self::Pcmu
        } else if lower == "pcma" || lower.contains("alaw") {
            Self::Pcma
        } else if lower.contains("mpeg4-generic") || lower.contains("mp4a") || lower.contains("aac") {
            Self::Aac
        } else if lower == "opus" {
            Self::Opus
        } else {
            Self::Other
        }
    }
}

#[derive(Debug, Clone)]
pub struct VideoStreamConfig {
    pub codec: VideoCodec,
    pub width: u32,
    pub height: u32,
    pub rfc6381_codec: String,
    pub avcc_extra_data: Bytes,
}

#[derive(Debug, Clone)]
pub struct AudioStreamConfig {
    pub codec: AudioCodec,
    pub sample_rate: u32,
    pub channels: u16,
    pub extra_data: Bytes,
    pub mp4_sample_entry: Option<Bytes>,
}

#[derive(Debug, Clone)]
pub struct AudioChunk {
    pub data: Bytes,
    pub timestamp: u64,
    pub sample_rate: u32,
    pub channels: u16,
    pub codec: AudioCodec,
    pub frame_length: u32,
}

#[derive(Debug, Clone)]
pub enum MediaFrame {
    Video(VideoAccessUnit),
    Audio(AudioChunk),
}

pub struct MediaBus {
    sender: broadcast::Sender<MediaFrame>,
    video_config: RwLock<Option<VideoStreamConfig>>,
    audio_config: RwLock<Option<AudioStreamConfig>>,
}

impl Default for MediaBus {
    fn default() -> Self {
        Self::new()
    }
}

impl MediaBus {
    pub fn new() -> Self {
        let (sender, _) = broadcast::channel(256);
        Self {
            sender,
            video_config: RwLock::new(None),
            audio_config: RwLock::new(None),
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<MediaFrame> {
        self.sender.subscribe()
    }

    pub fn publish(&self, frame: MediaFrame) {
        let _ = self.sender.send(frame);
    }

    pub async fn set_video_config(&self, cfg: Option<VideoStreamConfig>) {
        let mut guard = self.video_config.write().await;
        *guard = cfg;
    }

    pub async fn video_config(&self) -> Option<VideoStreamConfig> {
        self.video_config.read().await.clone()
    }

    pub async fn set_audio_config(&self, cfg: Option<AudioStreamConfig>) {
        let mut guard = self.audio_config.write().await;
        *guard = cfg;
    }

    pub async fn audio_config(&self) -> Option<AudioStreamConfig> {
        self.audio_config.read().await.clone()
    }
}

/// Parses an ISO 14496-15 `avcC` configuration record into Annex B `[00 00 00 01][SPS][00 00 00 01][PPS]...`.
pub fn extract_avcc_sps_pps(extra_data: &[u8]) -> Option<Bytes> {
    if extra_data.len() < 7 || extra_data[0] != 1 {
        return None;
    }

    let mut out = BytesMut::new();
    let num_sps = (extra_data[5] & 0x1f) as usize;
    let mut pos = 6usize;

    for _ in 0..num_sps {
        if pos + 2 > extra_data.len() {
            return None;
        }
        let len = u16::from_be_bytes([extra_data[pos], extra_data[pos + 1]]) as usize;
        pos += 2;
        if pos + len > extra_data.len() {
            return None;
        }
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(&extra_data[pos..pos + len]);
        pos += len;
    }

    if pos >= extra_data.len() {
        return if out.is_empty() {
            None
        } else {
            Some(out.freeze())
        };
    }

    let num_pps = extra_data[pos] as usize;
    pos += 1;
    for _ in 0..num_pps {
        if pos + 2 > extra_data.len() {
            return None;
        }
        let len = u16::from_be_bytes([extra_data[pos], extra_data[pos + 1]]) as usize;
        pos += 2;
        if pos + len > extra_data.len() {
            return None;
        }
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(&extra_data[pos..pos + len]);
        pos += len;
    }

    if out.is_empty() {
        None
    } else {
        Some(out.freeze())
    }
}

/// Converts 4-byte length-prefixed (AVCC) NAL units to Annex B start-code delimited NAL units.
/// If the buffer already begins with an Annex B start code (`00 00 00 01` or `00 00 01`), returns it as-is.
pub fn avcc_to_annex_b(data: &[u8]) -> Bytes {
    if data.starts_with(&[0, 0, 0, 1]) || data.starts_with(&[0, 0, 1]) {
        return Bytes::copy_from_slice(data);
    }

    let mut out = BytesMut::with_capacity(data.len() + 16);
    let mut pos = 0usize;
    while pos + 4 <= data.len() {
        let len = u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
        pos += 4;
        if len == 0 || pos + len > data.len() {
            return Bytes::copy_from_slice(data);
        }
        out.put_slice(&[0, 0, 0, 1]);
        out.put_slice(&data[pos..pos + len]);
        pos += len;
    }

    if pos == data.len() && !out.is_empty() {
        out.freeze()
    } else {
        Bytes::copy_from_slice(data)
    }
}

fn annex_b_contains_sps(data: &[u8]) -> bool {
    let mut i = 0usize;
    while i + 4 < data.len() {
        if data[i] == 0 && data[i + 1] == 0 {
            let nal_offset = if data[i + 2] == 1 {
                Some(i + 3)
            } else if i + 4 < data.len() && data[i + 2] == 0 && data[i + 3] == 1 {
                Some(i + 4)
            } else {
                None
            };
            if let Some(off) = nal_offset {
                if off < data.len() && (data[off] & 0x1f) == 7 {
                    return true;
                }
                i = off;
                continue;
            }
        }
        i += 1;
    }
    false
}

/// Ensures an Annex B keyframe starts with inline SPS/PPS so late-joining WebRTC peers can decode immediately.
pub fn prepare_keyframe_annex_b(frame_annex_b: Bytes, cached_sps_pps: Option<&[u8]>) -> Bytes {
    let Some(sps_pps) = cached_sps_pps else {
        return frame_annex_b;
    };
    if sps_pps.is_empty() || annex_b_contains_sps(&frame_annex_b) {
        return frame_annex_b;
    }
    let mut out = BytesMut::with_capacity(sps_pps.len() + frame_annex_b.len());
    out.put_slice(sps_pps);
    out.put_slice(&frame_annex_b);
    out.freeze()
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;

    use super::{
        avcc_to_annex_b, extract_avcc_sps_pps, prepare_keyframe_annex_b, AudioChunk, AudioCodec,
        MediaBus, MediaFrame, VideoAccessUnit, VideoCodec,
    };

    #[test]
    fn extracts_sps_and_pps_from_avcc_extra_data() {
        // avcC version 1, profile 0x4d, compat 0x00, level 0x28, lengthSizeMinusOne 0xff
        // 1 SPS: [0x67, 0x4d, 0x00, 0x28], 1 PPS: [0x68, 0xee, 0x3c]
        let avcc = [
            0x01, 0x4d, 0x00, 0x28, 0xff, 0xe1, 0x00, 0x04, 0x67, 0x4d, 0x00, 0x28, 0x01, 0x00,
            0x03, 0x68, 0xee, 0x3c,
        ];
        let annex_b = extract_avcc_sps_pps(&avcc).unwrap();
        assert_eq!(
            annex_b.as_ref(),
            &[
                0, 0, 0, 1, 0x67, 0x4d, 0x00, 0x28, 0, 0, 0, 1, 0x68, 0xee, 0x3c
            ]
        );
    }

    #[test]
    fn converts_avcc_nalus_to_annex_b_and_preserves_existing_annex_b() {
        let avcc = [0, 0, 0, 3, 0x65, 0x88, 0x84, 0, 0, 0, 2, 0x06, 0x05];
        let converted = avcc_to_annex_b(&avcc);
        assert_eq!(
            converted.as_ref(),
            &[0, 0, 0, 1, 0x65, 0x88, 0x84, 0, 0, 0, 1, 0x06, 0x05]
        );

        let already = Bytes::from_static(&[0, 0, 0, 1, 0x41, 0x9a]);
        assert_eq!(avcc_to_annex_b(&already), already);
    }

    #[test]
    fn prepends_cached_sps_pps_when_keyframe_lacks_inline_sps() {
        let sps_pps = [0, 0, 0, 1, 0x67, 0x42, 0, 0, 0, 1, 0x68, 0xce];
        let idr = Bytes::from_static(&[0, 0, 0, 1, 0x65, 0x88]);
        let prepared = prepare_keyframe_annex_b(idr, Some(&sps_pps));
        assert_eq!(
            prepared.as_ref(),
            &[0, 0, 0, 1, 0x67, 0x42, 0, 0, 0, 1, 0x68, 0xce, 0, 0, 0, 1, 0x65, 0x88]
        );

        let idr_with_sps = Bytes::from_static(&[0, 0, 0, 1, 0x67, 0x42, 0, 0, 0, 1, 0x65, 0x88]);
        assert_eq!(
            prepare_keyframe_annex_b(idr_with_sps.clone(), Some(&sps_pps)),
            idr_with_sps
        );
    }

    #[tokio::test]
    async fn bus_fans_out_to_multiple_subscribers() {
        let bus = MediaBus::new();
        let mut rx1 = bus.subscribe();
        let mut rx2 = bus.subscribe();

        bus.publish(MediaFrame::Video(VideoAccessUnit {
            data: Bytes::from_static(&[0, 0, 0, 1, 0x65]),
            timestamp_90khz: 90000,
            is_keyframe: true,
            codec: VideoCodec::H264,
            width: 1920,
            height: 1080,
        }));
        bus.publish(MediaFrame::Audio(AudioChunk {
            data: Bytes::from_static(&[0xaa]),
            timestamp: 48000,
            sample_rate: 8000,
            channels: 1,
            codec: AudioCodec::Pcmu,
            frame_length: 160,
        }));

        assert!(matches!(rx1.recv().await.unwrap(), MediaFrame::Video(_)));
        assert!(matches!(rx2.recv().await.unwrap(), MediaFrame::Video(_)));
        assert!(matches!(rx1.recv().await.unwrap(), MediaFrame::Audio(_)));
        assert!(matches!(rx2.recv().await.unwrap(), MediaFrame::Audio(_)));
    }

    #[test]
    fn detects_video_codec_from_rfc6381_and_rtsp_auth_errors() {
        use super::is_rtsp_auth_error;

        assert_eq!(VideoCodec::from_rfc6381("hvc1.1.6.L93.90"), VideoCodec::H265);
        assert_eq!(VideoCodec::from_rfc6381("hev1.1.6.L93.90"), VideoCodec::H265);
        assert_eq!(VideoCodec::from_rfc6381("avc1.4d401f"), VideoCodec::H264);
        assert_eq!(VideoCodec::from_rfc6381("mp4v.20.9"), VideoCodec::Other);

        assert!(is_rtsp_auth_error("401 Unauthorized"));
        assert!(is_rtsp_auth_error("authentication failed"));
        assert!(!is_rtsp_auth_error("connection reset by peer"));
    }
}
