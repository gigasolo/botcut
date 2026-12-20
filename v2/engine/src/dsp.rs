use crate::edl::Project;
use crate::media;
use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct AudioBuffer {
    pub sample_rate: u32,
    pub channels: u16,
    /// Interleaved 32-bit float samples in [-1.0, 1.0].
    pub samples: Vec<f32>,
}

impl AudioBuffer {
    pub fn frames(&self) -> usize {
        if self.channels == 0 {
            0
        } else {
            self.samples.len() / self.channels as usize
        }
    }

    #[allow(dead_code)]
    pub fn duration(&self) -> f64 {
        if self.sample_rate == 0 {
            0.0
        } else {
            self.frames() as f64 / self.sample_rate as f64
        }
    }

    pub fn to_mono(&self) -> Vec<f32> {
        let ch = self.channels.max(1) as usize;
        if ch == 1 {
            return self.samples.clone();
        }
        let n = self.frames();
        let inv = 1.0 / ch as f32;
        let mut mono = Vec::with_capacity(n);
        for f in 0..n {
            let mut acc = 0.0f32;
            let base = f * ch;
            for c in 0..ch {
                acc += self.samples[base + c];
            }
            mono.push(acc * inv);
        }
        mono
    }

    pub fn to_stereo(&self) -> Vec<f32> {
        let ch = self.channels.max(1) as usize;
        let n = self.frames();
        if ch == 2 {
            return self.samples.clone();
        }
        let mut out = Vec::with_capacity(n * 2);
        if ch == 1 {
            for &s in &self.samples {
                out.push(s);
                out.push(s);
            }
        } else {
            for f in 0..n {
                let base = f * ch;
                out.push(self.samples[base]);
                out.push(self.samples[base + 1]);
            }
        }
        out
    }
}

fn read_u16_le(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

fn read_u32_le(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

/// Read WAV (PCM16, PCM24, PCM32, IEEE Float32, or WAVE_FORMAT_EXTENSIBLE) into f32 AudioBuffer.
pub fn read_wav_f32(path: &Path) -> Result<AudioBuffer, String> {
    let data =
        fs::read(path).map_err(|e| format!("Failed to read WAV {}: {}", path.display(), e))?;
    if data.len() < 44 || &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return Err(format!("Invalid RIFF/WAVE header in {}", path.display()));
    }

    let mut pos = 12usize;
    let mut audio_format = 0u16;
    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits_per_sample = 0u16;
    let mut data_slice: Option<&[u8]> = None;

    while pos + 8 <= data.len() {
        let id = &data[pos..pos + 4];
        let size = read_u32_le(&data, pos + 4) as usize;
        let chunk_start = pos + 8;
        let chunk_end = (chunk_start + size).min(data.len());

        if id == b"fmt " && chunk_end - chunk_start >= 16 {
            audio_format = read_u16_le(&data, chunk_start);
            channels = read_u16_le(&data, chunk_start + 2);
            sample_rate = read_u32_le(&data, chunk_start + 4);
            bits_per_sample = read_u16_le(&data, chunk_start + 14);
            // WAVE_FORMAT_EXTENSIBLE (0xFFFE): read SubFormat first 2 bytes at offset +24
            if audio_format == 0xFFFE && chunk_end - chunk_start >= 26 {
                audio_format = read_u16_le(&data, chunk_start + 24);
            }
        } else if id == b"data" {
            data_slice = Some(&data[chunk_start..chunk_end]);
        }

        // RIFF chunks are word-aligned (padded to even byte boundary)
        let advance = size + (size & 1);
        pos = chunk_start.saturating_add(advance);
    }

    let raw = data_slice.ok_or_else(|| format!("Missing data chunk in {}", path.display()))?;
    if channels == 0 || sample_rate == 0 {
        return Err(format!("Missing fmt chunk in {}", path.display()));
    }

    let samples: Vec<f32> = match (audio_format, bits_per_sample) {
        (3, 32) => {
            let count = raw.len() / 4;
            let mut out = Vec::with_capacity(count);
            for chunk in raw.chunks_exact(4) {
                out.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
            }
            out
        }
        (1, 16) => {
            let count = raw.len() / 2;
            let mut out = Vec::with_capacity(count);
            for chunk in raw.chunks_exact(2) {
                let v = i16::from_le_bytes([chunk[0], chunk[1]]);
                out.push(v as f32 / 32768.0);
            }
            out
        }
        (1, 24) => {
            let count = raw.len() / 3;
            let mut out = Vec::with_capacity(count);
            for chunk in raw.chunks_exact(3) {
                let sign = if chunk[2] & 0x80 != 0 { 0xFF } else { 0x00 };
                let v = i32::from_le_bytes([chunk[0], chunk[1], chunk[2], sign]);
                out.push(v as f32 / 8_388_608.0);
            }
            out
        }
        (1, 32) => {
            let count = raw.len() / 4;
            let mut out = Vec::with_capacity(count);
            for chunk in raw.chunks_exact(4) {
                let v = i32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                out.push(v as f32 / 2_147_483_648.0);
            }
            out
        }
        _ => {
            return Err(format!(
                "Unsupported WAV format={} bits={} in {}",
                audio_format,
                bits_per_sample,
                path.display()
            ));
        }
    };

    Ok(AudioBuffer {
        sample_rate,
        channels,
        samples,
    })
}

/// Write IEEE Float32 WAV (format tag 3) preserving full unclipped headroom.
pub fn write_wav_f32(path: &Path, buf: &AudioBuffer) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create dir {}: {}", parent.display(), e))?;
        }
    }

    let channels = buf.channels.max(1);
    let bits_per_sample: u16 = 32;
    let block_align = channels * (bits_per_sample / 8);
    let byte_rate = buf.sample_rate * block_align as u32;
    let data_size = (buf.samples.len() * 4) as u32;
    let riff_size = 36u32.saturating_add(data_size);

    let mut out = Vec::with_capacity(44 + buf.samples.len() * 4);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");

    // fmt chunk (16 bytes, format tag 3 = IEEE float)
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&3u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&buf.sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());

    // data chunk
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_size.to_le_bytes());
    for &s in &buf.samples {
        let v = if s.is_finite() { s } else { 0.0 };
        out.extend_from_slice(&v.to_le_bytes());
    }

    fs::write(path, out).map_err(|e| format!("Failed to write WAV {}: {}", path.display(), e))
}

/// Compute normalized peak waveform envelope for the UI Magnetic Filmstrip.
pub fn waveform_peaks(buf: &AudioBuffer, buckets: usize) -> Vec<f64> {
    if buckets == 0 || buf.samples.is_empty() {
        return vec![0.0; buckets];
    }
    let ch = buf.channels.max(1) as usize;
    let frames = buf.frames();
    let mut peaks = vec![0.0f32; buckets];
    let mut global_max = 0.0f32;

    for b in 0..buckets {
        let f0 = (b * frames) / buckets;
        let f1 = (((b + 1) * frames) / buckets).max(f0 + 1).min(frames);
        let mut p = 0.0f32;
        for f in f0..f1 {
            let base = f * ch;
            for c in 0..ch {
                let a = buf.samples[base + c].abs();
                if a > p {
                    p = a;
                }
            }
        }
        peaks[b] = p;
        if p > global_max {
            global_max = p;
        }
    }

    let norm = if global_max > 1e-6 { global_max } else { 1.0 };
    peaks
        .into_iter()
        .map(|p| (((p / norm) as f64).clamp(0.0, 1.0) * 1000.0).round() / 1000.0)
        .collect()
}

pub fn rms_to_db(rms: f64) -> f64 {
    if rms <= 1e-9 {
        -90.0
    } else {
        (20.0 * rms.log10()).max(-90.0)
    }
}

#[derive(Debug, Clone)]
pub struct SpeechAnalysis {
    pub speech: Vec<(f64, f64)>,
    pub silences: Vec<(f64, f64)>,
    pub median_rms_db: f64,
}

/// Adaptive RMS dB + breath-bridging VAD.
/// Merges short <0.25s inhales and returns speech intervals, silence intervals, and median speech RMS dB.
pub fn detect_speech_segments(buf: &AudioBuffer) -> SpeechAnalysis {
    let mono = buf.to_mono();
    let sr = buf.sample_rate.max(1) as f64;
    let dur = mono.len() as f64 / sr;
    let frame_len = ((sr * 0.020) as usize).max(1); // 20ms frames
    let num_frames = mono.len() / frame_len;
    if num_frames == 0 {
        return SpeechAnalysis {
            speech: vec![],
            silences: if dur > 0.0 { vec![(0.0, dur)] } else { vec![] },
            median_rms_db: -60.0,
        };
    }

    let mut frame_db = Vec::with_capacity(num_frames);
    for i in 0..num_frames {
        let slice = &mono[i * frame_len..(i + 1) * frame_len];
        let mut sum_sq = 0.0f64;
        for &s in slice {
            let v = s as f64;
            sum_sq += v * v;
        }
        let rms = (sum_sq / slice.len() as f64).sqrt();
        frame_db.push(rms_to_db(rms));
    }

    let mut sorted = frame_db.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let noise_floor = sorted[(sorted.len() * 15) / 100];
    let speech_level = sorted[(sorted.len() * 85) / 100];

    let threshold = (noise_floor + 10.0)
        .max(speech_level - 18.0)
        .clamp(-48.0, -18.0);

    // Raw speech runs
    let frame_sec = frame_len as f64 / sr;
    let mut raw: Vec<(f64, f64)> = Vec::new();
    let mut in_speech = false;
    let mut seg_start = 0.0;
    let mut active_dbs = Vec::new();

    for (i, &db) in frame_db.iter().enumerate() {
        let t = i as f64 * frame_sec;
        if db >= threshold {
            active_dbs.push(db);
            if !in_speech {
                in_speech = true;
                seg_start = t;
            }
        } else if in_speech {
            in_speech = false;
            raw.push((seg_start, t));
        }
    }
    if in_speech {
        raw.push((seg_start, dur));
    }

    // Breath-bridging: merge gaps < 0.25s
    let mut bridged: Vec<(f64, f64)> = Vec::new();
    for (s, e) in raw {
        if let Some(last) = bridged.last_mut() {
            if s - last.1 < 0.25 {
                last.1 = e;
                continue;
            }
        }
        bridged.push((s, e));
    }

    // Drop tiny transient clicks < 0.12s
    let speech: Vec<(f64, f64)> = bridged.into_iter().filter(|(s, e)| e - s >= 0.12).collect();

    // Silences are complement intervals
    let mut silences = Vec::new();
    let mut cursor = 0.0;
    for &(s, e) in &speech {
        if s > cursor + 0.05 {
            silences.push((cursor, s));
        }
        cursor = e;
    }
    if dur > cursor + 0.05 {
        silences.push((cursor, dur));
    }

    let median_rms_db = if active_dbs.is_empty() {
        sorted[sorted.len() / 2]
    } else {
        active_dbs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        active_dbs[active_dbs.len() / 2]
    };

    SpeechAnalysis {
        speech,
        silences,
        median_rms_db,
    }
}

/// Extract the cleanest ambient room-tone bed (stereo f32) of length `target_secs` (e.g. 2.0s)
/// from detected silences, with graceful fallback if no long silence exists.
pub fn sample_room_tone(buf: &AudioBuffer, silences: &[(f64, f64)], target_secs: f64) -> Vec<f32> {
    let sr = buf.sample_rate.max(1) as usize;
    let target_frames = ((target_secs * sr as f64).round() as usize).max(sr / 4);
    let stereo = buf.to_stereo();
    let total_frames = stereo.len() / 2;

    if total_frames == 0 {
        return vec![0.0; target_frames * 2];
    }

    // Score candidate silence spans (trim 50ms from edges to avoid speech tails)
    let mut best_span: Option<(usize, usize, f64)> = None;
    for &(s, e) in silences {
        let trim = 0.05f64.min((e - s) * 0.2);
        let f0 = (((s + trim) * sr as f64) as usize).min(total_frames);
        let f1 = (((e - trim) * sr as f64) as usize).min(total_frames);
        if f1 <= f0 + sr / 8 {
            continue;
        }
        let mut sum_sq = 0.0f64;
        for f in f0..f1 {
            let l = stereo[f * 2] as f64;
            let r = stereo[f * 2 + 1] as f64;
            sum_sq += 0.5 * (l * l + r * r);
        }
        let rms = (sum_sq / (f1 - f0) as f64).sqrt();
        // Prefer quiet, non-dead-zero ambient floor and longer spans
        let score = if rms < 1e-6 {
            10.0
        } else {
            rms - ((f1 - f0) as f64 / sr as f64).min(2.0) * 1e-4
        };
        if best_span.map(|(_, _, b)| score < b).unwrap_or(true) {
            best_span = Some((f0, f1, score));
        }
    }

    // Fallback: scan for quietest 0.5s window in the entire clip
    if best_span.is_none() {
        let win = (sr / 2).min(total_frames);
        let step = (sr / 10).max(1);
        let mut best_rms = f64::INFINITY;
        let mut best_f0 = 0usize;
        let mut f = 0;
        while f + win <= total_frames {
            let mut sum_sq = 0.0f64;
            for i in f..f + win {
                let l = stereo[i * 2] as f64;
                let r = stereo[i * 2 + 1] as f64;
                sum_sq += 0.5 * (l * l + r * r);
            }
            let rms = (sum_sq / win as f64).sqrt();
            if rms < best_rms {
                best_rms = rms;
                best_f0 = f;
            }
            f += step;
        }
        if best_rms < 0.05 {
            best_span = Some((best_f0, (best_f0 + win).min(total_frames), best_rms));
        }
    }

    if let Some((f0, f1, _)) = best_span {
        let src_len = f1 - f0;
        if src_len >= target_frames {
            return stereo[f0 * 2..(f0 + target_frames) * 2].to_vec();
        }
        // Crossfade-loop the extracted room tone to reach target_frames cleanly
        let xfade = (sr / 20).min(src_len / 4).max(1);
        let usable = src_len - xfade;
        let mut out = vec![0.0f32; target_frames * 2];
        for i in 0..target_frames {
            let pos = i % usable;
            let idx = (f0 + pos) * 2;
            let mut l = stereo[idx];
            let mut r = stereo[idx + 1];
            if pos < xfade && i >= usable {
                let t = pos as f32 / xfade as f32;
                let g_in = (t * FRAC_PI_2).sin();
                let g_out = (t * FRAC_PI_2).cos();
                let tail_idx = (f0 + usable + pos) * 2;
                l = l * g_in + stereo[tail_idx] * g_out;
                r = r * g_in + stereo[tail_idx + 1] * g_out;
            }
            out[i * 2] = l;
            out[i * 2 + 1] = r;
        }
        return out;
    }

    // Ultimate fallback: subtle -62 dB filtered noise floor (deterministic LCG)
    let mut seed: u64 = 0x5EED_CAFE_1234_5678;
    let mut out = Vec::with_capacity(target_frames * 2);
    let mut prev = 0.0f32;
    let amp = 0.0008f32;
    for _ in 0..target_frames {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let white = (((seed >> 33) as f32) / (u32::MAX as f32 / 2.0)) - 1.0;
        prev = 0.85 * prev + 0.15 * white;
        let v = prev * amp;
        out.push(v);
        out.push(v);
    }
    out
}

#[derive(Debug, Clone)]
pub struct SyncResult {
    /// Time offset in seconds such that `other_time = main_time + offset_secs`.
    pub offset_secs: f64,
    /// Normalized peak correlation in [0.0, 1.0]. Values > 0.35 indicate confident sync.
    pub confidence: f64,
}

fn onset_envelope_100hz(buf: &AudioBuffer) -> Vec<f32> {
    let mono = buf.to_mono();
    let hop = ((buf.sample_rate as f64) / 100.0).round() as usize;
    let hop = hop.max(1);
    let n = mono.len() / hop;
    if n < 2 {
        return Vec::new();
    }

    let mut energies = Vec::with_capacity(n);
    for i in 0..n {
        let slice = &mono[i * hop..(i + 1) * hop];
        let mut sum_sq = 0.0f64;
        for &s in slice {
            let v = s as f64;
            sum_sq += v * v;
        }
        let rms = (sum_sq / slice.len() as f64).sqrt();
        energies.push((1.0 + 1000.0 * rms).ln() as f32);
    }

    // Half-wave rectified first-order difference (onset strength)
    let mut onset = Vec::with_capacity(n);
    onset.push(0.0);
    for i in 1..n {
        let diff = energies[i] - energies[i - 1];
        onset.push(diff.max(0.0));
    }

    // Zero-mean normalize
    let mean = onset.iter().sum::<f32>() / onset.len() as f32;
    for v in &mut onset {
        *v -= mean;
    }
    onset
}

/// Cross-correlate 100 Hz onset-energy envelopes to find multi-cam sync offset and confidence.
/// Convention: `other_time = main_time + offset_secs`.
pub fn sync_second_camera(main_buf: &AudioBuffer, other_buf: &AudioBuffer) -> SyncResult {
    let a = onset_envelope_100hz(main_buf);
    let b = onset_envelope_100hz(other_buf);
    if a.len() < 30 || b.len() < 30 {
        return SyncResult {
            offset_secs: 0.0,
            confidence: 0.0,
        };
    }

    let max_lag = (a.len().max(b.len())).min(6000) as isize; // up to ±60s
    let min_overlap = (a.len().min(b.len()) / 3).clamp(30, 500);

    let corr_at = |x: &[f32], y: &[f32], lag: isize, min_ov: usize| -> Option<f64> {
        let a_start = (-lag).max(0) as usize;
        let b_start = lag.max(0) as usize;
        if a_start >= x.len() || b_start >= y.len() {
            return None;
        }
        let overlap = (x.len() - a_start).min(y.len() - b_start);
        if overlap < min_ov {
            return None;
        }
        let mut dot = 0.0f64;
        let mut na = 0.0f64;
        let mut nb = 0.0f64;
        for i in 0..overlap {
            let va = x[a_start + i] as f64;
            let vb = y[b_start + i] as f64;
            dot += va * vb;
            na += va * va;
            nb += vb * vb;
        }
        let denom = (na * nb).sqrt();
        if denom > 1e-9 {
            Some(dot / denom)
        } else {
            None
        }
    };

    // Coarse-to-fine search: 10x downsampled (10 Hz) scan finds top peaks (~100x faster),
    // then refine at full 100 Hz resolution around the best coarse peaks.
    let mut best_lag = 0isize;
    let mut best_corr = -1.0f64;

    if max_lag > 200 {
        let downsample = |src: &[f32]| -> Vec<f32> {
            src.chunks(10)
                .map(|c| c.iter().copied().fold(0.0f32, f32::max))
                .collect()
        };
        let ca = downsample(&a);
        let cb = downsample(&b);
        let c_max_lag = max_lag / 10;
        let c_min_ov = (min_overlap / 10).max(5);
        let mut peaks: Vec<(f64, isize)> = Vec::new();
        for clag in -c_max_lag..=c_max_lag {
            if let Some(c) = corr_at(&ca, &cb, clag, c_min_ov) {
                peaks.push((c, clag));
            }
        }
        peaks.sort_by(|x, y| y.0.total_cmp(&x.0));
        let mut tested = std::collections::HashSet::new();
        for &(_, clag) in peaks.iter().take(6) {
            let center = clag * 10;
            for lag in (center - 25).max(-max_lag)..=(center + 25).min(max_lag) {
                if !tested.insert(lag) {
                    continue;
                }
                if let Some(c) = corr_at(&a, &b, lag, min_overlap) {
                    if c > best_corr {
                        best_corr = c;
                        best_lag = lag;
                    }
                }
            }
        }
    } else {
        for lag in -max_lag..=max_lag {
            if let Some(c) = corr_at(&a, &b, lag, min_overlap) {
                if c > best_corr {
                    best_corr = c;
                    best_lag = lag;
                }
            }
        }
    }

    SyncResult {
        offset_secs: best_lag as f64 / 100.0,
        confidence: best_corr.clamp(0.0, 1.0),
    }
}

#[derive(Debug, Clone)]
pub struct Prosody {
    pub energy_db: f64,
    pub wpm: f64,
    pub delivery: String,
}

pub fn utterance_prosody(
    buf: &AudioBuffer,
    start: f64,
    end: f64,
    word_count: usize,
    clip_rms_db: f64,
) -> Prosody {
    let mono = &buf.samples;
    let sr = buf.sample_rate.max(1) as f64 * buf.channels.max(1) as f64;
    let f0 = ((start * sr).round() as usize).min(mono.len());
    let f1 = ((end * sr).round() as usize).min(mono.len());

    let energy_db = if f1 > f0 {
        let mut sum_sq = 0.0f64;
        for &s in &mono[f0..f1] {
            let v = s as f64;
            sum_sq += v * v;
        }
        rms_to_db((sum_sq / (f1 - f0) as f64).sqrt())
    } else {
        clip_rms_db
    };

    let dur = (end - start).max(0.1);
    let wpm = if word_count > 0 {
        (word_count as f64 / dur) * 60.0
    } else {
        0.0
    };

    let delivery = if energy_db >= clip_rms_db + 2.5 {
        "energetic"
    } else if energy_db <= clip_rms_db - 4.0 {
        "quiet"
    } else if wpm >= 175.0 {
        "fast"
    } else if wpm > 0.0 && wpm <= 110.0 {
        "slow"
    } else {
        ""
    };

    Prosody {
        energy_db,
        wpm,
        delivery: delivery.to_string(),
    }
}

/// Apply fast-attack (50ms) / slow-release (400ms) sidechain music ducking
/// with crossfaded music loop seams onto a stereo speech buffer.
pub fn apply_sidechain_ducking(
    speech_stereo: &mut [f32],
    music_stereo: &[f32],
    sample_rate: u32,
    audio_polish: f64,
) {
    let total_frames = speech_stereo.len() / 2;
    let music_frames = music_stereo.len() / 2;
    if total_frames == 0 || music_frames == 0 {
        return;
    }

    let sr = sample_rate.max(1) as f32;
    let attack_coeff = (-1.0 / (0.050 * sr)).exp(); // 50ms fast attack
    let release_coeff = (-1.0 / (0.400 * sr)).exp(); // 400ms slow release
    let xfade = ((sr * 0.5) as usize).min(music_frames / 4).max(1);
    let loop_len = (music_frames - xfade).max(1);

    let duck_floor = (0.10 - 0.03 * audio_polish as f32).clamp(0.05, 0.12);
    let base_gain = 0.24f32;
    let fade_in_frames = ((sr * 0.6) as usize).min(total_frames / 4).max(1);
    let fade_out_frames = ((sr * 1.2) as usize).min(total_frames / 3).max(1);
    let mut env = 0.0f32;

    for f in 0..total_frames {
        let sl = speech_stereo[f * 2];
        let sr_sample = speech_stereo[f * 2 + 1];
        // RMS-like energy envelope (avoids pumping on single transient spikes)
        let level = ((sl * sl + sr_sample * sr_sample) * 0.5).sqrt();

        if level > env {
            env = attack_coeff * env + (1.0 - attack_coeff) * level;
        } else {
            env = release_coeff * env + (1.0 - release_coeff) * level;
        }

        // Map speech envelope [0.008 .. 0.10] -> duck factor [0.0 .. 1.0]
        let duck = ((env - 0.008) / 0.092).clamp(0.0, 1.0);
        let mut gain = base_gain * (1.0 - duck) + duck_floor * duck;

        // Smooth bookend fades so music never chops in or out abruptly
        if f < fade_in_frames {
            gain *= (f as f32 / fade_in_frames as f32 * FRAC_PI_2).sin();
        }
        let rem = total_frames.saturating_sub(1 + f);
        if rem < fade_out_frames {
            gain *= (rem as f32 / fade_out_frames as f32 * FRAC_PI_2).sin();
        }

        // Crossfaded music loop sample
        let pos = f % loop_len;
        let mut ml = music_stereo[pos * 2];
        let mut mr = music_stereo[pos * 2 + 1];
        if pos < xfade && f >= loop_len {
            let t = pos as f32 / xfade as f32;
            let g_in = (t * FRAC_PI_2).sin();
            let g_out = (t * FRAC_PI_2).cos();
            let tail = (loop_len + pos) * 2;
            if tail + 1 < music_stereo.len() {
                ml = ml * g_in + music_stereo[tail] * g_out;
                mr = mr * g_in + music_stereo[tail + 1] * g_out;
            }
        }

        speech_stereo[f * 2] += ml * gain;
        speech_stereo[f * 2 + 1] += mr * gain;
    }
}

/// Pure-Rust 32-bit float timeline audio mixer:
/// - Equal-power crossfades (15ms tight cuts / 28ms pause joins)
/// - Real room-tone seam fill blended smoothly across cut boundaries (scaled by `audio_polish`)
/// - Fast-attack / slow-release sidechain music ducking with crossfaded loop seams
pub fn mix_timeline(project: &Project, cache_dir: &Path, out_wav: &Path) -> Result<(), String> {
    let sr = 48000u32;
    let total_dur = project
        .timeline
        .iter()
        .map(|t| t.timeline_end)
        .fold(0.0f64, f64::max);
    let total_frames = ((total_dur * sr as f64).ceil() as usize).max(1);

    // Load cached WAVs for all referenced clips
    let mut clip_audio: HashMap<usize, AudioBuffer> = HashMap::new();
    for clip in &project.clips {
        if !project.timeline.iter().any(|t| t.audio_clip_id == clip.id) {
            continue;
        }
        let Some(wav_path) = crate::storage::audio(clip, cache_dir)? else {
            continue;
        };
        clip_audio.insert(clip.id, read_wav_f32(&wav_path)?);
    }

    // Sample room-tone bed from main clip
    let main_clip_id = project
        .clips
        .iter()
        .find(|c| c.role == "main")
        .map(|c| c.id)
        .unwrap_or(0);
    let room_tone: Vec<f32> = if let Some(main_buf) = clip_audio.get(&main_clip_id) {
        let existing = project.silences_for(main_clip_id);
        if !existing.is_empty() {
            sample_room_tone(main_buf, existing, 2.0)
        } else {
            let vad = detect_speech_segments(main_buf);
            sample_room_tone(main_buf, &vad.silences, 2.0)
        }
    } else {
        vec![0.0; sr as usize * 4]
    };
    let rt_frames = (room_tone.len() / 2).max(1);

    let mut mix = vec![0.0f32; total_frames * 2];
    let polish = project.dials.audio_polish.clamp(0.0, 1.0) as f32;
    let rt_gain = 0.25 + 0.75 * polish;

    // Per-clip loudness leveling for multi-clip projects (clamped +/-12 dB to -20 dBFS target)
    let multi_clip = clip_audio.len() > 1;
    let clip_gains: HashMap<usize, f32> = project
        .clips
        .iter()
        .map(|c| {
            let g = if multi_clip && c.rms_db > -50.0 && c.rms_db < -3.0 {
                let delta_db = (-20.0 - c.rms_db).clamp(-12.0, 12.0);
                10.0f32.powf(delta_db as f32 / 20.0)
            } else {
                1.0
            };
            (c.id, g)
        })
        .collect();

    for (idx, seg) in project.timeline.iter().enumerate() {
        let out_start = ((seg.timeline_start * sr as f64).round() as usize).min(total_frames);
        let out_end = ((seg.timeline_end * sr as f64).round() as usize).min(total_frames);
        if out_end <= out_start {
            continue;
        }
        let seg_frames = out_end - out_start;

        // Word cut (12ms), pause/retake join (25ms), opening/closing (15ms)
        let fade_ms = if idx == 0 {
            0.015
        } else if seg.join_kind == "word" {
            0.012
        } else {
            0.025
        };
        let fade_frames = ((sr as f64 * fade_ms).round() as usize).min(seg_frames / 3);
        let clip_gain = *clip_gains.get(&seg.audio_clip_id).unwrap_or(&1.0);

        let has_adjacent_next = idx + 1 < project.timeline.len()
            && ((project.timeline[idx + 1].timeline_start * sr as f64).round() as usize)
                .min(total_frames)
                == out_end;

        if let Some(buf) = clip_audio.get(&seg.audio_clip_id) {
            let stereo = &buf.samples;
            let src_total = stereo.len() / 2;
            let src_start =
                ((seg.source_start * buf.sample_rate as f64).round() as usize).min(src_total);

            for i in 0..seg_frames {
                let sf = src_start + i;
                if sf >= src_total {
                    break;
                }
                let mut g = 1.0f32;
                if fade_frames > 0 && i < fade_frames {
                    let t = i as f32 / fade_frames as f32;
                    g = (t * FRAC_PI_2).sin();
                } else if !has_adjacent_next && fade_frames > 0 && i >= seg_frames - fade_frames {
                    let t = (seg_frames - 1 - i) as f32 / fade_frames as f32;
                    g = (t * FRAC_PI_2).sin();
                }

                let dst = (out_start + i) * 2;
                mix[dst] += stereo[sf * 2] * g * clip_gain;
                mix[dst + 1] += stereo[sf * 2 + 1] * g * clip_gain;

                // Blend room-tone seam fill only on outer bookends (interior joins get true overlap below)
                if fade_frames > 0
                    && ((idx == 0 && i < fade_frames)
                        || (!has_adjacent_next && i >= seg_frames - fade_frames))
                {
                    let rt_weight = (1.0 - g) * rt_gain;
                    let rtf = (out_start + i) % rt_frames;
                    mix[dst] += room_tone[rtf * 2] * rt_weight;
                    mix[dst + 1] += room_tone[rtf * 2 + 1] * rt_weight;
                }
            }

            // True equal-power overlap tail into the start of the NEXT segment (cos^2 + sin^2 = 1!)
            if has_adjacent_next && fade_frames > 0 {
                let overlap = fade_frames.min(total_frames.saturating_sub(out_end));
                let tail_src = src_start + seg_frames;
                for k in 0..overlap {
                    let sf = tail_src + k;
                    let dst = (out_end + k) * 2;
                    let t = k as f32 / overlap as f32;
                    let g_out = (t * FRAC_PI_2).cos();
                    if sf < src_total {
                        mix[dst] += stereo[sf * 2] * g_out * clip_gain;
                        mix[dst + 1] += stereo[sf * 2 + 1] * g_out * clip_gain;
                    } else {
                        let rtf = (out_end + k) % rt_frames;
                        mix[dst] += room_tone[rtf * 2] * g_out * rt_gain;
                        mix[dst + 1] += room_tone[rtf * 2 + 1] * g_out * rt_gain;
                    }
                }
            }
        }

        // Covers replace the picture only. Never introduce a second microphone.
    }

    if project.story.speech {
        crate::events::stage("Reducing background noise");
        // afftdn has a two-hop (25 ms) delay at 48 kHz. Flush its tail
        // before trimming that delay, preserving the exact sample count.
        let tmp = || {
            tempfile::Builder::new()
                .suffix(".wav")
                .tempfile_in(cache_dir)
                .map_err(|e| e.to_string())
        };
        let input = tmp()?;
        let output = tmp()?;
        write_wav_f32(
            input.path(),
            &AudioBuffer {
                sample_rate: sr,
                channels: 2,
                samples: mix,
            },
        )?;
        let ok = std::process::Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-y", "-i"])
            .arg(input.path())
            .args([
                "-af",
                "apad=pad_len=1200,afftdn=nr=6:nf=-42,atrim=start_sample=1200,asetpts=N/SR/TB",
                "-c:a",
                "pcm_f32le",
            ])
            .arg(output.path())
            .status()
            .map_err(|e| e.to_string())?;
        if !ok.success() {
            return Err("Speech cleanup failed".into());
        }
        mix = read_wav_f32(output.path())?.samples;
        if mix.len() != total_frames * 2 {
            return Err("Speech cleanup changed duration".into());
        }
    }
    // Sidechain music ducking if music_path is set
    if !project.music_path.is_empty() && Path::new(&project.music_path).exists() {
        let music_wav = cache_dir.join(format!(
            "music-{}.wav",
            crate::storage::identity(Path::new(&project.music_path))?
        ));
        if !music_wav.exists() {
            media::decode_wav_48k(Path::new(&project.music_path), &music_wav)?;
        }
        {
            let mbuf = read_wav_f32(&music_wav)?;
            let mstereo = mbuf.to_stereo();
            apply_sidechain_ducking(&mut mix, &mstereo, sr, project.dials.audio_polish);
        }
    }

    // Gentle soft-limiter at 0.98 to prevent digital clipping
    for s in &mut mix {
        if s.abs() > 0.98 {
            *s = s.signum() * (0.98 + 0.02 * ((s.abs() - 0.98) * 10.0).tanh());
        }
    }

    let out_buf = AudioBuffer {
        sample_rate: sr,
        channels: 2,
        samples: mix,
    };
    write_wav_f32(out_wav, &out_buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    fn sine_buf(sr: u32, secs: f64, freq: f32, amp: f32) -> AudioBuffer {
        let frames = (sr as f64 * secs) as usize;
        let mut samples = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let v = (TAU * freq * i as f32 / sr as f32).sin() * amp;
            samples.push(v);
            samples.push(v);
        }
        AudioBuffer {
            sample_rate: sr,
            channels: 2,
            samples,
        }
    }

    #[test]
    fn wav_f32_round_trip() {
        let tmp = std::env::temp_dir().join("botcut_v2_test_roundtrip.wav");
        let orig = sine_buf(48000, 0.25, 440.0, 0.5);
        write_wav_f32(&tmp, &orig).unwrap();
        let read_back = read_wav_f32(&tmp).unwrap();
        let _ = fs::remove_file(&tmp);

        assert_eq!(read_back.sample_rate, 48000);
        assert_eq!(read_back.channels, 2);
        assert_eq!(read_back.samples.len(), orig.samples.len());
        let max_err = orig
            .samples
            .iter()
            .zip(read_back.samples.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(max_err < 1e-6);
    }

    #[test]
    fn vad_and_room_tone_sampling() {
        let sr = 48000u32;
        let frames = sr as usize * 5;
        let mut samples = vec![0.001f32; frames * 2]; // low ambient floor
                                                      // Speech burst 1: 0.5s..1.5s, tiny 0.15s breath gap, burst 2: 1.65s..2.5s (should bridge!)
                                                      // Silence: 2.5s..5.0s (clean 2.5s room tone)
        for i in 0..frames {
            let t = i as f64 / sr as f64;
            let amp = if (0.5..1.5).contains(&t) || (1.65..2.5).contains(&t) {
                0.25
            } else {
                0.001
            };
            let v = (TAU * 220.0 * t as f32).sin() * amp;
            samples[i * 2] = v;
            samples[i * 2 + 1] = v;
        }
        let buf = AudioBuffer {
            sample_rate: sr,
            channels: 2,
            samples,
        };
        let vad = detect_speech_segments(&buf);
        assert_eq!(vad.speech.len(), 1, "0.15s breath gap should be bridged");
        assert!((vad.speech[0].0 - 0.5).abs() < 0.08);
        assert!((vad.speech[0].1 - 2.5).abs() < 0.08);
        assert!(!vad.silences.is_empty());

        let rt = sample_room_tone(&buf, &vad.silences, 2.0);
        assert_eq!(rt.len(), sr as usize * 2 * 2);
        let rt_peak = rt.iter().map(|v| v.abs()).fold(0.0f32, f32::max);
        assert!(
            rt_peak < 0.01,
            "room tone should come from silence, not speech"
        );
    }

    #[test]
    fn multi_cam_sync_shifted_signal() {
        let sr = 48000u32;
        let dur_frames = sr as usize * 6;
        let mut main_s = vec![0.0f32; dur_frames];
        // Place distinct percussive claps/syllables at irregular timestamps
        let onsets = [0.6, 1.15, 1.9, 2.35, 3.1, 3.85, 4.4];
        for &t0 in &onsets {
            let start = (t0 * sr as f64) as usize;
            let len = (0.08 * sr as f64) as usize;
            for i in 0..len {
                if start + i < dur_frames {
                    let env = (-8.0 * i as f32 / len as f32).exp();
                    main_s[start + i] += (TAU * 500.0 * i as f32 / sr as f32).sin() * 0.7 * env;
                }
            }
        }

        // Shift Cam B by +1.25s (Cam B started 1.25s earlier, so events occur 1.25s later in Cam B)
        let shift_secs = 1.25f64;
        let shift_frames = (shift_secs * sr as f64) as usize;
        let mut other_s = vec![0.0f32; dur_frames + shift_frames];
        for i in 0..dur_frames {
            other_s[i + shift_frames] = main_s[i] * 0.6;
        }

        let main_buf = AudioBuffer {
            sample_rate: sr,
            channels: 1,
            samples: main_s,
        };
        let other_buf = AudioBuffer {
            sample_rate: sr,
            channels: 1,
            samples: other_s,
        };

        let res = sync_second_camera(&main_buf, &other_buf);
        assert!(
            res.confidence > 0.7,
            "expected high sync confidence, got {}",
            res.confidence
        );
        assert!(
            (res.offset_secs - shift_secs).abs() <= 0.03,
            "expected offset ~1.25s, got {}",
            res.offset_secs
        );
    }

    #[test]
    fn sidechain_ducking_attenuates_under_speech() {
        let sr = 48000u32;
        let total = sr as usize * 3; // 0..1s silence, 1..2s speech, 2..3s silence
        let mut speech = vec![0.0f32; total * 2];
        for f in (sr as usize)..(sr as usize * 2) {
            let v = (TAU * 300.0 * f as f32 / sr as f32).sin() * 0.3;
            speech[f * 2] = v;
            speech[f * 2 + 1] = v;
        }
        // Constant music bed
        let mut music = vec![0.0f32; sr as usize * 2 * 2];
        for f in 0..(sr as usize * 2) {
            let v = (TAU * 1000.0 * f as f32 / sr as f32).sin() * 0.5;
            music[f * 2] = v;
            music[f * 2 + 1] = v;
        }

        let speech_copy = speech.clone();
        apply_sidechain_ducking(&mut speech, &music, sr, 0.75);

        // Measure music-only energy during initial silence (0.2..0.8s) vs during speech (1.2..1.8s)
        let mut quiet_energy = 0.0f64;
        let mut ducked_energy = 0.0f64;
        for f in (sr as usize / 5)..(sr as usize * 4 / 5) {
            let m = (speech[f * 2] - speech_copy[f * 2]) as f64;
            quiet_energy += m * m;
        }
        for f in (sr as usize + sr as usize / 5)..(sr as usize + sr as usize * 4 / 5) {
            let m = (speech[f * 2] - speech_copy[f * 2]) as f64;
            ducked_energy += m * m;
        }
        assert!(
            ducked_energy < quiet_energy * 0.25,
            "music should duck strongly under speech: ducked={} quiet={}",
            ducked_energy,
            quiet_energy
        );
    }
}
