//! Low-resolution differences provide interaction evidence, never a semantic
//! assertion that a product worked. Keep only normalized locations and times.
use crate::{edl::Project, events};
use std::{
    io::Read,
    process::{Command, Stdio},
};

const W: usize = 80;
const H: usize = 46;
fn delta_region(a: &[u8], b: &[u8]) -> (bool, Option<[f64; 2]>, Option<[f64; 4]>) {
    let (mut n, mut x, mut y) = (0, 0, 0);
    let (mut left, mut top, mut right, mut bottom) = (W, H, 0, 0);
    for (i, (v, u)) in a.iter().zip(b).enumerate() {
        if v.abs_diff(*u) <= 30 {
            continue;
        }
        let (px, py) = (i % W, i / W);
        n += 1;
        x += px;
        y += py;
        left = left.min(px);
        top = top.min(py);
        right = right.max(px);
        bottom = bottom.max(py);
    }
    let localized = (4..=450).contains(&n) && right - left < W / 2 && bottom - top < H / 2;
    let region = if n >= 4 && right >= left && bottom >= top {
        let bw = (right - left + 1) as f64 / W as f64;
        let bh = (bottom - top + 1) as f64 / H as f64;
        let cx = (x as f64 / n as f64 + 0.5) / W as f64;
        let cy = (y as f64 / n as f64 + 0.5) / H as f64;
        Some([cx, cy, bw, bh])
    } else {
        None
    };
    (
        n > W * H / 18,
        localized.then(|| {
            [
                (x as f64 / n as f64 + 0.5) / W as f64,
                (y as f64 / n as f64 + 0.5) / H as f64,
            ]
        }),
        region,
    )
}

#[cfg(test)]
fn delta(a: &[u8], b: &[u8]) -> (bool, Option<[f64; 2]>) {
    let (big, pt, _) = delta_region(a, b);
    (big, pt)
}

// A branch from a pre-analysis version can reuse a newer sibling's
// measurements. Never borrow decisions, transcript, masks or user settings.
fn previous(p: &Project, id: usize) -> Option<(Vec<f64>, Vec<[f64; 3]>)> {
    let source = p.story.sources.get(&id)?;
    let key = id.to_string();
    p.saved_cuts.iter().rev().find_map(|snapshot| {
        let story = snapshot.get("story")?;
        if story.get("sources")?.get_str(&key)? != source {
            return None;
        }
        let changes = story.get("changes")?.get(&key)?;
        let points = story.get("activity")?.get(&key)?;
        Some((
            serde_json::from_str(&changes.to_compact_string()).ok()?,
            serde_json::from_str(&points.to_compact_string()).ok()?,
        ))
    })
}

pub fn index(p: &mut Project) -> Result<(), String> {
    if p.story.mode == "cleanup" && !p.story.screen.frame {
        return Ok(());
    }
    for c in p.clips.iter().filter(|c| c.role == "main") {
        if p.story.activity.contains_key(&c.id) && p.story.changes.contains_key(&c.id) {
            continue;
        }
        if let Some((changes, points)) = previous(p, c.id) {
            events::stage("Reusing screen analysis from a saved version");
            p.story.changes.insert(c.id, changes);
            p.story.activity.insert(c.id, points);
            continue;
        }
        // Sample on the GPU when the installed desktop can decode the
        // source. Download only selected frames and keep the same CPU scaler.
        let hardware = c.width >= 1920 && std::path::Path::new("/dev/dri/renderD128").exists();
        let result = if hardware {
            events::stage("Finding screen changes with VA-API");
            scan(c, true).or_else(|_| {
                events::stage("Switching to CPU screen analysis");
                scan(c, false)
            })?
        } else {
            events::stage("Finding interactions and screen changes");
            scan(c, false)?
        };
        p.story.changes.insert(c.id, result.0);
        p.story.activity.insert(c.id, result.1);
        p.story.regions.insert(c.id, result.2);
    }
    Ok(())
}

fn scan(c: &crate::edl::Clip, hardware: bool) -> Result<(Vec<f64>, Vec<[f64; 3]>, Vec<[f64; 5]>), String> {
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-nostdin", "-v", "error", "-threads", "4"]);
    let filter = if hardware {
        cmd.args([
            "-xerror",
            "-hwaccel",
            "vaapi",
            "-hwaccel_device",
            "/dev/dri/renderD128",
            "-hwaccel_output_format",
            "vaapi",
        ]);
        cmd.stderr(Stdio::null());
        "fps=2,hwdownload,format=nv12,scale=80:46:flags=fast_bilinear,format=gray"
    } else {
        "fps=2,scale=80:46:flags=fast_bilinear,format=gray"
    };
    let mut child = cmd
        .args([
            "-i", &c.path, "-map", "0:V:0", "-an", "-vf", filter, "-f", "rawvideo", "-",
        ])
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut pipe = child.stdout.take().unwrap();
    let (mut old, mut frame) = ([0u8; W * H], [0u8; W * H]);
    let (mut changes, mut activity, mut regions) = (vec![], vec![], vec![]);
    let mut i = 0;
    while pipe.read_exact(&mut frame).is_ok() {
        if i > 0 {
            let (big, point, region) = delta_region(&old, &frame);
            let t = i as f64 / 2.;
            if big {
                changes.push(t)
            }
            if let Some([x, y]) = point {
                activity.push([t, x, y])
            }
            if let Some([cx, cy, bw, bh]) = region {
                // Keep bounded UI changes (dialogs, panels, switches) for action+result framing
                if bw < 0.78 && bh < 0.78 {
                    regions.push([t, cx, cy, bw, bh]);
                }
            }
        }
        std::mem::swap(&mut old, &mut frame);
        i += 1;
        if i % 20 == 0 {
            events::emit(
                "analysis",
                "Analyzing video frames",
                i,
                ((c.duration * 2.).ceil() as usize).max(i),
            )
        }
    }
    drop(pipe);
    if !child.wait().map_err(|e| e.to_string())?.success() {
        return Err("Could not analyze the recording".into());
    }
    if hardware && i == 0 {
        return Err("No decoded samples".into());
    }
    Ok((changes, activity, regions))
}

#[test]
fn sibling_analysis_requires_matching_source() {
    let mut p = Project::default();
    p.story.sources.insert(0, "one".into());
    p.story.changes.insert(0, vec![1.]);
    p.story.activity.insert(0, vec![[2., 0.25, 0.5]]);
    p.change_cut(None).unwrap();
    p.story.activity.clear();
    p.story.changes.clear();
    assert_eq!(previous(&p, 0), Some((vec![1.], vec![[2., 0.25, 0.5]])));
    p.story.sources.insert(0, "two".into());
    assert!(previous(&p, 0).is_none());
}

#[test]
fn ignores_global_motion() {
    let a = [0; W * H];
    let mut b = a;
    assert_eq!(delta(&a, &b), (false, None));
    b[100..112].fill(255);
    assert!(delta(&a, &b).1.is_some());
    assert_eq!(delta(&a, &[255; W * H]), (true, None));
}

// Optional hosted second opinion. Numeric evidence only and a fixed
// vocabulary for the result. No free-form model output reaches the project.
pub fn review(p: &mut Project) -> Result<(), String> {
    use serde_json::json;
    events::stage("Grok 4.7 is checking cut timing and screen activity");
    let key = std::env::var("XAI_API_KEY")
        .ok()
        .filter(|k| !k.trim().is_empty() && !k.contains(['\r', '\n']))
        .ok_or("Grok review needs XAI_API_KEY. Turn off review to continue locally.")?;
    let shots: Vec<_> = p
        .timeline
        .iter()
        .take(80)
        .map(|s| {
            let count = p.story.changes.get(&s.video_clip_id).map_or(0, |v| {
                v.iter()
                    .filter(|&&t| t >= s.video_start && t < s.video_end)
                    .count()
            });
            json!([s.id, s.timeline_end - s.timeline_start, count])
        })
        .collect();
    let body = json!({"model":"grok-4.7","messages":[{"role":"system","content":"Review a product demo using [shot id, seconds, screen change count]. Reply with exactly one label: ok, slow_opening, too_fast, or little_evidence."},{"role":"user","content":json!({"seconds_target":p.story.limit,"shots":shots}).to_string()}]});
    let data = chat(&key, body)?;
    let note = match data["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or("")
        .trim()
    {
        "ok" => "No pacing concern flagged.",
        "slow_opening" => "Check how quickly the first action appears.",
        "too_fast" => "Check whether each step stays visible long enough.",
        "little_evidence" => "Check that the viewer can see the result.",
        _ => return Err("Invalid timing review".into()),
    };
    p.story.review_note(format!("Grok timing review · {note}"));
    Ok(())
}

#[allow(dead_code)]
pub fn classify(payload: &str) -> Result<String, String> {
    use serde_json::json;
    events::stage("Grok 4.7 is reading your request");
    let key = std::env::var("XAI_API_KEY")
        .ok()
        .filter(|k| !k.trim().is_empty() && !k.contains(['\r', '\n']))
        .ok_or("Grok needs XAI_API_KEY. Choose Local or Qwen4.")?;
    let body = json!({"model":"grok-4.7","messages":[{"role":"system","content":crate::ask::SYSTEM},{"role":"user","content":payload}]});
    let data = chat(&key, body)?;
    Ok(data["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or("")
        .to_string())
}

fn chat(key: &str, body: serde_json::Value) -> Result<serde_json::Value, String> {
    use serde_json::Value;
    use std::io::Write;
    let err = "Grok review failed. No cut saved. Retry or turn off review.";
    let mut child = Command::new("curl")
        .args([
            "-q",
            "-fsS",
            "--max-time",
            "45",
            "--max-filesize",
            "1048576",
            "-H",
            "Content-Type: application/json",
            "-H",
            "@-",
            "--data-binary",
            &body.to_string(),
            "https://api.x.ai/v1/chat/completions",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| err)?;
    writeln!(
        child.stdin.take().unwrap(),
        "Authorization: Bearer {}",
        key.trim()
    )
    .map_err(|_| err)?;
    let out = child.wait_with_output().map_err(|_| err)?;
    if !out.status.success() {
        return Err(err.into());
    }
    let data: Value = serde_json::from_slice(&out.stdout).map_err(|_| err)?;
    Ok(data)
}
