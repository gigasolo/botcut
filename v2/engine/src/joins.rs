use crate::{edl::Project, events, transitions};
use sha2::{Digest, Sha256};
use std::{path::Path, process::Command};

pub fn transform(masks: &[[u32; 4]], zoom: f64, x: f64, y: f64) -> Vec<String> {
    let mut filters = Vec::new();
    for &[x, y, r, b] in masks {
        filters.push(format!(
            "drawbox=x=iw*{x}/10000:y=ih*{y}/10000:w=iw*{}/10000:h=ih*{}/10000:color=black:t=fill",
            r - x,
            b - y
        ));
    }
    if zoom > 1.001 {
        let inv = 1. - 1. / zoom;
        filters.push(format!(
            "crop=iw/{zoom:.4}:ih/{zoom:.4}:iw*{:.5}:ih*{:.5}",
            inv * x.clamp(0.15, 0.85),
            inv * y.clamp(0.15, 0.70)
        ));
    }
    filters
}

/// Smooth cubic ease-in / hold / ease-out animated zoom into `(x, y)` for studio feel.
/// Falls back to static `transform()` for short clips (<1.8s), masked clips, or non-zoomed shots.
pub fn transform_animated(
    masks: &[[u32; 4]],
    zoom: f64,
    x: f64,
    y: f64,
    dur: f64,
    out_w: u32,
    out_h: u32,
    animate: bool,
) -> Vec<String> {
    if !animate || zoom <= 1.001 || dur < 1.8 || !masks.is_empty() {
        return transform(masks, zoom, x, y);
    }
    let fx = x.clamp(0.15, 0.85);
    let fy = y.clamp(0.15, 0.70);
    let delta = (zoom - 1.0).clamp(0.02, 0.55);
    let ease = 0.42f64.min(dur * 0.25);
    // Smoothstep ease-in over first `ease` s, hold steady, smoothstep ease-out over last `ease` s.
    let z_expr = format!(
        "(1+{delta:.4}*(min(1\\,t/{ease:.3})*min(1\\,t/{ease:.3})*(3-2*min(1\\,t/{ease:.3})))*(min(1\\,({dur:.3}-t)/{ease:.3})*min(1\\,({dur:.3}-t)/{ease:.3})*(3-2*min(1\\,({dur:.3}-t)/{ease:.3}))))"
    );
    vec![
        format!(
            "scale={out_w}:{out_h}:force_original_aspect_ratio=decrease,pad={out_w}:{out_h}:(ow-iw)/2:(oh-ih)/2,setsar=1"
        ),
        format!(
            "scale=w='trunc({out_w}*{z_expr}/2)*2':h='trunc({out_h}*{z_expr}/2)*2':eval=frame:flags=bicubic"
        ),
        format!(
            "crop=w={out_w}:h={out_h}:x='(iw-{out_w})*{fx:.4}':y='(ih-{out_h})*{fy:.4}'"
        ),
    ]
}

pub fn live_clip_name(still_name: &str) -> String {
    still_name
        .strip_suffix(".jpg")
        .map(|s| format!("{s}-live.mp4"))
        .unwrap_or_else(|| format!("{still_name}.mp4"))
}
pub fn name(p: &Project, i: usize) -> Result<Option<String>, String> {
    if !p.story.screen.dissolve || i == 0 {
        return Ok(None);
    }
    let a = &p.timeline[i - 1];
    let b = &p.timeline[i];
    if !transitions::eligible(
        ((a.video_end - a.video_start) * 1000.).round() as u64,
        ((b.video_end - b.video_start) * 1000.).round() as u64,
    ) {
        return Ok(None);
    }
    let source = p
        .story
        .sources
        .get(&a.video_clip_id)
        .ok_or("Unknown outgoing footage")?;
    let key = format!(
        "join-1|{source}|{:.3}|{:.3}|{:.3}|{:.3}|{:.3}|{:?}|{}",
        a.video_start,
        a.video_end,
        a.zoom,
        a.eye_x,
        a.eye_y,
        p.story.screen.scans.get(&a.id),
        transitions::DISSOLVE_MS
    );
    Ok(Some(format!("join-{:x}.jpg", Sha256::digest(key))))
}
pub fn prepare(p: &mut Project, cache: &Path) -> Result<(), String> {
    p.story.screen.holds.clear();
    for i in 1..p.timeline.len() {
        let Some(name) = name(p, i)? else { continue };
        let prev = &p.timeline[i - 1];
        let path = cache.join(&name);
        if !path.is_file() {
            events::emit("joins", "Preparing dissolves", i - 1, p.timeline.len() - 1);
            let clip = p
                .clip_by_id(prev.video_clip_id)
                .ok_or("Missing outgoing source")?;
            let masks = if p.story.screen.redact {
                p.story
                    .screen
                    .scans
                    .get(&prev.id)
                    .ok_or("Missing outgoing masks")?
                    .boxes
                    .as_slice()
            } else {
                &[]
            };
            let mut filters = transform(masks, prev.zoom, prev.eye_x, prev.eye_y);
            // Retain only frames strictly before the reviewed out point.
            let start = (prev.video_end - 0.25).max(prev.video_start);
            filters.insert(0, format!("trim=end={:.6},reverse", prev.video_end - start));
            filters.push("scale='min(1920,iw)':-2".into());
            let result = Command::new("ffmpeg")
                .args([
                    "-v",
                    "error",
                    "-nostdin",
                    "-ss",
                    &format!("{start:.6}"),
                    "-t",
                    &format!("{:.6}", prev.video_end - start),
                    "-i",
                    &clip.path,
                    "-map",
                    "0:V:0",
                    "-vf",
                    &filters.join(","),
                    "-frames:v",
                    "1",
                    "-q:v",
                    "2",
                    "-vcodec",
                    "mjpeg",
                    "-f",
                    "image2pipe",
                    "-",
                ])
                .output()
                .map_err(|e| e.to_string())?;
            if !result.status.success() || result.stdout.is_empty() {
                return Err("Cannot prepare dissolve. Choose clean cuts.".into());
            }
            crate::storage::publish(&path, &result.stdout, false)?;
        }
        // Also prepare a tiny 150ms live-motion outgoing tail (strictly within the reviewed
        // outgoing range!) so exported dissolves blend live outgoing motion instead of a freeze.
        let live_path = cache.join(live_clip_name(&name));
        if !live_path.is_file() {
            let clip = p
                .clip_by_id(prev.video_clip_id)
                .ok_or("Missing outgoing source")?;
            let masks = if p.story.screen.redact {
                p.story
                    .screen
                    .scans
                    .get(&prev.id)
                    .ok_or("Missing outgoing masks")?
                    .boxes
                    .as_slice()
            } else {
                &[]
            };
            let d = (transitions::DISSOLVE_MS as f64 / 1000.0).min(prev.video_end - prev.video_start);
            let start = (prev.video_end - d).max(prev.video_start);
            let mut live_filters = transform(masks, prev.zoom, prev.eye_x, prev.eye_y);
            live_filters.push("scale='min(1920,iw)':-2".into());
            let tmp = tempfile::Builder::new()
                .suffix(".mp4")
                .tempfile_in(cache)
                .map_err(|e| e.to_string())?;
            let ok = Command::new("ffmpeg")
                .args([
                    "-y",
                    "-v",
                    "error",
                    "-nostdin",
                    "-ss",
                    &format!("{start:.6}"),
                    "-t",
                    &format!("{d:.6}"),
                    "-i",
                    &clip.path,
                    "-map",
                    "0:V:0",
                    "-an",
                    "-vf",
                    &live_filters.join(","),
                    "-c:v",
                    "libx264",
                    "-preset",
                    "ultrafast",
                    "-crf",
                    "17",
                    "-pix_fmt",
                    "yuv420p",
                ])
                .arg(tmp.path())
                .status()
                .is_ok_and(|s| s.success());
            if ok {
                let _ = tmp.persist_noclobber(&live_path);
            }
        }
        p.story.screen.holds.insert(p.timeline[i].id, name);
    }
    Ok(())
}
