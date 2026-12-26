use bytes::Bytes;
use symphonia::core::audio::{AudioBufferRef, Layout, SampleBuffer, Signal, SignalSpec};
use symphonia::core::codecs::{CodecParameters, Decoder, DecoderOptions, CODEC_TYPE_AAC};
use symphonia::core::formats::Packet;

/// Converts a 16-bit linear PCM sample to ITU-T G.711 u-law.
#[inline]
pub fn pcm_i16_to_ulaw(sample: i16) -> u8 {
    const BIAS: i32 = 0x84;
    const CLIP: i32 = 32635;

    let mut pcm = i32::from(sample);
    let sign = if pcm < 0 {
        pcm = -pcm;
        0x80u8
    } else {
        0u8
    };
    if pcm > CLIP {
        pcm = CLIP;
    }
    pcm += BIAS;

    let mut exponent = 7u8;
    let mut exp_mask = 0x4000;
    while exponent > 0 && (pcm & exp_mask) == 0 {
        exponent -= 1;
        exp_mask >>= 1;
    }

    let mantissa = ((pcm >> (exponent + 3)) & 0x0f) as u8;
    !(sign | (exponent << 4) | mantissa)
}

/// Converts a ITU-T G.711 u-law byte back to a 16-bit linear PCM sample.
#[cfg(test)]
#[inline]
pub fn ulaw_to_pcm_i16(ulaw: u8) -> i16 {
    let val = !ulaw;
    let sign = val & 0x80;
    let exponent = ((val >> 4) & 0x07) as i32;
    let mantissa = (val & 0x0f) as i32;
    let sample = ((mantissa << 3) + 0x84) << exponent;
    let linear = sample - 0x84;
    if sign != 0 {
        -(linear as i16)
    } else {
        linear as i16
    }
}

/// Converts a 16-bit linear PCM sample to ITU-T G.711 A-law.
#[inline]
pub fn pcm_i16_to_alaw(sample: i16) -> u8 {
    const CLIP: i32 = 32635;
    let mut pcm = i32::from(sample);
    let sign = if pcm < 0 {
        pcm = -pcm - 1;
        0x00u8
    } else {
        0x80u8
    };
    if pcm > CLIP {
        pcm = CLIP;
    }

    let (exponent, mantissa) = if pcm >= 256 {
        let mut exp = 7u8;
        let mut mask = 0x4000;
        while exp > 1 && (pcm & mask) == 0 {
            exp -= 1;
            mask >>= 1;
        }
        let man = ((pcm >> (exp + 3)) & 0x0f) as u8;
        (exp, man)
    } else {
        (0u8, (pcm >> 4) as u8)
    };

    (sign | (exponent << 4) | mantissa) ^ 0x55
}

/// Resamples mono 16-bit PCM between arbitrary sample rates using linear interpolation.
pub fn resample_mono_i16(input: &[i16], from_rate: u32, to_rate: u32) -> Vec<i16> {
    if input.is_empty() || from_rate == 0 || to_rate == 0 {
        return Vec::new();
    }
    if from_rate == to_rate {
        return input.to_vec();
    }

    let out_len = ((input.len() as u64 * u64::from(to_rate)) / u64::from(from_rate)).max(1) as usize;
    let mut out = Vec::with_capacity(out_len);
    let step = from_rate as f64 / to_rate as f64;

    for i in 0..out_len {
        let pos = i as f64 * step;
        let idx0 = (pos.floor() as usize).min(input.len() - 1);
        let idx1 = (idx0 + 1).min(input.len() - 1);
        let frac = pos - idx0 as f64;
        let s0 = f64::from(input[idx0]);
        let s1 = f64::from(input[idx1]);
        let interp = (s0 + (s1 - s0) * frac).round().clamp(-32768.0, 32767.0);
        out.push(interp as i16);
    }
    out
}

/// Encodes little-endian mono `i16` PCM bytes into an RTP backchannel payload (`PCMU`, `PCMA`, or `L16`).
pub fn encode_pcm_i16_le_for_backchannel(
    pcm_le: &[u8],
    encoding_name: &str,
    in_rate: u32,
    target_rate: u32,
) -> Bytes {
    if pcm_le.len() < 2 {
        return Bytes::new();
    }
    let samples: Vec<i16> = pcm_le
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| i16::from_le_bytes(*c))
        .collect();
    let resampled = resample_mono_i16(&samples, in_rate, target_rate);
    let enc = encoding_name.trim().to_ascii_lowercase();

    match enc.as_str() {
        "pcma" | "g711a" => resampled.into_iter().map(pcm_i16_to_alaw).collect(),
        "l16" => {
            let mut out = Vec::with_capacity(resampled.len() * 2);
            for s in resampled {
                out.extend_from_slice(&s.to_be_bytes());
            }
            Bytes::from(out)
        }
        _ => resampled.into_iter().map(pcm_i16_to_ulaw).collect(),
    }
}

const PCMU_20MS_BYTES: usize = 160;

/// Continuously resamples mono PCM to `dst_rate` u-law, carrying fractional phase across frames.
fn resample_continuous_to_ulaw(
    mono: &[i16],
    src_rate: u32,
    dst_rate: u32,
    phase: &mut f64,
    out: &mut Vec<u8>,
) {
    if mono.is_empty() || src_rate == 0 || dst_rate == 0 {
        return;
    }
    let step = src_rate as f64 / dst_rate as f64;
    let len_f = mono.len() as f64;
    while *phase < len_f {
        let idx0 = (phase.floor() as usize).min(mono.len() - 1);
        let idx1 = (idx0 + 1).min(mono.len() - 1);
        let frac = *phase - idx0 as f64;
        let s0 = f64::from(mono[idx0]);
        let s1 = f64::from(mono[idx1]);
        let interp = (s0 + (s1 - s0) * frac).round().clamp(-32768.0, 32767.0) as i16;
        out.push(pcm_i16_to_ulaw(interp));
        *phase += step;
    }
    *phase -= len_f;
}

/// Pure-Rust AAC-LC -> 8 kHz G.711 u-law transcoder for WebRTC browser playback.
pub struct AacToPcmuTranscoder {
    decoder: Box<dyn Decoder>,
    sample_rate: u32,
    resample_phase: f64,
    sample_buf: Option<(usize, SignalSpec, SampleBuffer<i16>)>,
    mono_buf: Vec<i16>,
    pcmu_pending: Vec<u8>,
}

fn resolve_decoded_rate_and_channels(
    spec_rate: u32,
    spec_channels: usize,
    fallback_rate: u32,
) -> (u32, usize) {
    let rate = if spec_rate > 0 {
        spec_rate
    } else {
        fallback_rate
    };
    (rate, spec_channels.max(1))
}

impl AacToPcmuTranscoder {
    pub fn new(sample_rate: u32, channels: u16, extra_data: &[u8]) -> Result<Self, String> {
        let mut params = CodecParameters::new();
        params.for_codec(CODEC_TYPE_AAC);
        if sample_rate > 0 {
            params.with_sample_rate(sample_rate);
        }
        let layout = if channels <= 1 {
            Layout::Mono
        } else {
            Layout::Stereo
        };
        params.with_channels(layout.into_channels());
        if !extra_data.is_empty() {
            params.with_extra_data(extra_data.to_vec().into_boxed_slice());
        }

        let decoder = symphonia::default::get_codecs()
            .make(&params, &DecoderOptions::default())
            .map_err(|e| format!("Failed initializing AAC decoder: {e}"))?;

        Ok(Self {
            decoder,
            sample_rate: sample_rate.max(8_000),
            resample_phase: 0.0,
            sample_buf: None,
            mono_buf: Vec::with_capacity(2048),
            pcmu_pending: Vec::with_capacity(512),
        })
    }

    pub fn decode_to_pcmu_8khz(&mut self, raw_aac: &[u8]) -> Result<Vec<u8>, String> {
        if raw_aac.is_empty() {
            return Ok(Vec::new());
        }
        let packet = Packet::new_from_slice(0, 0, 0, raw_aac);
        let decoded = self
            .decoder
            .decode(&packet)
            .map_err(|e| format!("AAC decode error: {e}"))?;

        let spec = *decoded.spec();
        let (src_rate, ch_count) =
            resolve_decoded_rate_and_channels(spec.rate, spec.channels.count(), self.sample_rate);
        let frames = match &decoded {
            AudioBufferRef::F32(b) => b.frames(),
            AudioBufferRef::S16(b) => b.frames(),
            AudioBufferRef::S32(b) => b.frames(),
            AudioBufferRef::U8(b) => b.frames(),
            AudioBufferRef::U16(b) => b.frames(),
            AudioBufferRef::U24(b) => b.frames(),
            AudioBufferRef::U32(b) => b.frames(),
            AudioBufferRef::S8(b) => b.frames(),
            AudioBufferRef::S24(b) => b.frames(),
            AudioBufferRef::F64(b) => b.frames(),
        };
        if frames == 0 {
            return Ok(Vec::new());
        }

        let needs_alloc = !matches!(
            &self.sample_buf,
            Some((cap, prev_spec, _)) if *cap >= frames && *prev_spec == spec
        );
        if needs_alloc {
            self.sample_buf = Some((frames, spec, SampleBuffer::<i16>::new(frames as u64, spec)));
        }
        let (_, _, sample_buf) = self.sample_buf.as_mut().unwrap();
        sample_buf.copy_interleaved_ref(decoded);
        let interleaved = &sample_buf.samples()[..frames * ch_count];

        self.mono_buf.clear();
        for frame in interleaved.chunks(ch_count) {
            let sum: i32 = frame.iter().map(|&s| i32::from(s)).sum();
            self.mono_buf.push((sum / ch_count as i32) as i16);
        }

        resample_continuous_to_ulaw(
            &self.mono_buf,
            src_rate,
            8_000,
            &mut self.resample_phase,
            &mut self.pcmu_pending,
        );

        let emit_len = (self.pcmu_pending.len() / PCMU_20MS_BYTES) * PCMU_20MS_BYTES;
        if emit_len == 0 {
            return Ok(Vec::new());
        }
        Ok(self.pcmu_pending.drain(..emit_len).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        encode_pcm_i16_le_for_backchannel, pcm_i16_to_alaw, pcm_i16_to_ulaw, resample_mono_i16,
        ulaw_to_pcm_i16, AacToPcmuTranscoder,
    };

    #[test]
    fn ulaw_roundtrip_preserves_silence_and_sine_polarity() {
        let silence = ulaw_to_pcm_i16(pcm_i16_to_ulaw(0));
        assert!(silence.abs() <= 4, "silence decoded to {silence}");

        for &sample in &[-18_000i16, -4_096, -512, 512, 4_096, 18_000] {
            let decoded = ulaw_to_pcm_i16(pcm_i16_to_ulaw(sample));
            let err = (i32::from(decoded) - i32::from(sample)).abs();
            let tolerance = (i32::from(sample).abs() / 16).max(64);
            assert!(
                err <= tolerance,
                "sample {sample} round-tripped to {decoded} (err {err} > {tolerance})"
            );
        }
    }

    #[test]
    fn alaw_encodes_distinct_polarities() {
        let pos = pcm_i16_to_alaw(12_000);
        let neg = pcm_i16_to_alaw(-12_000);
        assert_ne!(pos & 0x80, neg & 0x80);
    }

    #[test]
    fn resamples_48khz_and_16khz_to_8khz_accurately() {
        let input_48k: Vec<i16> = (0..960).map(|i| ((i * 50) % 10_000) as i16).collect();
        let out_8k = resample_mono_i16(&input_48k, 48_000, 8_000);
        assert_eq!(out_8k.len(), 160);

        let input_16k: Vec<i16> = vec![1200; 320];
        let out_from_16k = resample_mono_i16(&input_16k, 16_000, 8_000);
        assert_eq!(out_from_16k.len(), 160);
        assert!(out_from_16k.iter().all(|&s| s == 1200));
    }

    #[test]
    fn backchannel_encoder_supports_pcmu_pcma_and_l16() {
        let mut pcm_le = Vec::new();
        for i in 0..320 {
            let s: i16 = if i % 2 == 0 { 2000 } else { -2000 };
            pcm_le.extend_from_slice(&s.to_le_bytes());
        }

        let pcmu = encode_pcm_i16_le_for_backchannel(&pcm_le, "PCMU", 16_000, 8_000);
        assert_eq!(pcmu.len(), 160);

        let pcma = encode_pcm_i16_le_for_backchannel(&pcm_le, "PCMA", 16_000, 8_000);
        assert_eq!(pcma.len(), 160);
        assert_ne!(pcmu.as_ref(), pcma.as_ref());

        let l16 = encode_pcm_i16_le_for_backchannel(&pcm_le, "L16", 16_000, 16_000);
        assert_eq!(l16.len(), 640);
        assert_eq!(&l16[0..2], &2000i16.to_be_bytes());
    }

    #[test]
    fn aac_transcoder_initializes_from_audio_specific_config() {
        // 48 kHz AAC-LC stereo AudioSpecificConfig: 0x11 0x90
        let tx = AacToPcmuTranscoder::new(48_000, 2, &[0x11, 0x90]);
        assert!(tx.is_ok(), "AAC transcoder init failed: {:?}", tx.err());
    }

    #[test]
    fn decoded_aac_spec_overrides_higher_sdp_rate_and_channels() {
        use super::resolve_decoded_rate_and_channels;

        // Even if SDP claimed 48kHz stereo, decoded 16kHz mono buffer uses actual spec
        assert_eq!(
            resolve_decoded_rate_and_channels(16_000, 1, 48_000),
            (16_000, 1)
        );
        // Zero rate falls back to configured rate, zero channels clamps to 1
        assert_eq!(resolve_decoded_rate_and_channels(0, 0, 16_000), (16_000, 1));
    }

    #[test]
    fn continuous_resampler_preserves_fractional_phase_without_drift() {
        use super::resample_continuous_to_ulaw;

        // 3 * 1024 = 3072 samples at 48 kHz -> exact 512 samples at 8 kHz (6:1)
        let frame_48k = vec![0i16; 1024];
        let mut phase = 0.0;
        let mut out = Vec::new();
        for _ in 0..3 {
            resample_continuous_to_ulaw(&frame_48k, 48_000, 8_000, &mut phase, &mut out);
        }
        assert_eq!(out.len(), 512);

        // 1000 * 1024 = 1,024,000 samples at 44.1 kHz -> ~185,759.6 samples at 8 kHz
        let frame_44k = vec![0i16; 1024];
        let mut phase_44k = 0.0;
        let mut out_44k = Vec::new();
        for _ in 0..1000 {
            resample_continuous_to_ulaw(&frame_44k, 44_100, 8_000, &mut phase_44k, &mut out_44k);
        }
        let expected = (1_024_000.0 * 8_000.0) / 44_100.0;
        assert!((out_44k.len() as f64 - expected).abs() <= 1.0);
    }
}
