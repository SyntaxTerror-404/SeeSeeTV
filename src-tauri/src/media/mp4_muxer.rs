use std::io::{Seek, SeekFrom, Write};

use crate::error::AppError;

fn write_box<F>(out: &mut Vec<u8>, fourcc: [u8; 4], fill: F)
where
    F: FnOnce(&mut Vec<u8>),
{
    let start = out.len();
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(&fourcc);
    fill(out);
    let size = u32::try_from(out.len() - start).expect("MP4 box exceeds 4 GiB");
    out[start..start + 4].copy_from_slice(&size.to_be_bytes());
}

fn write_full_box<F>(out: &mut Vec<u8>, fourcc: [u8; 4], version: u8, flags: u32, fill: F)
where
    F: FnOnce(&mut Vec<u8>),
{
    write_box(out, fourcc, |buf| {
        let vf = (u32::from(version) << 24) | (flags & 0x00FF_FFFF);
        buf.extend_from_slice(&vf.to_be_bytes());
        fill(buf);
    });
}

fn split_annex_b_nalus(data: &[u8]) -> Vec<&[u8]> {
    let mut nalus = Vec::new();
    let mut i = 0usize;
    let mut current_start: Option<usize> = None;

    while i < data.len() {
        let start_code_len = if i + 3 < data.len()
            && data[i] == 0
            && data[i + 1] == 0
            && data[i + 2] == 0
            && data[i + 3] == 1
        {
            Some(4)
        } else if i + 2 < data.len() && data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 {
            Some(3)
        } else {
            None
        };

        if let Some(sc_len) = start_code_len {
            if let Some(s) = current_start {
                if s < i {
                    nalus.push(&data[s..i]);
                }
            }
            i += sc_len;
            current_start = Some(i);
        } else {
            i += 1;
        }
    }

    if let Some(s) = current_start {
        if s < data.len() {
            nalus.push(&data[s..]);
        }
    }

    if nalus.is_empty() && !data.is_empty() {
        // Fallback: check if already 4-byte length-prefixed AVCC
        let mut pos = 0usize;
        let mut avcc = Vec::new();
        while pos + 4 <= data.len() {
            let len =
                u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]])
                    as usize;
            pos += 4;
            if len == 0 || pos + len > data.len() {
                avcc.clear();
                break;
            }
            avcc.push(&data[pos..pos + len]);
            pos += len;
        }
        if pos == data.len() && !avcc.is_empty() {
            return avcc;
        }
    }

    nalus
}

pub fn extract_sps_pps_nalus(annex_b: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let mut sps: Option<Vec<u8>> = None;
    let mut pps: Option<Vec<u8>> = None;
    for nal in split_annex_b_nalus(annex_b) {
        if nal.is_empty() {
            continue;
        }
        match nal[0] & 0x1F {
            7 if sps.is_none() => sps = Some(nal.to_vec()),
            8 if pps.is_none() => pps = Some(nal.to_vec()),
            _ => {}
        }
    }
    match (sps, pps) {
        (Some(s), Some(p)) => Some((s, p)),
        _ => None,
    }
}

pub fn build_avcc_record(sps: &[u8], pps: &[u8]) -> Vec<u8> {
    let profile = *sps.get(1).unwrap_or(&0x42);
    let compat = *sps.get(2).unwrap_or(&0x00);
    let level = *sps.get(3).unwrap_or(&0x1F);

    let mut avcc = Vec::with_capacity(11 + sps.len() + pps.len());
    avcc.push(1); // configurationVersion
    avcc.push(profile);
    avcc.push(compat);
    avcc.push(level);
    avcc.push(0xFF); // 4-byte NALU lengthSizeMinusOne = 3
    avcc.push(0xE1); // 1 SPS
    avcc.extend_from_slice(&(sps.len() as u16).to_be_bytes());
    avcc.extend_from_slice(sps);
    avcc.push(1); // 1 PPS
    avcc.extend_from_slice(&(pps.len() as u16).to_be_bytes());
    avcc.extend_from_slice(pps);
    avcc
}

pub fn rfc6381_avc_codec(sps: &[u8]) -> String {
    let profile = *sps.get(1).unwrap_or(&0x42);
    let compat = *sps.get(2).unwrap_or(&0x00);
    let level = *sps.get(3).unwrap_or(&0x1F);
    format!("avc1.{profile:02X}{compat:02X}{level:02X}")
}

/// Converts Annex B H.264 access unit into 4-byte length-prefixed AVCC sample bytes,
/// stripping out-of-band SPS/PPS/AUD NAL units for clean ISO BMFF playback.
pub fn annex_b_to_avcc_video_sample(annex_b: &[u8]) -> Vec<u8> {
    let nalus = split_annex_b_nalus(annex_b);
    let mut out = Vec::with_capacity(annex_b.len() + 8);
    for nal in nalus {
        if nal.is_empty() {
            continue;
        }
        let nal_type = nal[0] & 0x1F;
        if matches!(nal_type, 7..=9) {
            continue;
        }
        out.extend_from_slice(&(nal.len() as u32).to_be_bytes());
        out.extend_from_slice(nal);
    }
    out
}

#[derive(Debug, Clone)]
struct SampleMeta {
    offset: u64,
    size: u32,
    dts: u64,
    is_keyframe: bool,
}

#[derive(Debug, Clone)]
pub struct Mp4VideoTrackConfig {
    pub width: u32,
    pub height: u32,
    pub avcc_extra_data: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct Mp4AudioTrackConfig {
    pub sample_rate: u32,
    pub mp4_sample_entry: Vec<u8>,
}

pub struct Mp4ClipWriter<W: Write + Seek> {
    writer: W,
    mdat_header_pos: u64,
    bytes_written: u64,
    video_cfg: Mp4VideoTrackConfig,
    audio_cfg: Option<Mp4AudioTrackConfig>,
    video_samples: Vec<SampleMeta>,
    audio_samples: Vec<SampleMeta>,
    last_video_raw_ts: Option<u64>,
    accum_video_dts: u64,
    last_audio_raw_ts: Option<u64>,
    accum_audio_dts: u64,
    finalized: bool,
}

impl<W: Write + Seek> Mp4ClipWriter<W> {
    pub fn create(
        mut writer: W,
        video_cfg: Mp4VideoTrackConfig,
        audio_cfg: Option<Mp4AudioTrackConfig>,
    ) -> Result<Self, AppError> {
        let mut ftyp = Vec::with_capacity(32);
        write_box(&mut ftyp, *b"ftyp", |b| {
            b.extend_from_slice(b"isom");
            b.extend_from_slice(&0x0000_0200u32.to_be_bytes());
            b.extend_from_slice(b"isom");
            b.extend_from_slice(b"iso2");
            b.extend_from_slice(b"avc1");
            b.extend_from_slice(b"mp41");
        });
        writer
            .write_all(&ftyp)
            .map_err(|e| AppError::Storage(format!("Failed writing MP4 ftyp: {e}")))?;

        let mdat_header_pos = ftyp.len() as u64;
        // Extended 64-bit size mdat box header (16 bytes)
        let mut mdat_hdr = [0u8; 16];
        mdat_hdr[0..4].copy_from_slice(&1u32.to_be_bytes());
        mdat_hdr[4..8].copy_from_slice(b"mdat");
        writer
            .write_all(&mdat_hdr)
            .map_err(|e| AppError::Storage(format!("Failed writing MP4 mdat header: {e}")))?;

        Ok(Self {
            writer,
            mdat_header_pos,
            bytes_written: mdat_header_pos + 16,
            video_cfg,
            audio_cfg,
            video_samples: Vec::with_capacity(256),
            audio_samples: Vec::with_capacity(256),
            last_video_raw_ts: None,
            accum_video_dts: 0,
            last_audio_raw_ts: None,
            accum_audio_dts: 0,
            finalized: false,
        })
    }

    pub fn bytes_written(&self) -> u64 {
        self.bytes_written
    }

    #[cfg(test)]
    pub fn video_sample_count(&self) -> usize {
        self.video_samples.len()
    }

    pub fn write_video_sample(
        &mut self,
        annex_b: &[u8],
        timestamp_90khz: u64,
        is_keyframe: bool,
    ) -> Result<(), AppError> {
        let avcc_bytes = annex_b_to_avcc_video_sample(annex_b);
        if avcc_bytes.is_empty() {
            return Ok(());
        }

        let dts = match self.last_video_raw_ts {
            None => 0,
            Some(prev) => {
                let delta = timestamp_90khz.wrapping_sub(prev) & 0xFFFF_FFFF;
                let step = if delta > 0 && delta <= 90_000 * 10 {
                    delta
                } else {
                    3_000
                };
                self.accum_video_dts.saturating_add(step)
            }
        };
        self.last_video_raw_ts = Some(timestamp_90khz);
        self.accum_video_dts = dts;

        let offset = self.bytes_written;
        self.writer
            .write_all(&avcc_bytes)
            .map_err(|e| AppError::Storage(format!("Failed writing MP4 video sample: {e}")))?;
        let size = u32::try_from(avcc_bytes.len())
            .map_err(|_| AppError::Storage("Video sample exceeded 4 GiB".into()))?;
        self.bytes_written = self.bytes_written.saturating_add(u64::from(size));
        self.video_samples.push(SampleMeta {
            offset,
            size,
            dts,
            is_keyframe,
        });
        Ok(())
    }

    pub fn write_audio_sample(
        &mut self,
        raw_aac: &[u8],
        timestamp: u64,
        frame_length: u32,
    ) -> Result<(), AppError> {
        if self.audio_cfg.is_none() || raw_aac.is_empty() {
            return Ok(());
        }

        let dts = match self.last_audio_raw_ts {
            None => 0,
            Some(prev) => {
                let delta = timestamp.wrapping_sub(prev) & 0xFFFF_FFFF;
                let step = if delta > 0 && delta <= 48_000 * 10 {
                    delta
                } else {
                    u64::from(frame_length.max(1024))
                };
                self.accum_audio_dts.saturating_add(step)
            }
        };
        self.last_audio_raw_ts = Some(timestamp);
        self.accum_audio_dts = dts;

        let offset = self.bytes_written;
        self.writer
            .write_all(raw_aac)
            .map_err(|e| AppError::Storage(format!("Failed writing MP4 audio sample: {e}")))?;
        let size = u32::try_from(raw_aac.len())
            .map_err(|_| AppError::Storage("Audio sample exceeded 4 GiB".into()))?;
        self.bytes_written = self.bytes_written.saturating_add(u64::from(size));
        self.audio_samples.push(SampleMeta {
            offset,
            size,
            dts,
            is_keyframe: true,
        });
        Ok(())
    }

    pub fn finalize(mut self) -> Result<(u64, W), AppError> {
        if self.finalized {
            return Ok((self.bytes_written, self.writer));
        }
        self.finalized = true;

        let mdat_end = self.bytes_written;
        let mdat_size = mdat_end - self.mdat_header_pos;

        // Patch 64-bit extended size in mdat header
        self.writer
            .seek(SeekFrom::Start(self.mdat_header_pos + 8))
            .map_err(|e| AppError::Storage(format!("Failed seeking MP4 mdat header: {e}")))?;
        self.writer
            .write_all(&mdat_size.to_be_bytes())
            .map_err(|e| AppError::Storage(format!("Failed patching MP4 mdat size: {e}")))?;
        self.writer
            .seek(SeekFrom::Start(mdat_end))
            .map_err(|e| AppError::Storage(format!("Failed seeking MP4 end: {e}")))?;

        let moov = self.build_moov();
        self.writer
            .write_all(&moov)
            .map_err(|e| AppError::Storage(format!("Failed writing MP4 moov: {e}")))?;
        self.writer
            .flush()
            .map_err(|e| AppError::Storage(format!("Failed flushing MP4 file: {e}")))?;

        Ok((mdat_end + moov.len() as u64, self.writer))
    }

    fn build_moov(&self) -> Vec<u8> {
        let movie_timescale: u32 = 90_000;
        let video_duration = compute_track_duration(&self.video_samples, 3_000);
        let audio_duration_movie = if let Some(ref a_cfg) = self.audio_cfg {
            if self.audio_samples.is_empty() {
                0
            } else {
                let a_dur = compute_track_duration(&self.audio_samples, 1_024);
                (a_dur.saturating_mul(u64::from(movie_timescale)))
                    / u64::from(a_cfg.sample_rate.max(8_000))
            }
        } else {
            0
        };
        let movie_duration = video_duration.max(audio_duration_movie).max(1);
        let next_track_id = if self.audio_cfg.is_some() && !self.audio_samples.is_empty() {
            3u32
        } else {
            2u32
        };

        let mut moov = Vec::new();
        write_box(&mut moov, *b"moov", |b| {
            write_mvhd(b, movie_timescale, movie_duration, next_track_id);
            write_video_trak(
                b,
                1,
                movie_timescale,
                video_duration,
                &self.video_cfg,
                &self.video_samples,
            );
            if let Some(ref a_cfg) = self.audio_cfg {
                if !self.audio_samples.is_empty() {
                    write_audio_trak(
                        b,
                        2,
                        movie_timescale,
                        a_cfg,
                        &self.audio_samples,
                    );
                }
            }
        });
        moov
    }
}

fn compute_track_duration(samples: &[SampleMeta], default_step: u64) -> u64 {
    if samples.is_empty() {
        return 0;
    }
    if samples.len() == 1 {
        return default_step;
    }
    let last_dts = samples.last().map(|s| s.dts).unwrap_or(0);
    let prev_dts = samples[samples.len() - 2].dts;
    let last_dur = last_dts.saturating_sub(prev_dts).max(1);
    last_dts.saturating_add(last_dur)
}

fn compute_sample_deltas(samples: &[SampleMeta], default_step: u32) -> Vec<(u32, u32)> {
    if samples.is_empty() {
        return Vec::new();
    }
    let mut deltas: Vec<u32> = Vec::with_capacity(samples.len());
    for i in 0..samples.len() {
        let delta = if i + 1 < samples.len() {
            samples[i + 1].dts.saturating_sub(samples[i].dts).max(1) as u32
        } else if let Some(&prev) = deltas.last() {
            prev
        } else {
            default_step
        };
        deltas.push(delta);
    }

    // Run-length encode stts entries
    let mut rle: Vec<(u32, u32)> = Vec::new();
    for d in deltas {
        if let Some(last) = rle.last_mut() {
            if last.1 == d {
                last.0 += 1;
                continue;
            }
        }
        rle.push((1, d));
    }
    rle
}

fn write_mvhd(out: &mut Vec<u8>, timescale: u32, duration: u64, next_track_id: u32) {
    write_full_box(out, *b"mvhd", 1, 0, |b| {
        b.extend_from_slice(&0u64.to_be_bytes()); // creation_time
        b.extend_from_slice(&0u64.to_be_bytes()); // modification_time
        b.extend_from_slice(&timescale.to_be_bytes());
        b.extend_from_slice(&duration.to_be_bytes());
        b.extend_from_slice(&0x0001_0000u32.to_be_bytes()); // rate 1.0
        b.extend_from_slice(&0x0100u16.to_be_bytes()); // volume 1.0
        b.extend_from_slice(&[0u8; 10]); // reserved
        write_identity_matrix(b);
        b.extend_from_slice(&[0u8; 24]); // pre_defined
        b.extend_from_slice(&next_track_id.to_be_bytes());
    });
}

fn write_identity_matrix(out: &mut Vec<u8>) {
    let matrix: [u32; 9] = [0x0001_0000, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000];
    for val in matrix {
        out.extend_from_slice(&val.to_be_bytes());
    }
}

fn write_tkhd(
    out: &mut Vec<u8>,
    track_id: u32,
    duration: u64,
    width: u32,
    height: u32,
    volume: u16,
) {
    // flags = 0x000007 (track enabled | in_movie | in_preview)
    write_full_box(out, *b"tkhd", 1, 0x0000_0007, |b| {
        b.extend_from_slice(&0u64.to_be_bytes()); // creation_time
        b.extend_from_slice(&0u64.to_be_bytes()); // modification_time
        b.extend_from_slice(&track_id.to_be_bytes());
        b.extend_from_slice(&0u32.to_be_bytes()); // reserved
        b.extend_from_slice(&duration.to_be_bytes());
        b.extend_from_slice(&[0u8; 8]); // reserved
        b.extend_from_slice(&0i16.to_be_bytes()); // layer
        b.extend_from_slice(&0i16.to_be_bytes()); // alternate_group
        b.extend_from_slice(&volume.to_be_bytes());
        b.extend_from_slice(&0u16.to_be_bytes()); // reserved
        write_identity_matrix(b);
        b.extend_from_slice(&(width << 16).to_be_bytes());
        b.extend_from_slice(&(height << 16).to_be_bytes());
    });
}

fn write_mdhd(out: &mut Vec<u8>, timescale: u32, duration: u64) {
    write_full_box(out, *b"mdhd", 1, 0, |b| {
        b.extend_from_slice(&0u64.to_be_bytes());
        b.extend_from_slice(&0u64.to_be_bytes());
        b.extend_from_slice(&timescale.to_be_bytes());
        b.extend_from_slice(&duration.to_be_bytes());
        b.extend_from_slice(&0x55C4u16.to_be_bytes()); // "und"
        b.extend_from_slice(&0u16.to_be_bytes());
    });
}

fn write_hdlr(out: &mut Vec<u8>, handler_type: [u8; 4], name: &[u8]) {
    write_full_box(out, *b"hdlr", 0, 0, |b| {
        b.extend_from_slice(&0u32.to_be_bytes());
        b.extend_from_slice(&handler_type);
        b.extend_from_slice(&[0u8; 12]);
        b.extend_from_slice(name);
        b.push(0);
    });
}

fn write_dinf(out: &mut Vec<u8>) {
    write_box(out, *b"dinf", |b| {
        write_full_box(b, *b"dref", 0, 0, |dref| {
            dref.extend_from_slice(&1u32.to_be_bytes());
            write_full_box(dref, *b"url ", 0, 1, |_| {});
        });
    });
}

fn write_avc1_sample_entry(out: &mut Vec<u8>, width: u32, height: u32, avcc: &[u8]) {
    write_box(out, *b"avc1", |b| {
        b.extend_from_slice(&[0u8; 6]); // reserved
        b.extend_from_slice(&1u16.to_be_bytes()); // data_reference_index
        b.extend_from_slice(&[0u8; 16]); // pre_defined + reserved
        b.extend_from_slice(&(width as u16).to_be_bytes());
        b.extend_from_slice(&(height as u16).to_be_bytes());
        b.extend_from_slice(&0x0048_0000u32.to_be_bytes()); // horiz 72 dpi
        b.extend_from_slice(&0x0048_0000u32.to_be_bytes()); // vert 72 dpi
        b.extend_from_slice(&0u32.to_be_bytes()); // reserved
        b.extend_from_slice(&1u16.to_be_bytes()); // frame_count
        b.extend_from_slice(&[0u8; 32]); // compressorname
        b.extend_from_slice(&0x0018u16.to_be_bytes()); // depth 24
        b.extend_from_slice(&(-1i16).to_be_bytes()); // pre_defined
        write_box(b, *b"avcC", |avc| {
            avc.extend_from_slice(avcc);
        });
    });
}

fn write_sample_tables(out: &mut Vec<u8>, samples: &[SampleMeta], default_step: u32, is_video: bool) {
    // stts
    let stts_entries = compute_sample_deltas(samples, default_step);
    write_full_box(out, *b"stts", 0, 0, |b| {
        b.extend_from_slice(&(stts_entries.len() as u32).to_be_bytes());
        for (count, delta) in stts_entries {
            b.extend_from_slice(&count.to_be_bytes());
            b.extend_from_slice(&delta.to_be_bytes());
        }
    });

    // stss (sync samples for video)
    if is_video {
        let sync_indices: Vec<u32> = samples
            .iter()
            .enumerate()
            .filter_map(|(idx, s)| if s.is_keyframe { Some((idx + 1) as u32) } else { None })
            .collect();
        write_full_box(out, *b"stss", 0, 0, |b| {
            b.extend_from_slice(&(sync_indices.len() as u32).to_be_bytes());
            for idx in sync_indices {
                b.extend_from_slice(&idx.to_be_bytes());
            }
        });
    }

    // stsc: 1 sample per chunk for straightforward offset table
    write_full_box(out, *b"stsc", 0, 0, |b| {
        if samples.is_empty() {
            b.extend_from_slice(&0u32.to_be_bytes());
        } else {
            b.extend_from_slice(&1u32.to_be_bytes());
            b.extend_from_slice(&1u32.to_be_bytes()); // first_chunk
            b.extend_from_slice(&1u32.to_be_bytes()); // samples_per_chunk
            b.extend_from_slice(&1u32.to_be_bytes()); // sample_description_index
        }
    });

    // stsz
    write_full_box(out, *b"stsz", 0, 0, |b| {
        b.extend_from_slice(&0u32.to_be_bytes()); // sample_size = 0 (variable)
        b.extend_from_slice(&(samples.len() as u32).to_be_bytes());
        for s in samples {
            b.extend_from_slice(&s.size.to_be_bytes());
        }
    });

    // co64
    write_full_box(out, *b"co64", 0, 0, |b| {
        b.extend_from_slice(&(samples.len() as u32).to_be_bytes());
        for s in samples {
            b.extend_from_slice(&s.offset.to_be_bytes());
        }
    });
}

fn write_video_trak(
    out: &mut Vec<u8>,
    track_id: u32,
    movie_timescale: u32,
    duration_90khz: u64,
    cfg: &Mp4VideoTrackConfig,
    samples: &[SampleMeta],
) {
    let w = cfg.width.max(16);
    let h = cfg.height.max(16);
    write_box(out, *b"trak", |b| {
        write_tkhd(b, track_id, duration_90khz, w, h, 0);
        write_box(b, *b"mdia", |mdia| {
            write_mdhd(mdia, movie_timescale, duration_90khz);
            write_hdlr(mdia, *b"vide", b"VideoHandler");
            write_box(mdia, *b"minf", |minf| {
                write_full_box(minf, *b"vmhd", 0, 1, |vmhd| {
                    vmhd.extend_from_slice(&[0u8; 8]);
                });
                write_dinf(minf);
                write_box(minf, *b"stbl", |stbl| {
                    write_full_box(stbl, *b"stsd", 0, 0, |stsd| {
                        stsd.extend_from_slice(&1u32.to_be_bytes());
                        write_avc1_sample_entry(stsd, w, h, &cfg.avcc_extra_data);
                    });
                    write_sample_tables(stbl, samples, 3_000, true);
                });
            });
        });
    });
}

fn write_audio_trak(
    out: &mut Vec<u8>,
    track_id: u32,
    movie_timescale: u32,
    cfg: &Mp4AudioTrackConfig,
    samples: &[SampleMeta],
) {
    let sample_rate = cfg.sample_rate.max(8_000);
    let track_duration = compute_track_duration(samples, 1_024);
    let movie_duration =
        (track_duration.saturating_mul(u64::from(movie_timescale))) / u64::from(sample_rate);

    write_box(out, *b"trak", |b| {
        write_tkhd(b, track_id, movie_duration.max(1), 0, 0, 0x0100);
        write_box(b, *b"mdia", |mdia| {
            write_mdhd(mdia, sample_rate, track_duration);
            write_hdlr(mdia, *b"soun", b"SoundHandler");
            write_box(mdia, *b"minf", |minf| {
                write_full_box(minf, *b"smhd", 0, 0, |smhd| {
                    smhd.extend_from_slice(&[0u8; 4]);
                });
                write_dinf(minf);
                write_box(minf, *b"stbl", |stbl| {
                    write_full_box(stbl, *b"stsd", 0, 0, |stsd| {
                        stsd.extend_from_slice(&1u32.to_be_bytes());
                        stsd.extend_from_slice(&cfg.mp4_sample_entry);
                    });
                    write_sample_tables(stbl, samples, 1_024, false);
                });
            });
        });
    });
}

#[derive(Debug, Clone)]
pub struct Fmp4Sample {
    pub avcc_data: Vec<u8>,
    pub duration_90khz: u32,
    pub is_keyframe: bool,
}

pub struct Fmp4Segmenter;

impl Fmp4Segmenter {
    pub fn build_init_segment(
        sps: &[u8],
        pps: &[u8],
        width: u32,
        height: u32,
    ) -> (String, Vec<u8>) {
        let avcc = build_avcc_record(sps, pps);
        let codec_str = rfc6381_avc_codec(sps);
        let mime_codec = format!(r#"video/mp4; codecs="{codec_str}""#);
        let w = width.max(16);
        let h = height.max(16);

        let mut out = Vec::with_capacity(512);
        write_box(&mut out, *b"ftyp", |b| {
            b.extend_from_slice(b"isom");
            b.extend_from_slice(&0x0000_0200u32.to_be_bytes());
            b.extend_from_slice(b"isom");
            b.extend_from_slice(b"iso6");
            b.extend_from_slice(b"mp41");
        });

        write_box(&mut out, *b"moov", |moov| {
            write_mvhd(moov, 90_000, 0, 2);
            write_box(moov, *b"trak", |trak| {
                write_tkhd(trak, 1, 0, w, h, 0);
                write_box(trak, *b"mdia", |mdia| {
                    write_mdhd(mdia, 90_000, 0);
                    write_hdlr(mdia, *b"vide", b"VideoHandler");
                    write_box(mdia, *b"minf", |minf| {
                        write_full_box(minf, *b"vmhd", 0, 1, |vmhd| {
                            vmhd.extend_from_slice(&[0u8; 8]);
                        });
                        write_dinf(minf);
                        write_box(minf, *b"stbl", |stbl| {
                            write_full_box(stbl, *b"stsd", 0, 0, |stsd| {
                                stsd.extend_from_slice(&1u32.to_be_bytes());
                                write_avc1_sample_entry(stsd, w, h, &avcc);
                            });
                            write_full_box(stbl, *b"stts", 0, 0, |b| b.extend_from_slice(&0u32.to_be_bytes()));
                            write_full_box(stbl, *b"stsc", 0, 0, |b| b.extend_from_slice(&0u32.to_be_bytes()));
                            write_full_box(stbl, *b"stsz", 0, 0, |b| {
                                b.extend_from_slice(&0u32.to_be_bytes());
                                b.extend_from_slice(&0u32.to_be_bytes());
                            });
                            write_full_box(stbl, *b"stco", 0, 0, |b| b.extend_from_slice(&0u32.to_be_bytes()));
                        });
                    });
                });
            });
            write_box(moov, *b"mvex", |mvex| {
                write_full_box(mvex, *b"trex", 0, 0, |trex| {
                    trex.extend_from_slice(&1u32.to_be_bytes()); // track_ID
                    trex.extend_from_slice(&1u32.to_be_bytes()); // default_sample_description_index
                    trex.extend_from_slice(&3_000u32.to_be_bytes()); // default_sample_duration
                    trex.extend_from_slice(&0u32.to_be_bytes()); // default_sample_size
                    trex.extend_from_slice(&0x0001_0000u32.to_be_bytes()); // default_sample_flags (non-sync)
                });
            });
        });

        (mime_codec, out)
    }

    pub fn build_media_segment(
        sequence_number: u32,
        base_decode_time_90khz: u64,
        samples: &[Fmp4Sample],
    ) -> Vec<u8> {
        let mut out = Vec::new();
        let mut data_offset_pos = 0usize;

        write_box(&mut out, *b"moof", |moof| {
            write_full_box(moof, *b"mfhd", 0, 0, |mfhd| {
                mfhd.extend_from_slice(&sequence_number.to_be_bytes());
            });
            write_box(moof, *b"traf", |traf| {
                // tfhd: flags 0x020000 = default-base-is-moof
                write_full_box(traf, *b"tfhd", 0, 0x020000, |tfhd| {
                    tfhd.extend_from_slice(&1u32.to_be_bytes());
                });
                // tfdt v1 (64-bit baseMediaDecodeTime)
                write_full_box(traf, *b"tfdt", 1, 0, |tfdt| {
                    tfdt.extend_from_slice(&base_decode_time_90khz.to_be_bytes());
                });
                // trun: data-offset (0x0001) | duration (0x0100) | size (0x0200) | flags (0x0400)
                write_full_box(traf, *b"trun", 0, 0x000701, |trun| {
                    trun.extend_from_slice(&(samples.len() as u32).to_be_bytes());
                    data_offset_pos = trun.len();
                    trun.extend_from_slice(&0i32.to_be_bytes()); // patched below
                    for s in samples {
                        trun.extend_from_slice(&s.duration_90khz.to_be_bytes());
                        trun.extend_from_slice(&(s.avcc_data.len() as u32).to_be_bytes());
                        // ISO BMFF sample flags: keyframe = 0x02000000, non-keyframe = 0x01010000
                        let flags: u32 = if s.is_keyframe { 0x0200_0000 } else { 0x0101_0000 };
                        trun.extend_from_slice(&flags.to_be_bytes());
                    }
                });
            });
        });

        let moof_len = out.len();
        let data_offset = i32::try_from(moof_len + 8).expect("moof exceeds i32");
        out[data_offset_pos..data_offset_pos + 4].copy_from_slice(&data_offset.to_be_bytes());

        write_box(&mut out, *b"mdat", |mdat| {
            for s in samples {
                mdat.extend_from_slice(&s.avcc_data);
            }
        });

        out
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::{
        annex_b_to_avcc_video_sample, build_avcc_record, extract_sps_pps_nalus, rfc6381_avc_codec,
        Fmp4Sample, Fmp4Segmenter, Mp4AudioTrackConfig, Mp4ClipWriter, Mp4VideoTrackConfig,
    };

    const SAMPLE_SPS: &[u8] = &[0x67, 0x4D, 0x40, 0x1F, 0x9A, 0x64];
    const SAMPLE_PPS: &[u8] = &[0x68, 0xEE, 0x3C, 0x80];
    const SAMPLE_IDR: &[u8] = &[0x65, 0x88, 0x84, 0x21, 0xA0];
    const SAMPLE_PFRAME: &[u8] = &[0x41, 0x9A, 0x22, 0x10];

    fn make_annex_b(nalus: &[&[u8]]) -> Vec<u8> {
        let mut out = Vec::new();
        for nal in nalus {
            out.extend_from_slice(&[0, 0, 0, 1]);
            out.extend_from_slice(nal);
        }
        out
    }

    fn walk_boxes(buf: &[u8]) -> Vec<(String, usize, usize)> {
        let mut pos = 0usize;
        let mut boxes = Vec::new();
        while pos + 8 <= buf.len() {
            let size32 = u32::from_be_bytes(buf[pos..pos + 4].try_into().unwrap()) as usize;
            let fourcc = String::from_utf8_lossy(&buf[pos + 4..pos + 8]).into_owned();
            let size = if size32 == 1 {
                assert!(pos + 16 <= buf.len());
                u64::from_be_bytes(buf[pos + 8..pos + 16].try_into().unwrap()) as usize
            } else {
                size32
            };
            assert!(size >= 8 && pos + size <= buf.len(), "bad box {fourcc} size {size}");
            boxes.push((fourcc, pos, size));
            pos += size;
        }
        assert_eq!(pos, buf.len(), "trailing unparsed bytes");
        boxes
    }

    #[test]
    fn extracts_sps_pps_and_strips_parameter_nalus_from_sample() {
        let keyframe = make_annex_b(&[SAMPLE_SPS, SAMPLE_PPS, SAMPLE_IDR]);
        let (sps, pps) = extract_sps_pps_nalus(&keyframe).unwrap();
        assert_eq!(sps, SAMPLE_SPS);
        assert_eq!(pps, SAMPLE_PPS);
        assert_eq!(rfc6381_avc_codec(&sps), "avc1.4D401F");

        let avcc_sample = annex_b_to_avcc_video_sample(&keyframe);
        assert_eq!(avcc_sample.len(), 4 + SAMPLE_IDR.len());
        assert_eq!(&avcc_sample[4..], SAMPLE_IDR);
    }

    #[test]
    fn standard_mp4_finalizes_mdat_and_moov_on_early_stop() {
        let mut backing = Vec::<u8>::new();
        {
            let cursor = Cursor::new(&mut backing);
            let avcc = build_avcc_record(SAMPLE_SPS, SAMPLE_PPS);
            let mut writer = Mp4ClipWriter::create(
                cursor,
                Mp4VideoTrackConfig {
                    width: 1920,
                    height: 1080,
                    avcc_extra_data: avcc,
                },
                None,
            )
            .unwrap();

            let idr = make_annex_b(&[SAMPLE_SPS, SAMPLE_PPS, SAMPLE_IDR]);
            writer.write_video_sample(&idr, 90_000, true).unwrap();
            assert_eq!(writer.video_sample_count(), 1);

            // Simulate early stop (e.g. ExitRequested mid-recording after 1 IDR)
            let (final_len, _) = writer.finalize().unwrap();
            assert_eq!(final_len as usize, backing.len());
        }

        let top = walk_boxes(&backing);
        let names: Vec<&str> = top.iter().map(|b| b.0.as_str()).collect();
        assert_eq!(names, vec!["ftyp", "mdat", "moov"]);
    }

    #[test]
    fn finalized_mp4_has_valid_top_level_boxes_and_moov_atoms() {
        let mut backing = Vec::new();
        {
            let cursor = Cursor::new(&mut backing);
            let avcc = build_avcc_record(SAMPLE_SPS, SAMPLE_PPS);
            let mut writer = Mp4ClipWriter::create(
                cursor,
                Mp4VideoTrackConfig {
                    width: 1280,
                    height: 720,
                    avcc_extra_data: avcc,
                },
                Some(Mp4AudioTrackConfig {
                    sample_rate: 48_000,
                    mp4_sample_entry: vec![0, 0, 0, 12, b'm', b'p', b'4', b'a', 0, 0, 0, 0],
                }),
            )
            .unwrap();

            let idr = make_annex_b(&[SAMPLE_SPS, SAMPLE_PPS, SAMPLE_IDR]);
            writer.write_video_sample(&idr, 10_000, true).unwrap();
            writer
                .write_audio_sample(&[0xDE, 0xAD, 0xBE, 0xEF], 1_000, 1024)
                .unwrap();
            let p1 = make_annex_b(&[SAMPLE_PFRAME]);
            writer.write_video_sample(&p1, 13_000, false).unwrap();

            let (final_bytes, _) = writer.finalize().unwrap();
            assert_eq!(final_bytes as usize, backing.len());
        }

        let top = walk_boxes(&backing);
        let names: Vec<&str> = top.iter().map(|b| b.0.as_str()).collect();
        assert_eq!(names, vec!["ftyp", "mdat", "moov"]);

        let (_, moov_off, moov_sz) = top[2];
        let moov_children = walk_boxes(&backing[moov_off + 8..moov_off + moov_sz]);
        let moov_names: Vec<&str> = moov_children.iter().map(|b| b.0.as_str()).collect();
        assert_eq!(moov_names, vec!["mvhd", "trak", "trak"]);

        // Ensure avcC, stss, co64 appear in serialized moov
        let moov_slice = &backing[moov_off..moov_off + moov_sz];
        assert!(moov_slice.windows(4).any(|w| w == b"avc1"));
        assert!(moov_slice.windows(4).any(|w| w == b"avcC"));
        assert!(moov_slice.windows(4).any(|w| w == b"stss"));
        assert!(moov_slice.windows(4).any(|w| w == b"co64"));
        assert!(moov_slice.windows(4).any(|w| w == b"mp4a"));
    }

    #[test]
    fn fmp4_init_and_media_segments_have_exact_trun_data_offset() {
        let (mime, init) = Fmp4Segmenter::build_init_segment(SAMPLE_SPS, SAMPLE_PPS, 1920, 1080);
        assert_eq!(mime, r#"video/mp4; codecs="avc1.4D401F""#);
        let init_boxes = walk_boxes(&init);
        assert_eq!(init_boxes[0].0, "ftyp");
        assert_eq!(init_boxes[1].0, "moov");
        assert!(init.windows(4).any(|w| w == b"mvex"));
        assert!(init.windows(4).any(|w| w == b"trex"));

        let seg = Fmp4Segmenter::build_media_segment(
            1,
            0,
            &[
                Fmp4Sample {
                    avcc_data: vec![0, 0, 0, 5, 0x65, 1, 2, 3, 4],
                    duration_90khz: 3000,
                    is_keyframe: true,
                },
                Fmp4Sample {
                    avcc_data: vec![0, 0, 0, 3, 0x41, 5, 6],
                    duration_90khz: 3000,
                    is_keyframe: false,
                },
            ],
        );
        let seg_boxes = walk_boxes(&seg);
        assert_eq!(seg_boxes[0].0, "moof");
        assert_eq!(seg_boxes[1].0, "mdat");

        let moof_len = seg_boxes[0].2;
        let trun_pos = seg[..moof_len]
            .windows(4)
            .position(|w| w == b"trun")
            .unwrap();
        // trun full box: 4 size + 4 'trun' + 4 ver/flags + 4 sample_count + 4 data_offset
        let data_offset =
            i32::from_be_bytes(seg[trun_pos + 12..trun_pos + 16].try_into().unwrap()) as usize;
        assert_eq!(data_offset, moof_len + 8);
        assert_eq!(&seg[data_offset..data_offset + 9], &[0, 0, 0, 5, 0x65, 1, 2, 3, 4]);
    }
}
