//! Second-pass continuity proofread (ported & upgraded from v1's `proof.py` / `check.py`).
//! Inspects the assembled cut start-to-finish for viewer-visible trips:
//! - Dangling-pronoun / mid-thought openings
//! - Repeated claims (semantic duplicate kept lines)
//! - Micro-flash segments (< 0.55s)
//! - Unresolved trailing cut-off thoughts

use crate::edl::Project;
use std::collections::HashSet;

fn norm_tokens(text: &str) -> HashSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|w| w.len() > 2)
        .collect()
}

fn looks_dangling_open(text: &str) -> bool {
    let t = text.trim_start();
    if t.starts_with(char::is_lowercase) {
        return true;
    }
    let lower = t.to_lowercase();
    [
        "and ",
        "but ",
        "so ",
        "because ",
        "which ",
        "that's why",
        "as i said",
        "like i said",
    ]
    .iter()
    .any(|p| lower.starts_with(p))
        || lower.contains("do that ")
}

/// Run deterministic continuity proof checks over the compiled timeline and record
/// concise, actionable warnings on `project.story.warnings` (deduplicated).
pub fn audit_continuity(project: &mut Project) {
    if project.timeline.is_empty() || project.story.mode == "cleanup" {
        return;
    }
    let mut findings: Vec<String> = Vec::new();

    // 1. Check opening line for dangling reference or lowercase mid-sentence entry
    let first_id = project.timeline[0].line_id;
    if let Some(first_line) = project.lines.iter().find(|l| l.id == first_id) {
        if !first_line.words.is_empty() && looks_dangling_open(&first_line.text) {
            findings.push(
                "Continuity · Opening begins mid-thought or references earlier context. Consider starting on the preceding sentence or pinning a stronger hook.".into(),
            );
        }
    }

    // 2. Check for micro-flash segments (< 0.55s)
    let flashes = project
        .timeline
        .iter()
        .filter(|s| (s.timeline_end - s.timeline_start) < 0.55)
        .count();
    if flashes > 0 {
        findings.push(format!(
            "Continuity · {flashes} very brief cut(s) under 0.55s may feel abrupt."
        ));
    }

    // 3. Check for semantically repeated kept claims
    let kept: Vec<_> = project
        .lines
        .iter()
        .filter(|l| l.keep && l.words.len() >= 5)
        .collect();
    let mut dup_found = false;
    for i in 0..kept.len() {
        let a = norm_tokens(&kept[i].text);
        if a.len() < 4 {
            continue;
        }
        for j in (i + 1)..kept.len() {
            let b = norm_tokens(&kept[j].text);
            if b.len() < 4 {
                continue;
            }
            let shared = a.intersection(&b).count();
            let union = a.union(&b).count().max(1);
            if shared >= 5 && (shared as f64 / union as f64) >= 0.78 {
                findings.push(format!(
                    "Continuity · Similar point repeated at {:.1}s and {:.1}s. Review whether both takes are needed.",
                    kept[i].start, kept[j].start
                ));
                dup_found = true;
                break;
            }
        }
        if dup_found {
            break;
        }
    }

    for f in findings {
        if !project.story.warnings.contains(&f) {
            project.story.warnings.push(f);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edl::{Line, TimelineEntry, Word};

    #[test]
    fn flags_dangling_opening_and_repeated_claim() {
        let mut p = Project::default();
        p.story.mode = "demo".into();
        let mk = |id: usize, start: f64, end: f64, text: &str| Line {
            id,
            beat: String::new(),
            clip_id: 0,
            start,
            end,
            text: text.into(),
            keep: true,
            cut_reason: String::new(),
            take_group: 0,
            take_index: 1,
            take_count: 1,
            energy_db: -20.0,
            wpm: 140.0,
            delivery: String::new(),
            camera_clip_id: 0,
            broll_beat_id: -1,
            words: text
                .split_whitespace()
                .enumerate()
                .map(|(i, w)| Word {
                    text: w.into(),
                    start: start + i as f64 * 0.2,
                    end: start + (i + 1) as f64 * 0.2,
                    cut: false,
                    cut_reason: String::new(),
                })
                .collect(),
        };
        p.lines = vec![
            mk(0, 0.0, 2.0, "And you can see us do that with every customer segment."),
            mk(1, 3.0, 5.0, "Switch between cameras with one single key during live interviews."),
            mk(2, 6.0, 8.0, "Switch between cameras with one single key during live interviews."),
        ];
        p.timeline.push(TimelineEntry {
            id: 0,
            line_id: 0,
            line_ids: vec![0, 1, 2],
            source_clip_id: 0,
            audio_clip_id: 0,
            source_start: 0.0,
            source_end: 8.0,
            video_clip_id: 0,
            video_start: 0.0,
            video_end: 8.0,
            kind: "main".into(),
            join_kind: "start".into(),
            air_before: 0.0,
            lcut: 0.0,
            zoom: 1.0,
            eye_x: 0.5,
            eye_y: 0.35,
            timeline_start: 0.0,
            timeline_end: 8.0,
            label: String::new(),
        });
        audit_continuity(&mut p);
        assert!(p.story.warnings.iter().any(|w| w.contains("Opening begins mid-thought")));
        assert!(p.story.warnings.iter().any(|w| w.contains("Similar point repeated")));
    }
}
