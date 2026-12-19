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
        p.story.screen.holds.insert(p.timeline[i].id, name);
    }
    Ok(())
}
