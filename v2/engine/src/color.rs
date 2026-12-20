//! Automatic multi-camera color matching (ported from v1's `color.py`).
//! Samples overlapping frames from Cam A (main) and synced Cam B (angle),
//! computes weighted RGB/luma statistics with face-ROI emphasis, and produces
//! a clamped, subtle FFmpeg `eq` + `colorbalance` filter for Cam B.

use crate::edl::{Clip, Project};
use std::path::Path;
use std::process::Command;

const W: usize = 96;
const H: usize = 54;

struct FrameStats {
    r_mean: f64,
    g_mean: f64,
    b_mean: f64,
    luma_mean: f64,
    luma_std: f64,
}

fn sample_rgb_stats(path: &Path, ts: f64, eye_x: f64, eye_y: f64) -> Option<FrameStats> {
    let out = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-ss",
            &format!("{:.3}", ts.max(0.0)),
            "-i",
        ])
        .arg(path)
        .args([
            "-map",
            "0:V:0",
            "-frames:v",
            "1",
            "-vf",
            &format!("scale={W}:{H}:flags=fast_bilinear"),
            "-pix_fmt",
            "rgb24",
            "-f",
            "rawvideo",
            "-",
        ])
        .output()
        .ok()?;
    if !out.status.success() || out.stdout.len() < W * H * 3 {
        return None;
    }
    let px = &out.stdout[..W * H * 3];
    // Weight face ROI (26% box around eye point) at 65% and global frame at 35%
    let cx = (eye_x.clamp(0.15, 0.85) * W as f64) as isize;
    let cy = (eye_y.clamp(0.15, 0.75) * H as f64) as isize;
    let rx = (W as f64 * 0.14) as isize;
    let ry = (H as f64 * 0.18) as isize;

    let (mut wr, mut wg, mut wb, mut wl, mut wl2, mut wsum) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for y in 0..H {
        for x in 0..W {
            let i = (y * W + x) * 3;
            let r = px[i] as f64 / 255.0;
            let g = px[i + 1] as f64 / 255.0;
            let b = px[i + 2] as f64 / 255.0;
            let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            let in_face = (x as isize - cx).abs() <= rx && (y as isize - cy).abs() <= ry;
            let w = if in_face { 4.5 } else { 1.0 };
            wr += r * w;
            wg += g * w;
            wb += b * w;
            wl += luma * w;
            wl2 += luma * luma * w;
            wsum += w;
        }
    }
    if wsum <= 0.0 {
        return None;
    }
    let luma_mean = wl / wsum;
    let luma_var = (wl2 / wsum - luma_mean * luma_mean).max(0.0);
    Some(FrameStats {
        r_mean: wr / wsum,
        g_mean: wg / wsum,
        b_mean: wb / wsum,
        luma_mean,
        luma_std: luma_var.sqrt(),
    })
}

fn avg_stats(samples: &[FrameStats]) -> Option<FrameStats> {
    if samples.is_empty() {
        return None;
    }
    let n = samples.len() as f64;
    Some(FrameStats {
        r_mean: samples.iter().map(|s| s.r_mean).sum::<f64>() / n,
        g_mean: samples.iter().map(|s| s.g_mean).sum::<f64>() / n,
        b_mean: samples.iter().map(|s| s.b_mean).sum::<f64>() / n,
        luma_mean: samples.iter().map(|s| s.luma_mean).sum::<f64>() / n,
        luma_std: samples.iter().map(|s| s.luma_std).sum::<f64>() / n,
    })
}

/// Compute a subtle, clamped FFmpeg `eq` + `colorbalance` filter matching `angle` to `main`.
pub fn match_camera(main: &Clip, angle: &Clip) -> Option<String> {
    let overlap_start = 0.0f64.max(-angle.sync_offset);
    let overlap_end = main
        .duration
        .min(angle.duration - angle.sync_offset);
    let span = overlap_end - overlap_start;
    if span < 1.0 {
        return None;
    }
    let mut main_samples = Vec::new();
    let mut angle_samples = Vec::new();
    for frac in [0.20, 0.50, 0.80] {
        let tm = overlap_start + span * frac;
        let ta = tm + angle.sync_offset;
        if let (Some(sm), Some(sa)) = (
            sample_rgb_stats(Path::new(&main.path), tm, main.eye_x, main.eye_y),
            sample_rgb_stats(Path::new(&angle.path), ta, angle.eye_x, angle.eye_y),
        ) {
            main_samples.push(sm);
            angle_samples.push(sa);
        }
    }
    let m = avg_stats(&main_samples)?;
    let a = avg_stats(&angle_samples)?;

    // Clamped subtle adjustments so skin tones never blow out
    let brightness = (m.luma_mean - a.luma_mean).clamp(-0.08, 0.08);
    let contrast = if a.luma_std > 0.04 {
        (m.luma_std / a.luma_std).clamp(0.88, 1.15)
    } else {
        1.0
    };
    let dr = (m.r_mean - a.r_mean - brightness).clamp(-0.08, 0.08);
    let dg = (m.g_mean - a.g_mean - brightness).clamp(-0.06, 0.06);
    let db = (m.b_mean - a.b_mean - brightness).clamp(-0.08, 0.08);

    if brightness.abs() < 0.012
        && (contrast - 1.0).abs() < 0.025
        && dr.abs() < 0.015
        && dg.abs() < 0.015
        && db.abs() < 0.015
    {
        return None;
    }
    Some(format!(
        "eq=brightness={brightness:.3}:contrast={contrast:.3},colorbalance=rm={dr:.3}:gm={dg:.3}:bm={db:.3}"
    ))
}

/// Populate `project.story.color_filters` for any synced secondary camera clips.
pub fn match_project_cameras(project: &mut Project) {
    let mains: Vec<Clip> = project
        .clips
        .iter()
        .filter(|c| c.role == "main")
        .cloned()
        .collect();
    let angles: Vec<Clip> = project
        .clips
        .iter()
        .filter(|c| c.role == "angle" && c.sync_of >= 0)
        .cloned()
        .collect();
    for angle in angles {
        if project.story.color_filters.contains_key(&angle.id) {
            continue;
        }
        if let Some(main) = mains.iter().find(|m| m.id as i64 == angle.sync_of) {
            if let Some(filter) = match_camera(main, &angle) {
                eprintln!("[color] Matched Cam B ({}) -> {}", angle.name, filter);
                project.story.color_filters.insert(angle.id, filter);
            }
        }
    }
}
