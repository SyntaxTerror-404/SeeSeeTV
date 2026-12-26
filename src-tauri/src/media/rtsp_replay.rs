use std::collections::HashMap;
use std::time::Duration;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use bytes::{Buf, BytesMut};
use chrono::{DateTime, Utc};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use url::Url;

use crate::error::AppError;
use crate::media::http_digest::{
    build_digest_auth_header, parse_www_authenticate_digest, DigestChallenge,
};

const MAX_RTSP_BUF_BYTES: usize = 2 * 1024 * 1024;

pub fn clamp_replay_speed(speed: f32) -> f32 {
    if (speed - 0.5).abs() < 0.1 {
        0.5
    } else if (speed - 2.0).abs() < 0.1 {
        2.0
    } else if (speed - 4.0).abs() < 0.1 {
        4.0
    } else {
        1.0
    }
}

pub fn format_rtsp_clock_range(dt: DateTime<Utc>) -> String {
    format!("clock={}-", dt.format("%Y%m%dT%H%M%SZ"))
}

pub fn format_rtsp_scale(speed: f32) -> String {
    let s = clamp_replay_speed(speed);
    if (s - 0.5).abs() < 0.01 {
        "0.5".into()
    } else if (s - 2.0).abs() < 0.01 {
        "2.0".into()
    } else if (s - 4.0).abs() < 0.01 {
        "4.0".into()
    } else {
        "1.0".into()
    }
}

#[derive(Debug, Default)]
pub(crate) struct H264RtpDepacketizer {
    fu_buffer: Vec<u8>,
    fu_active: bool,
    current_au: Vec<u8>,
    current_ts: Option<u32>,
    current_is_keyframe: bool,
}

impl H264RtpDepacketizer {
    pub fn reset(&mut self) {
        self.fu_buffer.clear();
        self.fu_active = false;
        self.current_au.clear();
        self.current_ts = None;
        self.current_is_keyframe = false;
    }

    pub fn push_rtp_packet(
        &mut self,
        payload: &[u8],
        rtp_timestamp: u32,
        marker: bool,
    ) -> Vec<(Vec<u8>, u32, bool)> {
        let mut completed = Vec::new();
        if payload.is_empty() {
            return completed;
        }

        if let Some(prev_ts) = self.current_ts {
            if prev_ts != rtp_timestamp {
                self.fu_active = false;
                self.fu_buffer.clear();
                if !self.current_au.is_empty() {
                    completed.push((
                        std::mem::take(&mut self.current_au),
                        prev_ts,
                        self.current_is_keyframe,
                    ));
                    self.current_is_keyframe = false;
                }
            }
        }
        self.current_ts = Some(rtp_timestamp);

        let nal_hdr = payload[0];
        let nal_type = nal_hdr & 0x1F;

        match nal_type {
            1..=23 => {
                self.fu_active = false;
                self.fu_buffer.clear();
                if nal_type == 5 {
                    self.current_is_keyframe = true;
                }
                self.current_au.extend_from_slice(&[0, 0, 0, 1]);
                self.current_au.extend_from_slice(payload);
            }
            24 => {
                // STAP-A: [hdr][len_hi len_lo][nalu]...
                self.fu_active = false;
                self.fu_buffer.clear();
                let mut pos = 1usize;
                while pos + 2 <= payload.len() {
                    let sz = u16::from_be_bytes([payload[pos], payload[pos + 1]]) as usize;
                    pos += 2;
                    if sz == 0 || pos + sz > payload.len() {
                        break;
                    }
                    let nalu = &payload[pos..pos + sz];
                    if (nalu[0] & 0x1F) == 5 {
                        self.current_is_keyframe = true;
                    }
                    self.current_au.extend_from_slice(&[0, 0, 0, 1]);
                    self.current_au.extend_from_slice(nalu);
                    pos += sz;
                }
            }
            28 => {
                // FU-A: [fu_ind][fu_hdr][payload...]
                if payload.len() < 2 {
                    return completed;
                }
                let fu_ind = payload[0];
                let fu_hdr = payload[1];
                let start = (fu_hdr & 0x80) != 0;
                let end = (fu_hdr & 0x40) != 0;
                let orig_nal_type = fu_hdr & 0x1F;
                let reconstructed_hdr = (fu_ind & 0xE0) | orig_nal_type;

                if start {
                    self.fu_buffer.clear();
                    self.fu_buffer.push(reconstructed_hdr);
                    self.fu_buffer.extend_from_slice(&payload[2..]);
                    self.fu_active = true;
                } else if self.fu_active {
                    self.fu_buffer.extend_from_slice(&payload[2..]);
                }

                if end && self.fu_active {
                    if orig_nal_type == 5 {
                        self.current_is_keyframe = true;
                    }
                    self.current_au.extend_from_slice(&[0, 0, 0, 1]);
                    self.current_au.extend_from_slice(&self.fu_buffer);
                    self.fu_buffer.clear();
                    self.fu_active = false;
                }
            }
            _ => {}
        }

        if marker && !self.current_au.is_empty() {
            let ts = self.current_ts.unwrap_or(rtp_timestamp);
            completed.push((
                std::mem::take(&mut self.current_au),
                ts,
                self.current_is_keyframe,
            ));
            self.current_is_keyframe = false;
            self.current_ts = None;
        }

        completed
    }
}

pub(crate) fn extract_rtp_h264_payload(
    packet: &[u8],
    expected_pt: u8,
) -> Option<(u32, bool, &[u8])> {
    if packet.len() < 12 {
        return None;
    }
    let pt = packet[1] & 0x7F;
    if pt != expected_pt {
        return None;
    }
    let marker = (packet[1] & 0x80) != 0;
    let rtp_ts = u32::from_be_bytes([packet[4], packet[5], packet[6], packet[7]]);
    let csrc_count = (packet[0] & 0x0F) as usize;
    let mut hdr_len = 12 + csrc_count * 4;
    if (packet[0] & 0x10) != 0 {
        if packet.len() < hdr_len + 4 {
            return None;
        }
        let ext_words = u16::from_be_bytes([packet[hdr_len + 2], packet[hdr_len + 3]]) as usize;
        hdr_len = hdr_len.saturating_add(4 + ext_words * 4);
    }
    let mut end = packet.len();
    if (packet[0] & 0x20) != 0 {
        let pad_len = *packet.last()? as usize;
        if pad_len == 0 || hdr_len.saturating_add(pad_len) > end {
            return None;
        }
        end -= pad_len;
    }
    if hdr_len >= end {
        return None;
    }
    Some((rtp_ts, marker, &packet[hdr_len..end]))
}

pub(crate) struct RtspResponse {
    pub status: u16,
    pub headers: HashMap<String, String>,
    pub www_authenticate: Vec<String>,
    pub body: Vec<u8>,
}

enum RtspAuth {
    Basic(String),
    Digest(DigestChallenge),
}

pub(crate) enum RtspPacket {
    Interleaved { channel: u8, payload: Vec<u8> },
    Response(RtspResponse),
}

pub(crate) struct RtspTcpConn {
    read_half: tokio::net::tcp::OwnedReadHalf,
    read_buf: BytesMut,
    writer: tokio::net::tcp::OwnedWriteHalf,
    cseq: u32,
    session_id: Option<String>,
    auth: Option<RtspAuth>,
    username: String,
    password: String,
}

impl RtspTcpConn {
    pub async fn connect(url: &Url, username: String, password: String) -> Result<Self, AppError> {
        let host = url
            .host_str()
            .ok_or_else(|| AppError::Rtsp("Replay RTSP URL missing host".into()))?;
        let port = url.port().unwrap_or(554);
        let addr = format!("{host}:{port}");
        let stream = tokio::time::timeout(Duration::from_secs(6), TcpStream::connect(&addr))
            .await
            .map_err(|_| AppError::Rtsp("RTSP replay TCP connect timed out".into()))?
            .map_err(|e| AppError::Rtsp(format!("RTSP replay connect failed: {e}")))?;

        let (read_half, write_half) = stream.into_split();
        Ok(Self {
            read_half,
            read_buf: BytesMut::with_capacity(64 * 1024),
            writer: write_half,
            cseq: 1,
            session_id: None,
            auth: None,
            username,
            password,
        })
    }

    fn try_parse_packet(
        read_buf: &mut BytesMut,
        session_id: &mut Option<String>,
    ) -> Result<Option<RtspPacket>, AppError> {
        while !read_buf.is_empty() && matches!(read_buf[0], b'\r' | b'\n') {
            read_buf.advance(1);
        }
        if read_buf.is_empty() {
            return Ok(None);
        }

        if read_buf[0] == b'$' {
            if read_buf.len() < 4 {
                return Ok(None);
            }
            let channel = read_buf[1];
            let len = u16::from_be_bytes([read_buf[2], read_buf[3]]) as usize;
            if read_buf.len() < 4 + len {
                return Ok(None);
            }
            read_buf.advance(4);
            let payload = read_buf.split_to(len).to_vec();
            return Ok(Some(RtspPacket::Interleaved { channel, payload }));
        }

        let Some(hdr_end) = read_buf
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .map(|p| (p, 4usize))
            .or_else(|| {
                read_buf
                    .windows(2)
                    .position(|w| w == b"\n\n")
                    .map(|p| (p, 2usize))
            })
        else {
            if read_buf.len() > MAX_RTSP_BUF_BYTES {
                return Err(AppError::Rtsp("RTSP header exceeded 2 MB limit".into()));
            }
            return Ok(None);
        };

        let hdr_bytes = &read_buf[..hdr_end.0];
        let hdr_text = String::from_utf8_lossy(hdr_bytes);
        let mut lines = hdr_text.lines();
        let status_line = lines.next().unwrap_or_default();
        let status = status_line
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(500);

        let mut headers = HashMap::new();
        let mut www_authenticate = Vec::new();
        for line in lines {
            if let Some((k, v)) = line.split_once(':') {
                let key = k.trim().to_ascii_lowercase();
                let val = v.trim().to_string();
                if key == "www-authenticate" {
                    www_authenticate.push(val.clone());
                }
                headers.insert(key, val);
            }
        }

        let content_len = headers
            .get("content-length")
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(0)
            .min(MAX_RTSP_BUF_BYTES);

        let body_start = hdr_end.0 + hdr_end.1;
        if read_buf.len() < body_start + content_len {
            return Ok(None);
        }

        read_buf.advance(body_start);
        let body = read_buf.split_to(content_len).to_vec();

        if let Some(sess) = headers.get("session") {
            let sess_id = sess.split(';').next().unwrap_or(sess).trim().to_string();
            if !sess_id.is_empty() {
                *session_id = Some(sess_id);
            }
        }

        Ok(Some(RtspPacket::Response(RtspResponse {
            status,
            headers,
            www_authenticate,
            body,
        })))
    }

    pub async fn read_next_packet(&mut self) -> Result<RtspPacket, AppError> {
        loop {
            if let Some(pkt) = Self::try_parse_packet(&mut self.read_buf, &mut self.session_id)? {
                return Ok(pkt);
            }
            if self.read_buf.len() > MAX_RTSP_BUF_BYTES {
                return Err(AppError::Rtsp("RTSP buffer exceeded 2 MB limit".into()));
            }
            let n = self
                .read_half
                .read_buf(&mut self.read_buf)
                .await
                .map_err(|e| AppError::Rtsp(format!("RTSP read failed: {e}")))?;
            if n == 0 {
                return Err(AppError::Rtsp("RTSP replay connection closed".into()));
            }
        }
    }

    fn build_auth_header(&self, method: &str, uri: &str) -> Option<String> {
        match self.auth.as_ref()? {
            RtspAuth::Basic(h) => Some(h.clone()),
            RtspAuth::Digest(ch) => Some(build_digest_auth_header(
                ch,
                method,
                uri,
                &self.username,
                &self.password,
            )),
        }
    }

    pub async fn send_request(
        &mut self,
        method: &str,
        uri: &str,
        extra_headers: &[(&str, &str)],
    ) -> Result<RtspResponse, AppError> {
        for attempt in 0..2 {
            let cseq = self.cseq;
            self.cseq += 1;

            let mut req = format!("{method} {uri} RTSP/1.0\r\nCSeq: {cseq}\r\nUser-Agent: SeeSeeTV/0.1\r\n");
            if let Some(ref sid) = self.session_id {
                req.push_str(&format!("Session: {sid}\r\n"));
            }
            if let Some(auth_hdr) = self.build_auth_header(method, uri) {
                req.push_str(&format!("Authorization: {auth_hdr}\r\n"));
            }
            for (k, v) in extra_headers {
                req.push_str(&format!("{k}: {v}\r\n"));
            }
            req.push_str("\r\n");

            self.writer
                .write_all(req.as_bytes())
                .await
                .map_err(|e| AppError::Rtsp(format!("RTSP write failed: {e}")))?;
            self.writer
                .flush()
                .await
                .map_err(|e| AppError::Rtsp(format!("RTSP flush failed: {e}")))?;

            let resp = tokio::time::timeout(Duration::from_secs(10), async {
                loop {
                    match self.read_next_packet().await? {
                        RtspPacket::Interleaved { .. } => continue,
                        RtspPacket::Response(r) => return Ok(r),
                    }
                }
            })
            .await
            .map_err(|_| AppError::Rtsp(format!("RTSP {method} timed out")))??;

            if resp.status == 401
                && attempt == 0
                && (!self.username.is_empty() || !self.password.is_empty())
                && !resp.www_authenticate.is_empty()
            {
                if let Some(ch) = resp
                    .www_authenticate
                    .iter()
                    .find_map(|hdr| parse_www_authenticate_digest(hdr))
                {
                    self.auth = Some(RtspAuth::Digest(ch));
                    continue;
                }
                let basic = BASE64.encode(format!("{}:{}", self.username, self.password));
                self.auth = Some(RtspAuth::Basic(format!("Basic {basic}")));
                continue;
            }

            return Ok(resp);
        }

        Err(AppError::Auth("Camera rejected RTSP replay credentials".into()))
    }
}

pub(crate) struct ParsedSdpVideo {
    pub control_uri: String,
    pub payload_type: u8,
    pub sps_pps: Option<(Vec<u8>, Vec<u8>)>,
}

fn ensure_trailing_slash(url: &Url) -> Url {
    let mut out = url.clone();
    if !out.path().ends_with('/') {
        let next_path = format!("{}/", out.path());
        out.set_path(&next_path);
    }
    out
}

pub(crate) fn parse_replay_sdp(sdp: &str, base_url: &Url) -> ParsedSdpVideo {
    let mut in_video = false;
    let mut video_pt: u8 = 96;
    let mut control_attr: Option<String> = None;
    let mut sps_pps: Option<(Vec<u8>, Vec<u8>)> = None;

    for raw_line in sdp.lines() {
        let line = raw_line.trim();
        if let Some(m) = line.strip_prefix("m=") {
            in_video = m.starts_with("video ");
            if in_video {
                if let Some(pt_str) = m.split_whitespace().nth(3) {
                    if let Ok(pt) = pt_str.parse::<u8>() {
                        video_pt = pt;
                    }
                }
            }
            continue;
        }
        if !in_video {
            continue;
        }
        if let Some(rtpmap) = line.strip_prefix("a=rtpmap:") {
            if let Some((pt_part, rest)) = rtpmap.split_once(' ') {
                if rest.to_ascii_uppercase().contains("H264") {
                    if let Ok(pt) = pt_part.trim().parse::<u8>() {
                        video_pt = pt;
                    }
                }
            }
        } else if let Some(ctrl) = line.strip_prefix("a=control:") {
            control_attr = Some(ctrl.trim().to_string());
        } else if let Some(fmtp) = line.strip_prefix("a=fmtp:") {
            if let Some(sprop_idx) = fmtp.find("sprop-parameter-sets=") {
                let rest = &fmtp[sprop_idx + "sprop-parameter-sets=".len()..];
                let val = rest.split(';').next().unwrap_or("").trim();
                let mut parts = val.split(',');
                if let (Some(sps_b64), Some(pps_b64)) = (parts.next(), parts.next()) {
                    if let (Ok(sps), Ok(pps)) = (
                        BASE64.decode(sps_b64.trim()),
                        BASE64.decode(pps_b64.trim()),
                    ) {
                        if !sps.is_empty() && !pps.is_empty() {
                            sps_pps = Some((sps, pps));
                        }
                    }
                }
            }
        }
    }

    let control_base = ensure_trailing_slash(base_url);
    let control_uri = match control_attr {
        Some(c) if c.starts_with("rtsp://") || c.starts_with("rtsps://") => c,
        Some(c) if c == "*" => base_url.to_string(),
        Some(c) => control_base
            .join(c.trim_start_matches('/'))
            .map(|u| u.to_string())
            .unwrap_or_else(|_| base_url.to_string()),
        None => base_url.to_string(),
    };

    ParsedSdpVideo {
        control_uri,
        payload_type: video_pt,
        sps_pps,
    }
}

pub(crate) async fn send_replay_play(
    conn: &mut RtspTcpConn,
    base_uri: &str,
    start_dt: DateTime<Utc>,
    speed: f32,
) -> Result<RtspResponse, AppError> {
    let range = format_rtsp_clock_range(start_dt);
    let scale = format_rtsp_scale(speed);
    let mut resp = conn
        .send_request(
            "PLAY",
            base_uri,
            &[
                ("Range", &range),
                ("Scale", &scale),
                ("Rate-Control", "yes"),
                ("Require", "onvif-replay"),
            ],
        )
        .await?;
    if resp.status == 551 {
        resp = conn
            .send_request("PLAY", base_uri, &[("Range", &range), ("Scale", &scale)])
            .await?;
    }
    if resp.status != 200 {
        return Err(AppError::Rtsp(format!(
            "RTSP replay PLAY returned {}",
            resp.status
        )));
    }
    Ok(resp)
}

#[cfg(test)]
mod tests {
    use bytes::BytesMut;
    use chrono::{TimeZone, Utc};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use url::Url;

    use super::{
        extract_rtp_h264_payload, format_rtsp_clock_range, format_rtsp_scale, parse_replay_sdp,
        H264RtpDepacketizer, RtspPacket, RtspTcpConn, MAX_RTSP_BUF_BYTES,
    };

    #[test]
    fn formats_rtsp_replay_range_clock_and_scale_headers() {
        let dt = Utc.with_ymd_and_hms(2026, 12, 14, 10, 15, 30).unwrap();
        assert_eq!(format_rtsp_clock_range(dt), "clock=20261214T101530Z-");
        assert_eq!(format_rtsp_scale(0.5), "0.5");
        assert_eq!(format_rtsp_scale(1.0), "1.0");
        assert_eq!(format_rtsp_scale(2.0), "2.0");
        assert_eq!(format_rtsp_scale(4.0), "4.0");
        assert_eq!(format_rtsp_scale(99.0), "1.0");
    }

    #[test]
    fn h264_rtp_depacketizer_handles_single_nal_stap_a_and_fua() {
        let mut dep = H264RtpDepacketizer::default();

        // STAP-A containing SPS (0x67, 0x42) and PPS (0x68, 0xce)
        let stap_a = [24u8, 0, 2, 0x67, 0x42, 0, 2, 0x68, 0xce];
        assert!(dep.push_rtp_packet(&stap_a, 90_000, false).is_empty());

        // FU-A IDR start (fu_ind=0x7c, fu_hdr=0x85 -> start + nal type 5 -> reconstructed 0x65)
        let fua_start = [0x7Cu8, 0x85, 0x88, 0x84];
        assert!(dep.push_rtp_packet(&fua_start, 90_000, false).is_empty());

        // FU-A IDR end (fu_ind=0x7c, fu_hdr=0x45 -> end + nal type 5) with marker=true
        let fua_end = [0x7Cu8, 0x45, 0x21, 0xA0];
        let frames = dep.push_rtp_packet(&fua_end, 90_000, true);
        assert_eq!(frames.len(), 1);
        let (au, ts, key) = &frames[0];
        assert_eq!(*ts, 90_000);
        assert!(*key);
        assert_eq!(
            *au,
            vec![
                0, 0, 0, 1, 0x67, 0x42, 0, 0, 0, 1, 0x68, 0xce, 0, 0, 0, 1, 0x65, 0x88, 0x84, 0x21,
                0xA0
            ]
        );
    }

    #[test]
    fn h264_rtp_depacketizer_flushes_prev_and_single_marked_frame_on_ts_change_and_clears_fua() {
        let mut dep = H264RtpDepacketizer::default();

        // Incomplete FU-A + P-frame at ts=1000 (end packet dropped)
        assert!(dep.push_rtp_packet(&[0x41, 0x10], 1_000, false).is_empty());
        assert!(dep.push_rtp_packet(&[0x7C, 0x81, 0x99], 1_000, false).is_empty());

        // Next timestamp arrives as a single-packet marked frame -> emits both prev (ts=1000) and new (ts=4000)
        let out = dep.push_rtp_packet(&[0x41, 0x22], 4_000, true);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].1, 1_000);
        assert_eq!(out[0].0, vec![0, 0, 0, 1, 0x41, 0x10]);
        assert_eq!(out[1].1, 4_000);
        assert_eq!(out[1].0, vec![0, 0, 0, 1, 0x41, 0x22]);
    }

    #[test]
    fn parse_replay_sdp_resolves_relative_control_uri_under_base_path() {
        let base = Url::parse("rtsp://192.168.1.42:554/onvif/replay/rec_1").unwrap();
        let sdp = "m=video 0 RTP/AVP 96\r\na=rtpmap:96 H264/90000\r\na=control:trackID=1\r\n";
        let parsed = parse_replay_sdp(sdp, &base);
        assert_eq!(
            parsed.control_uri,
            "rtsp://192.168.1.42:554/onvif/replay/rec_1/trackID=1"
        );
    }

    #[test]
    fn rtsp_packet_parser_handles_interleaved_partial_and_oversized_headers() {
        let mut buf = BytesMut::from(&b"$"[..]);
        buf.extend_from_slice(&[0u8, 0, 3, 1, 2]);
        let mut sid = None;
        assert!(RtspTcpConn::try_parse_packet(&mut buf, &mut sid).unwrap().is_none());
        buf.extend_from_slice(&[3u8]);
        let pkt = RtspTcpConn::try_parse_packet(&mut buf, &mut sid).unwrap().unwrap();
        assert!(matches!(pkt, RtspPacket::Interleaved { channel: 0, payload } if payload == [1, 2, 3]));

        let mut resp_buf = BytesMut::from("RTSP/1.0 200 OK\r\nSession: abc123;timeout=60\r\nContent-Length: 2\r\n\r\nhi");
        let resp = RtspTcpConn::try_parse_packet(&mut resp_buf, &mut sid).unwrap().unwrap();
        assert!(matches!(resp, RtspPacket::Response(r) if r.status == 200 && r.body == b"hi"));
        assert_eq!(sid.as_deref(), Some("abc123"));

        let mut huge = BytesMut::from(vec![b'A'; MAX_RTSP_BUF_BYTES + 1].as_slice());
        assert!(RtspTcpConn::try_parse_packet(&mut huge, &mut sid).is_err());
    }

    #[test]
    fn extract_rtp_h264_payload_strips_padding_and_rejects_invalid_padding() {
        let mut pkt = vec![
            0xA0, 0xE0, 0x00, 0x01, 0x00, 0x01, 0x5F, 0x90, 0x00, 0x00, 0x00, 0x01, 0x65, 0x88,
            0x00, 0x00, 0x03,
        ];
        let (ts, marker, payload) = extract_rtp_h264_payload(&pkt, 96).unwrap();
        assert_eq!(ts, 90_000);
        assert!(marker);
        assert_eq!(payload, &[0x65, 0x88]);

        *pkt.last_mut().unwrap() = 0;
        assert!(extract_rtp_h264_payload(&pkt, 96).is_none());
        *pkt.last_mut().unwrap() = 99;
        assert!(extract_rtp_h264_payload(&pkt, 96).is_none());
    }

    #[tokio::test]
    async fn rtsp_conn_prefers_digest_over_basic_and_recomputes_digest_per_method() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 4096];

            let _ = sock.read(&mut buf).await.unwrap();
            sock.write_all(
                b"RTSP/1.0 401 Unauthorized\r\nCSeq: 1\r\nWWW-Authenticate: Digest realm=\"cam\", nonce=\"abc\"\r\nWWW-Authenticate: Basic realm=\"cam\"\r\n\r\n",
            )
            .await
            .unwrap();

            let n2 = sock.read(&mut buf).await.unwrap();
            let req2 = String::from_utf8_lossy(&buf[..n2]).into_owned();
            assert!(req2.contains("Authorization: Digest "));
            assert!(!req2.contains("Authorization: Basic "));
            let resp_desc = req2
                .split("response=\"")
                .nth(1)
                .and_then(|s| s.split('"').next())
                .unwrap()
                .to_string();
            sock.write_all(b"RTSP/1.0 200 OK\r\nCSeq: 2\r\n\r\n")
                .await
                .unwrap();

            let n3 = sock.read(&mut buf).await.unwrap();
            let req3 = String::from_utf8_lossy(&buf[..n3]).into_owned();
            assert!(req3.contains("Authorization: Digest "));
            let resp_setup = req3
                .split("response=\"")
                .nth(1)
                .and_then(|s| s.split('"').next())
                .unwrap()
                .to_string();
            assert_ne!(resp_desc, resp_setup);
            sock.write_all(b"RTSP/1.0 200 OK\r\nCSeq: 3\r\n\r\n")
                .await
                .unwrap();
        });

        let url = Url::parse(&format!("rtsp://{addr}/stream")).unwrap();
        let mut conn = RtspTcpConn::connect(&url, "admin".into(), "secret".into())
            .await
            .unwrap();
        let desc = conn.send_request("DESCRIBE", url.as_str(), &[]).await.unwrap();
        assert_eq!(desc.status, 200);
        let setup = conn
            .send_request("SETUP", &format!("{}/track1", url.as_str()), &[])
            .await
            .unwrap();
        assert_eq!(setup.status, 200);

        server.await.unwrap();
    }
}
