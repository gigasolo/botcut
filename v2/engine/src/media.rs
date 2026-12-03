use crate::edl::{BrollBeat, Clip, GpuInfo};
use crate::json;
use std::fs;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct ProbeInfo {
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub has_audio: bool,
}

fn parse_fps_ratio(s: &str) -> Option<f64> {
    if let Some((num, den)) = s.split_once('/') {
        let n: f64 = num.trim().parse().ok()?;
        let d: f64 = den.trim().parse().ok()?;
        if d > 0.0 && n > 0.0 {
            return Some(n / d);
        }
    } else if let Ok(v) = s.trim().parse::<f64>() {
        if v > 0.0 {
            return Some(v);
        }
    }
    None
}

pub fn probe(path: &Path) -> Result<ProbeInfo, String> {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
        ])
        .arg(path)
        .output()
        .map_err(|e| format!("Failed to run ffprobe: {}", e))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "ffprobe failed for {}: {}",
            path.display(),
            stderr.trim()
        ));
    }

    let stdout = String::from_utf8_lossy(&out.stdout);
    let val = json::parse(&stdout)
        .map_err(|e| format!("Failed to parse ffprobe JSON: {}", e))?;

    let mut duration = val
        .get("format")
        .and_then(|f| f.get_str("duration"))
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0);

    let mut width = 1920u32;
    let mut height = 1080u32;
    let mut fps = 30.0f64;
    let mut has_audio = false;

    if let Some(streams) = val.get_array("streams") {
        for st in streams {
            let codec_type = st.get_str("codec_type").unwrap_or("");
            if codec_type == "video" {
                if let Some(w) = st.get_usize("width") {
                    if w > 0 {
                        width = w as u32;
                    }
                }
                if let Some(h) = st.get_usize("height") {
                    if h > 0 {
                        height = h as u32;
                    }
                }
                if let Some(fr) = st
                    .get_str("avg_frame_rate")
                    .and_then(parse_fps_ratio)
                    .or_else(|| st.get_str("r_frame_rate").and_then(parse_fps_ratio))
                {
                    if (1.0..=240.0).contains(&fr) {
                        fps = fr;
                    }
                }
                if duration <= 0.0 {
                    if let Some(d) = st.get_str("duration").and_then(|s| s.parse::<f64>().ok()) {
                        duration = d;
                    }
                }
            } else if codec_type == "audio" {
                has_audio = true;
                if duration <= 0.0 {
                    if let Some(d) = st.get_str("duration").and_then(|s| s.parse::<f64>().ok()) {
                        duration = d;
                    }
                }
            }
        }
    }

    Ok(ProbeInfo {
        duration,
        width,
        height,
        fps,
        has_audio,
    })
}

pub fn detect_vaapi() -> GpuInfo {
    let dev = "/dev/dri/renderD128";
    if !Path::new(dev).exists() {
        return GpuInfo {
            vaapi_device: String::new(),
            encoder: "libx264".to_string(),
        };
    }

    let ok = Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-vaapi_device",
            dev,
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=64x64:d=0.1",
            "-vf",
            "format=nv12,hwupload",
            "-c:v",
            "h264_vaapi",
            "-f",
            "null",
            "-",
        ])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    if ok {
        GpuInfo {
            vaapi_device: dev.to_string(),
            encoder: "h264_vaapi".to_string(),
        }
    } else {
        GpuInfo {
            vaapi_device: String::new(),
            encoder: "libx264".to_string(),
        }
    }
}

/// Single-pass ffmpeg decode to 48 kHz stereo IEEE float32 WAV.
pub fn decode_wav_48k(src: &Path, dst_wav: &Path) -> Result<(), String> {
    if let Some(parent) = dst_wav.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create cache dir: {}", e))?;
    }
    let out = Command::new("ffmpeg")
        .args(["-y", "-hide_banner", "-loglevel", "error", "-i"])
        .arg(src)
        .args(["-vn", "-ac", "2", "-ar", "48000", "-c:a", "pcm_f32le"])
        .arg(dst_wav)
        .output()
        .map_err(|e| format!("Failed to invoke ffmpeg: {}", e))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "ffmpeg audio decode failed for {}: {}",
            src.display(),
            stderr.trim()
        ));
    }
    Ok(())
}

/// Computes Laplacian edge-gradient variance from a raw grayscale frame (w x h bytes).
pub fn grayscale_sharpness(gray: &[u8], w: usize, h: usize) -> f64 {
    if w < 3 || h < 3 || gray.len() < w * h {
        return 0.0;
    }
    let mut sum = 0.0f64;
    let mut sum_sq = 0.0f64;
    let mut count = 0usize;
    for y in 1..(h - 1) {
        let row = y * w;
        for x in 1..(w - 1) {
            let c = gray[row + x] as f64;
            let lap = gray[row - w + x] as f64
                + gray[row + w + x] as f64
                + gray[row + x - 1] as f64
                + gray[row + x + 1] as f64
                - 4.0 * c;
            sum += lap;
            sum_sq += lap * lap;
            count += 1;
        }
    }
    if count == 0 {
        return 0.0;
    }
    let mean = sum / count as f64;
    (sum_sq / count as f64 - mean * mean).max(0.0).sqrt()
}

fn measure_frame_sharpness(src: &Path, ts: f64) -> f64 {
    let w = 160usize;
    let h = 90usize;
    let out = Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-ss",
            &format!("{:.3}", ts),
            "-i",
        ])
        .arg(src)
        .args([
            "-frames:v",
            "1",
            "-vf",
            "scale=160:90,format=gray",
            "-f",
            "rawvideo",
            "pipe:1",
        ])
        .output();

    match out {
        Ok(o) if o.status.success() => grayscale_sharpness(&o.stdout, w, h),
        _ => 0.0,
    }
}

fn extract_thumb(src: &Path, ts: f64, dst_jpg: &Path) {
    let _ = Command::new("ffmpeg")
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-ss",
            &format!("{:.3}", ts),
            "-i",
        ])
        .arg(src)
        .args(["-frames:v", "1", "-vf", "scale=320:-2", "-q:v", "4"])
        .arg(dst_jpg)
        .output();
}

/// Slice a B-roll clip into 1.5–4.5s beats using ffmpeg scene-change detection,
/// extract a midpoint JPEG thumbnail, and compute a sharpness score for each beat.
pub fn slice_broll(
    clip: &Clip,
    cache_dir: &Path,
    start_beat_id: usize,
) -> Result<Vec<BrollBeat>, String> {
    fs::create_dir_all(cache_dir)
        .map_err(|e| format!("Failed to create cache dir: {}", e))?;

    let src = Path::new(&clip.path);
    let mut cuts = vec![0.0f64];

    if let Ok(out) = Command::new("ffmpeg")
        .args(["-hide_banner", "-i"])
        .arg(src)
        .args(["-vf", "select='gt(scene,0.3)',showinfo", "-f", "null", "-"])
        .output()
    {
        let stderr = String::from_utf8_lossy(&out.stderr);
        for line in stderr.lines() {
            if let Some(idx) = line.find("pts_time:") {
                let rest = &line[idx + 9..];
                let token = rest.split_whitespace().next().unwrap_or("");
                if let Ok(t) = token.parse::<f64>() {
                    if t > 0.5 && t < clip.duration - 0.5 {
                        if cuts.last().map(|&prev| t - prev >= 1.2).unwrap_or(true) {
                            cuts.push(t);
                        }
                    }
                }
            }
        }
    }
    if clip.duration > 0.1 {
        cuts.push(clip.duration);
    }

    // Subdivide long scenes into 1.5-4.5s beats
    let mut spans: Vec<(f64, f64)> = Vec::new();
    for pair in cuts.windows(2) {
        let mut s = pair[0];
        let e = pair[1];
        if e - s < 1.5 {
            if spans.is_empty() && clip.duration < 1.5 && e - s > 0.2 {
                spans.push((s, e));
            }
            continue;
        }
        while e - s > 4.5 {
            let chunk = ((e - s) / ((e - s) / 3.0).ceil()).clamp(1.5, 4.5);
            spans.push((s, s + chunk));
            s += chunk;
        }
        if e - s >= 1.5 {
            spans.push((s, e));
        }
    }

    if spans.is_empty() && clip.duration > 0.2 {
        spans.push((0.0, clip.duration.min(4.5)));
    }

    let mut beats = Vec::with_capacity(spans.len());
    for (i, (s, e)) in spans.into_iter().enumerate() {
        let id = start_beat_id + i;
        let mid = (s + e) * 0.5;
        let thumb_path = cache_dir.join(format!("broll_{}.jpg", id));
        extract_thumb(src, mid, &thumb_path);
        let sharpness = measure_frame_sharpness(src, mid);
        beats.push(BrollBeat {
            id,
            clip_id: clip.id,
            start: s,
            end: e,
            sharpness,
            thumb: thumb_path.to_string_lossy().to_string(),
        });
    }

    Ok(beats)
}
