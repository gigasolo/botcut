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
    pub audio_duration: Option<f64>,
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
    let val = json::parse(&stdout).map_err(|e| format!("Failed to parse ffprobe JSON: {}", e))?;

    let mut duration = val
        .get("format")
        .and_then(|f| f.get_str("duration"))
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0);

    let mut width = 0u32;
    let mut height = 1080u32;
    let mut fps = 30.0f64;
    let mut has_audio = false;
    let mut audio_duration = None;

    if let Some(streams) = val.get_array("streams") {
        for st in streams {
            let codec_type = st.get_str("codec_type").unwrap_or("");
            if codec_type == "video"
                && width == 0
                && st
                    .get("disposition")
                    .and_then(|v| v.get_i64("attached_pic"))
                    != Some(1)
            {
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
                if let Some(d) = st
                    .get_str("duration")
                    .and_then(|s| s.parse::<f64>().ok())
                    .filter(|v| *v > 0.)
                {
                    duration = d;
                }
            } else if codec_type == "audio" && !has_audio {
                audio_duration = st.get_str("duration").and_then(|s| s.parse::<f64>().ok());
                has_audio = true;
                if duration <= 0.0 {
                    if let Some(d) = st.get_str("duration").and_then(|s| s.parse::<f64>().ok()) {
                        duration = d;
                    }
                }
            }
        }
    }

    if width == 0 || !duration.is_finite() || duration <= 0.0 {
        return Err(format!("No playable video stream in {}", path.display()));
    }
    Ok(ProbeInfo {
        duration,
        width,
        height,
        fps,
        has_audio,
        audio_duration,
    })
}

/// Probe an audio-only or video-with-audio file and return its positive duration in seconds.
pub fn probe_audio_duration(path: &Path) -> Result<f64, String> {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "a:0",
            "-show_entries",
            "stream=duration:format=duration",
            "-of",
            "default=nw=1:nk=1",
        ])
        .arg(path)
        .output()
        .map_err(|e| format!("Failed to run ffprobe: {e}"))?;
    if !out.status.success() {
        return Err("Choose an audio or video file with sound.".into());
    }
    let dur = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| line.trim().parse::<f64>().ok())
        .find(|d| d.is_finite() && *d > 0.05)
        .ok_or_else(|| "Choose an audio or video file with sound.".to_string())?;
    Ok(dur)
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
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create cache dir: {}", e))?;
    }
    let out = Command::new("ffmpeg")
        .args(["-y", "-hide_banner", "-loglevel", "error", "-i"])
        .arg(src)
        .args([
            "-map",
            "0:a:0",
            "-vn",
            "-ac",
            "2",
            "-ar",
            "48000",
            "-c:a",
            "pcm_f32le",
        ])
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

pub fn measure_frame_sharpness(src: &Path, ts: f64) -> f64 {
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

pub fn extract_thumb(src: &Path, ts: f64, dst_jpg: &Path) {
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
    fs::create_dir_all(cache_dir).map_err(|e| format!("Failed to create cache dir: {}", e))?;

    let src = Path::new(&clip.path);
    let mut cuts = vec![0.0f64];

    if let Ok(out) = Command::new("ffmpeg")
        .args(["-hide_banner", "-threads", "4", "-i"])
        .arg(src)
        .args([
            "-an",
            "-vf",
            "fps=5,scale=320:-2:flags=fast_bilinear,select='gt(scene,0.3)',showinfo",
            "-f",
            "null",
            "-",
        ])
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

    let total = spans.len();
    let results: std::sync::Arc<std::sync::Mutex<Vec<Option<BrollBeat>>>> =
        std::sync::Arc::new(std::sync::Mutex::new(vec![None; total]));
    let work: std::sync::Arc<std::sync::Mutex<Vec<(usize, f64, f64)>>> = std::sync::Arc::new(
        std::sync::Mutex::new(
            spans
                .into_iter()
                .enumerate()
                .map(|(i, (s, e))| (i, s, e))
                .collect(),
        ),
    );
    let workers = 4.min(total.max(1));
    let mut handles = Vec::with_capacity(workers);
    for _ in 0..workers {
        let q = work.clone();
        let out = results.clone();
        let src_p = src.to_path_buf();
        let cache_p = cache_dir.to_path_buf();
        let clip_id = clip.id;
        handles.push(std::thread::spawn(move || loop {
            let item = q.lock().unwrap().pop();
            let Some((i, s, e)) = item else { break };
            let id = start_beat_id + i;
            let mid = (s + e) * 0.5;
            let thumb_path = cache_p.join(format!("broll_{}.jpg", id));
            extract_thumb(&src_p, mid, &thumb_path);
            let sharpness = measure_frame_sharpness(&src_p, mid);
            out.lock().unwrap()[i] = Some(BrollBeat {
                id,
                clip_id,
                start: s,
                end: e,
                sharpness,
                thumb: thumb_path.to_string_lossy().to_string(),
            });
        }));
    }
    for h in handles {
        let _ = h.join();
    }
    let beats: Vec<BrollBeat> = results
        .lock()
        .unwrap()
        .drain(..)
        .flatten()
        .collect();

    Ok(beats)
}

fn find_yunet_model() -> Option<std::path::PathBuf> {
    if let Ok(env_p) = std::env::var("BOTCUT_YUNET_MODEL") {
        let p = std::path::PathBuf::from(env_p);
        if p.exists() {
            return Some(p);
        }
    }
    let mut candidates = vec![
        std::path::PathBuf::from("cli/botcut/data/face_detection_yunet_2023mar.onnx"),
        std::path::PathBuf::from("../cli/botcut/data/face_detection_yunet_2023mar.onnx"),
        std::path::PathBuf::from("../../cli/botcut/data/face_detection_yunet_2023mar.onnx"),
        std::path::PathBuf::from("/usr/share/botcut/face_detection_yunet_2023mar.onnx"),
    ];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates
                .push(dir.join("../../../../cli/botcut/data/face_detection_yunet_2023mar.onnx"));
            candidates.push(dir.join("../../../cli/botcut/data/face_detection_yunet_2023mar.onnx"));
        }
    }
    candidates.into_iter().find(|p| p.exists())
}

fn find_python_for_cv2() -> String {
    let mut candidates = vec![
        std::path::PathBuf::from("cli/.venv/bin/python3"),
        std::path::PathBuf::from("../cli/.venv/bin/python3"),
        std::path::PathBuf::from("../../cli/.venv/bin/python3"),
    ];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("../../../../cli/.venv/bin/python3"));
        }
    }
    for c in candidates {
        if c.exists() {
            return c.to_string_lossy().to_string();
        }
    }
    "python3".to_string()
}

/// Detect normalized speaker eye point (eye_x, eye_y in 0..1) using YuNet ONNX.
/// Falls back to upper-third framing (0.50, 0.34) when no face or OpenCV is available.
pub fn detect_eye_point(src: &Path, sample_ts: f64, cache_dir: &Path) -> (f64, f64) {
    let fallback = (0.50, 0.34);
    let model = match find_yunet_model() {
        Some(m) => m,
        None => return fallback,
    };
    let _ = fs::create_dir_all(cache_dir);
    let frame_jpg = cache_dir.join(format!("eye_probe_{:.0}.jpg", sample_ts * 1000.0));
    let ok = Command::new("ffmpeg")
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-ss",
            &format!("{:.3}", sample_ts.max(0.0)),
            "-i",
        ])
        .arg(src)
        .args(["-frames:v", "1", "-vf", "scale=640:-2", "-q:v", "4"])
        .arg(&frame_jpg)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    if !ok || !frame_jpg.exists() {
        return fallback;
    }

    let script = r#"
import sys, cv2
img = cv2.imread(sys.argv[1])
if img is None:
    sys.exit(1)
h, w = img.shape[:2]
det = cv2.FaceDetectorYN.create(sys.argv[2], "", (w, h), 0.6, 0.3, 10)
_, faces = det.detect(img)
if faces is None or len(faces) == 0:
    sys.exit(1)
best = max(faces, key=lambda f: float(f[2] * f[3]) * float(f[14]))
ex = 0.5 * (float(best[4]) + float(best[6])) / float(w)
ey = 0.5 * (float(best[5]) + float(best[7])) / float(h)
print(f"{ex:.4f} {ey:.4f}")
"#;

    let py = find_python_for_cv2();
    let out = Command::new(&py)
        .args(["-c", script])
        .arg(&frame_jpg)
        .arg(&model)
        .output();
    let _ = fs::remove_file(&frame_jpg);

    if let Ok(o) = out {
        if o.status.success() {
            let s = String::from_utf8_lossy(&o.stdout);
            let parts: Vec<&str> = s.split_whitespace().collect();
            if parts.len() >= 2 {
                if let (Ok(ex), Ok(ey)) = (parts[0].parse::<f64>(), parts[1].parse::<f64>()) {
                    if ex.is_finite() && ey.is_finite() {
                        return (ex.clamp(0.20, 0.80), ey.clamp(0.15, 0.65));
                    }
                }
            }
        }
    }
    fallback
}

/// Batched per-clip face tracking: samples up to `max_samples` timestamps in ONE Python/YuNet
/// process (avoiding repeated cold starts), returning temporally smoothed `[t, eye_x, eye_y]`
/// samples so vertical 9:16 exports and punch-ins follow a moving speaker smoothly.
pub fn detect_eye_track(src: &Path, duration: f64, max_samples: usize) -> Vec<[f64; 3]> {
    let model = match find_yunet_model() {
        Some(m) => m,
        None => return vec![],
    };
    if duration < 1.5 {
        return vec![];
    }
    let count = ((duration / 4.0).ceil() as usize).clamp(2, max_samples.max(2));
    let py = find_python_for_cv2();
    let script = r#"
import sys, cv2
cap = cv2.VideoCapture(sys.argv[1])
if not cap.isOpened():
    sys.exit(0)
det = None
for raw_t in sys.argv[3:]:
    t = float(raw_t)
    cap.set(cv2.CAP_PROP_POS_MSEC, t * 1000.0)
    ok, frame = cap.read()
    if not ok or frame is None:
        continue
    h, w = frame.shape[:2]
    scale = min(1.0, 640.0 / max(w, 1))
    if scale < 1.0:
        frame = cv2.resize(frame, (int(w * scale), int(h * scale)))
        h, w = frame.shape[:2]
    if det is None:
        det = cv2.FaceDetectorYN.create(sys.argv[2], "", (w, h), 0.6, 0.3, 10)
    else:
        det.setInputSize((w, h))
    _, faces = det.detect(frame)
    if faces is not None and len(faces) > 0:
        best = max(faces, key=lambda f: float(f[2] * f[3]) * float(f[14]))
        ex = 0.5 * (float(best[4]) + float(best[6])) / float(w)
        ey = 0.5 * (float(best[5]) + float(best[7])) / float(h)
        print(f"{t:.3f} {ex:.4f} {ey:.4f}")
cap.release()
"#;
    let mut cmd = Command::new(&py);
    cmd.args(["-c", script]).arg(src).arg(&model);
    for i in 0..count {
        let t = (i as f64 + 0.5) * duration / count as f64;
        cmd.arg(format!("{t:.3}"));
    }
    let Ok(out) = cmd.output() else {
        return vec![];
    };
    if !out.status.success() {
        return vec![];
    }
    let mut raw: Vec<[f64; 3]> = Vec::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let p: Vec<&str> = line.split_whitespace().collect();
        if p.len() >= 3 {
            if let (Ok(t), Ok(x), Ok(y)) = (
                p[0].parse::<f64>(),
                p[1].parse::<f64>(),
                p[2].parse::<f64>(),
            ) {
                if t.is_finite() && x.is_finite() && y.is_finite() {
                    raw.push([t, x.clamp(0.18, 0.82), y.clamp(0.15, 0.65)]);
                }
            }
        }
    }
    // Exponential smoothing with 2.5% deadzone so framing never jitters on micro head movements
    let mut smoothed: Vec<[f64; 3]> = Vec::with_capacity(raw.len());
    for pt in raw {
        if let Some(&prev) = smoothed.last() {
            let dx = pt[1] - prev[1];
            let dy = pt[2] - prev[2];
            let nx = if dx.abs() < 0.025 { prev[1] } else { prev[1] + 0.45 * dx };
            let ny = if dy.abs() < 0.025 { prev[2] } else { prev[2] + 0.45 * dy };
            smoothed.push([pt[0], nx, ny]);
        } else {
            smoothed.push(pt);
        }
    }
    smoothed
}
