//! Screen edits are decisions on source ranges. Only numeric coordinates,
//! sample counts and range identities are stored. No recognized text.
use crate::{
    edl::{Clip, Line, Project},
    events,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::Write,
    process::{Command, Stdio},
};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Screen {
    pub frame: bool,
    pub studio: bool,
    pub redact: bool,
    pub waits: bool,
    pub fade: bool,
    pub dissolve: bool,
    pub black: bool,
    pub holds: BTreeMap<usize, String>,
    pub pointer: BTreeMap<usize, Vec<[f64; 3]>>,
    pub scans: BTreeMap<usize, Scan>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Scan {
    source: String,
    start: i64,
    end: i64,
    samples: usize,
    // source-space left, top, right, bottom in ten-thousandths
    pub boxes: Vec<[u32; 4]>,
}
pub fn pointer(p: &mut Project, file: &str) -> Result<(), String> {
    let id = p
        .clips
        .iter()
        .find(|c| c.role == "main")
        .ok_or("Missing main recording")?
        .id;
    let data = std::fs::read(file).map_err(|_| "Cannot read pointer track")?;
    let points: Vec<[f64; 3]> =
        serde_json::from_slice(&data).map_err(|_| "Expected [seconds, x, y] samples")?;
    if points.is_empty()
        || points.len() > 100000
        || points.windows(2).any(|s| s[1][0] <= s[0][0])
        || points.iter().any(|[t, x, y]| {
            *t < 0.
                || *t > p.clip_by_id(id).unwrap().duration
                || !(0.0..=1.).contains(x)
                || !(0.0..=1.).contains(y)
        })
    {
        return Err("Use increasing source seconds and normalized pointer positions.".into());
    }
    p.story.screen.pointer.insert(id, points);
    Ok(())
}
pub fn quiet(p: &Project, l: &Line, start: f64, end: f64) -> bool {
    let id = l.clip_id;
    p.story.screen.waits
        && p.story.mode != "cleanup"
        && end - start >= 2.5
        && !p.story.pinned.contains(&l.id)
        && !p.story.silent.contains(&id)
        && !p.story.untimed.contains(&id)
        && l.broll_beat_id < 0
        && p.stt_backend != "superwhisper"
        && p.silences_for(id)
            .iter()
            .any(|&(a, b)| a <= start + 0.18 && b >= end - 0.18)
        && p.story
            .changes
            .get(&id)
            .is_some_and(|v| !v.iter().any(|&t| t >= start && t <= end))
        && [&p.story.activity, &p.story.screen.pointer]
            .iter()
            .all(|map| {
                map.get(&id)
                    .is_none_or(|points| !points.iter().any(|[t, _, _]| *t >= start && *t <= end))
            })
}

fn focus(points: &[[f64; 3]], start: f64, end: f64) -> Option<(f64, f64)> {
    if end - start < 1.2 {
        return None;
    }
    let (mut n, mut x, mut y) = (0, 0., 0.);
    let mut first = 0.;
    let mut last = 0.;
    for &[t, a, b] in points {
        if t < start || t >= end {
            continue;
        }
        if n == 0 {
            (x, y) = (a, b);
            first = t
        }
        if (x - a).abs() > 0.22 || (y - b).abs() > 0.22 {
            return None;
        }
        x += 0.3 * (a - x);
        y += 0.3 * (b - y);
        last = t;
        n += 1;
    }
    (n >= 2 && last - first >= 0.35 && (0.06..=0.94).contains(&x) && (0.06..=0.94).contains(&y))
        .then_some((x.clamp(0.15, 0.85), y.clamp(0.15, 0.70)))
}
// A single stray activity sample need not veto an otherwise stable control.
// Keep explicit tracks strict and avoid zooming during page changes.
fn activity_focus(points: &[[f64; 3]], start: f64, end: f64) -> Option<(f64, f64)> {
    let local: Vec<_> = points
        .iter()
        .copied()
        .filter(|p| p[0] >= start && p[0] < end)
        .collect();
    if local.len() < 6 {
        return focus(&local, start, end);
    }
    let mut center = [0.; 2];
    for i in 0..2 {
        let mut axis: Vec<_> = local.iter().map(|p| p[i + 1]).collect();
        axis.sort_by(f64::total_cmp);
        center[i] = axis[axis.len() / 2];
    }
    let cluster: Vec<_> = local
        .iter()
        .copied()
        .filter(|p| (p[1] - center[0]).abs() < 0.11 && (p[2] - center[1]).abs() < 0.11)
        .collect();
    if cluster.len() * 5 < local.len() * 4 {
        return None;
    }
    focus(&cluster, start, end)
}
#[test]
fn require_dominant_activity() {
    let mut pts: Vec<_> = (0..6).map(|n| [n as f64, 0.8, 0.3]).collect();
    pts[0][1] = 0.1;
    assert!(activity_focus(&pts, 0., 6.).is_some());
    pts[1][1] = 0.1;
    assert!(activity_focus(&pts, 0., 6.).is_none());
}
// Frame action AND its bounded resulting UI together when possible;
// fall back to full screen only if the combined changed area exceeds 72% of the frame.
fn region_focus(regions: &[[f64; 5]], start: f64, end: f64) -> Option<(f64, f64, f64)> {
    if end - start < 1.2 {
        return None;
    }
    let local: Vec<[f64; 5]> = regions
        .iter()
        .copied()
        .filter(|r| r[0] >= start && r[0] < end)
        .collect();
    if local.len() < 2 {
        return None;
    }
    let mut min_x = 1.0f64;
    let mut min_y = 1.0f64;
    let mut max_x = 0.0f64;
    let mut max_y = 0.0f64;
    for &[_, cx, cy, bw, bh] in &local {
        min_x = min_x.min((cx - bw * 0.5).max(0.0));
        max_x = max_x.max((cx + bw * 0.5).min(1.0));
        min_y = min_y.min((cy - bh * 0.5).max(0.0));
        max_y = max_y.max((cy + bh * 0.5).min(1.0));
    }
    let span_w = max_x - min_x;
    let span_h = max_y - min_y;
    if span_w <= 0.01 || span_h <= 0.01 || span_w > 0.72 || span_h > 0.72 {
        return None;
    }
    let cx = ((min_x + max_x) * 0.5).clamp(0.15, 0.85);
    let cy = ((min_y + max_y) * 0.5).clamp(0.15, 0.70);
    // Tighter bounded actions get slightly closer framing (up to 1.28x); wider dialogs hold at 1.16x.
    let zoom = (0.85 / span_w.max(span_h).max(0.66)).clamp(1.16, 1.28);
    Some((cx, cy, zoom))
}

pub fn frame(p: &mut Project) {
    let screen = &p.story.screen;
    if !screen.frame && !screen.redact && p.story.vlm_focus.is_empty() {
        return;
    }
    for s in &mut p.timeline {
        s.zoom = 1.;
        let id = s.video_clip_id;
        if screen.redact || s.kind != "main" {
            continue;
        }
        // Vision director focus hints take priority when present on a shot.
        if let Some(&[vx, vy, vz]) = s
            .line_ids
            .iter()
            .find_map(|lid| p.story.vlm_focus.get(lid))
        {
            if vz > 1.01 {
                s.zoom = vz.clamp(1.0, 1.40);
                s.eye_x = vx.clamp(0.15, 0.85);
                s.eye_y = vy.clamp(0.15, 0.70);
                continue;
            }
        }
        if !screen.frame || s.line_ids.iter().any(|l| p.story.pinned.contains(l)) {
            continue;
        }
        let explicit = screen.pointer.get(&id);
        if let Some(pts) = explicit {
            if let Some((x, y)) = focus(pts, s.video_start, s.video_end) {
                s.zoom = 1.18;
                s.eye_x = x;
                s.eye_y = y;
            }
            continue;
        }
        // Prefer crisp 1.18x on stable localized controls; fall back to bounded action+result
        // region union (no longer vetoed by screen changes!) when dialogs/UI results expand.
        if let Some((x, y)) = p
            .story
            .activity
            .get(&id)
            .and_then(|pts| activity_focus(pts, s.video_start, s.video_end))
        {
            s.zoom = 1.18;
            s.eye_x = x;
            s.eye_y = y;
        } else if let Some((x, y, z)) = p
            .story
            .regions
            .get(&id)
            .and_then(|r| region_focus(r, s.video_start, s.video_end))
        {
            s.zoom = z;
            s.eye_x = x;
            s.eye_y = y;
        }
    }
}

fn sensitive(s: &str) -> bool {
    let s = s.to_ascii_lowercase();
    s.contains('@')
        || s.chars().filter(char::is_ascii_digit).count() >= 7
        || [
            "sk-",
            "ghp_",
            "github_pat_",
            "akia",
            "xoxb-",
            "bearer",
            "password",
            "api_key",
            "secret=",
        ]
        .iter()
        .any(|prefix| s.contains(prefix))
}
fn boxes(tsv: &str) -> Result<Vec<[u32; 4]>, String> {
    let mut size = None;
    let mut out = vec![];
    let mut protect_line = None;
    for row in tsv.lines().skip(1) {
        let c: Vec<_> = row.splitn(12, '\t').collect();
        if c.len() != 12 {
            continue;
        }
        let v = |i: usize| c[i].parse::<u32>().map_err(|_| "Invalid OCR geometry");
        let (x, y, w, h) = (v(6)?, v(7)?, v(8)?, v(9)?);
        if c[0] == "1" && w > 0 && h > 0 {
            size = Some((w, h));
            continue;
        }
        if c[0] != "5" {
            continue;
        }
        let line = &c[1..5];
        if !sensitive(c[11]) && protect_line.as_deref() != Some(line) {
            continue;
        }
        protect_line = Some(line.to_vec());
        let (width, height) = size.ok_or("Missing OCR dimensions")?;
        let norm = |v: u32, dim: u32| ((v as f64 / dim as f64 * 10000.).round() as u32).min(10000);
        let rect = [
            norm(x.saturating_sub(14), width),
            norm(y.saturating_sub(10), height),
            norm(x + w + 14, width),
            norm(y + h + 10, height),
        ];
        if rect[0] < rect[2] && rect[1] < rect[3] {
            out.push(rect)
        }
    }
    size.ok_or("OCR did not return page dimensions")?;
    Ok(out)
}
fn sample(c: &Clip, time: f64) -> Result<Vec<[u32; 4]>, String> {
    let err = "Screen scan failed. Check FFmpeg and local Tesseract, or turn off masking.";
    let image = Command::new("timeout")
        .args([
            "15",
            "ffmpeg",
            "-nostdin",
            "-v",
            "error",
            "-threads",
            "2",
            "-ss",
            &format!("{time:.4}"),
            "-i",
            &c.path,
            "-map",
            "0:V:0",
            "-frames:v",
            "1",
            "-vf",
            "scale=1600:-2",
            "-f",
            "image2pipe",
            "-vcodec",
            "png",
            "-",
        ])
        .output()
        .map_err(|_| err)?;
    if !image.status.success() || image.stdout.is_empty() {
        return Err(err.into());
    }
    let mut child = Command::new("timeout")
        .args(["15", "tesseract", "stdin", "stdout", "--psm", "11", "tsv"])
        .env("OMP_THREAD_LIMIT", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| err)?;
    let sent = child.stdin.take().unwrap().write_all(&image.stdout);
    let mut result = child.wait_with_output().map_err(|_| err)?;
    if sent.is_err() || !result.status.success() {
        return Err(err.into());
    }
    let parsed = boxes(std::str::from_utf8(&result.stdout).map_err(|_| err)?);
    result.stdout.fill(0);
    parsed
}
fn ranges(p: &Project) -> Result<BTreeMap<usize, Scan>, String> {
    let mut scans = BTreeMap::new();
    for s in &p.timeline {
        let duration = s.video_end - s.video_start;
        if duration <= 0. {
            return Err("Invalid shot duration".into());
        }
        scans.insert(
            s.id,
            Scan {
                source: p
                    .story
                    .sources
                    .get(&s.video_clip_id)
                    .ok_or("Missing scan source")?
                    .clone(),
                start: (s.video_start * 1000.).round() as i64,
                end: (s.video_end * 1000.).round() as i64,
                samples: ((duration * 1000.).round() / 2000.).ceil().clamp(1., 30.) as usize,
                boxes: vec![],
            },
        );
    }
    Ok(scans)
}
impl Scan {
    fn matches(&self, other: &Self) -> bool {
        self.source == other.source
            && self.start == other.start
            && self.end == other.end
            && self.samples == other.samples
            && self.boxes.len() <= 128
            && self
                .boxes
                .iter()
                .all(|&[x, y, r, b]| x < r && y < b && r <= 10000 && b <= 10000)
    }
}
pub fn verify(p: &Project) -> Result<(), String> {
    if p.story.screen.redact
        && ranges(p)?.iter().any(|(id, expected)| {
            !p.story
                .screen
                .scans
                .get(id)
                .is_some_and(|scan| scan.matches(expected))
        })
    {
        return Err("Screen scan is stale. Create a new masked cut before exporting.".into());
    }
    Ok(())
}

pub fn prepare(p: &mut Project) -> Result<(), String> {
    if p.story.screen.frame {
        let n = p.timeline.iter().filter(|s| s.zoom > 1.001).count();
        p.story.warnings.push(format!(
            "Auto frame · {n} of {} shots enlarged. Check the edges.",
            p.timeline.len()
        ));
    }
    if !p.story.screen.redact {
        p.story.screen.scans.clear();
        return Ok(());
    }
    let mut scans = ranges(p)?;
    let total: usize = scans.values().map(|v| v.samples).sum();
    let mut done = 0;
    let mut jobs = Vec::new();
    for s in &p.timeline {
        let scan = scans.get_mut(&s.id).unwrap();
        if let Some(old) = p.story.screen.scans.get(&s.id).filter(|v| v.matches(scan)) {
            *scan = old.clone();
            done += scan.samples;
            continue;
        }
        let clip = p.clip_by_id(s.video_clip_id).ok_or("Missing source")?.clone();
        for i in 0..scan.samples {
            let t = s.video_start
                + (s.video_end - s.video_start) * (i as f64 + 0.5) / scan.samples as f64;
            jobs.push((s.id, clip.clone(), t));
        }
    }
    if !jobs.is_empty() {
        use std::sync::{
            atomic::{AtomicUsize, Ordering},
            Arc, Mutex,
        };
        let queue = Arc::new(Mutex::new(jobs));
        let found: Arc<Mutex<Vec<(usize, Vec<[u32; 4]>)>>> = Arc::new(Mutex::new(Vec::new()));
        let err_slot: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        let progress = Arc::new(AtomicUsize::new(done));
        let workers = 4.min(queue.lock().unwrap().len());
        let mut handles = Vec::with_capacity(workers);
        for _ in 0..workers {
            let q = queue.clone();
            let f = found.clone();
            let e = err_slot.clone();
            let prog = progress.clone();
            handles.push(std::thread::spawn(move || loop {
                if e.lock().unwrap().is_some() {
                    break;
                }
                let next = q.lock().unwrap().pop();
                let Some((shot_id, clip, t)) = next else {
                    break;
                };
                match sample(&clip, t) {
                    Ok(rects) => {
                        let c = prog.fetch_add(1, Ordering::Relaxed) + 1;
                        events::emit("scan", "Checking screen samples", c, total);
                        if !rects.is_empty() {
                            f.lock().unwrap().push((shot_id, rects));
                        }
                    }
                    Err(err) => {
                        let mut eg = e.lock().unwrap();
                        if eg.is_none() {
                            *eg = Some(err);
                        }
                        break;
                    }
                }
            }));
        }
        for h in handles {
            let _ = h.join();
        }
        if let Some(err) = err_slot.lock().unwrap().take() {
            return Err(err);
        }
        for (shot_id, rects) in found.lock().unwrap().drain(..) {
            let scan = scans.get_mut(&shot_id).unwrap();
            for rect in rects {
                if !scan.boxes.contains(&rect) {
                    scan.boxes.push(rect);
                }
                if scan.boxes.len() > 128 {
                    return Err("Too many private regions. Remove the sensitive shot.".into());
                }
            }
        }
    }
    let count: usize = scans.values().map(|v| v.boxes.len()).sum();
    p.story.screen.scans = scans;
    p.story.warnings.push(format!("{count} masks across {total} samples. Check for missed text, audio and captions before exporting."));
    verify(p)
}
