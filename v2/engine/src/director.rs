use crate::edl::{DirectorNote, Line, Project, TimelineEntry};
use crate::json::{self, JsonValue};
use std::collections::HashSet;
use std::env;
use std::process::Command;

fn normalize_word(w: &str) -> String {
    w.chars()
        .filter(|c| c.is_alphanumeric() || *c == '\'')
        .collect::<String>()
        .to_lowercase()
}

fn word_set(text: &str) -> HashSet<String> {
    text.split_whitespace()
        .map(normalize_word)
        .filter(|s| !s.is_empty())
        .collect()
}

pub fn jaccard_similarity(a: &str, b: &str) -> f64 {
    let sa = word_set(a);
    let sb = word_set(b);
    if sa.is_empty() && sb.is_empty() {
        return 1.0;
    }
    if sa.is_empty() || sb.is_empty() {
        return 0.0;
    }
    let inter = sa.intersection(&sb).count() as f64;
    let union = sa.union(&sb).count() as f64;
    if union <= 0.0 {
        0.0
    } else {
        inter / union
    }
}

fn is_filler_token(norm: &str) -> bool {
    matches!(norm, "um" | "uh" | "er" | "ah" | "hmm" | "erm" | "uhh" | "umm")
}

fn count_fillers(line: &Line) -> usize {
    let mut count = 0usize;
    let mut prev = String::new();
    for w in &line.words {
        let n = normalize_word(&w.text);
        if is_filler_token(&n) || (n == "like" && prev == "like") || (!n.is_empty() && n == prev) {
            count += 1;
        }
        prev = n;
    }
    count
}

fn take_score(line: &Line, idx_in_group: usize) -> f64 {
    let mut score = line.energy_db; // higher (less negative) is better
    if line.delivery == "energetic" {
        score += 4.5;
    } else if line.delivery == "quiet" {
        score -= 3.0;
    }
    let fillers = count_fillers(line) as f64;
    score -= fillers * 2.5;
    // Slight preference for later takes when quality is close (people usually nail Take 2+)
    score += idx_in_group as f64 * 0.4;
    score
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

/// Optional cloud LLM director pass via xAI Grok when prompt is set and XAI_API_KEY exists.
fn try_llm_director_pass(project: &mut Project, notes: &mut Vec<DirectorNote>) {
    if project.prompt.trim().is_empty() || project.lines.is_empty() {
        return;
    }
    let api_key = match env::var("XAI_API_KEY") {
        Ok(k) if !k.trim().is_empty() => k.trim().to_string(),
        _ => return,
    };

    let lines_summary: Vec<JsonValue> = project
        .lines
        .iter()
        .map(|l| {
            JsonValue::Object(vec![
                ("id".into(), JsonValue::Number(l.id as f64)),
                ("text".into(), JsonValue::String(l.text.clone())),
                ("keep".into(), JsonValue::Bool(l.keep)),
                ("delivery".into(), JsonValue::String(l.delivery.clone())),
                ("take_group".into(), JsonValue::Number(l.take_group as f64)),
            ])
        })
        .collect();

    let sys = "You are a concise video director. Given transcript lines and a user prompt, return ONLY strict JSON: {\"decisions\":[{\"id\":0,\"keep\":true,\"beat\":\"Opening\"}],\"note\":\"One sentence editorial summary.\"}";
    let user_msg = format!(
        "Prompt: {}\nLines: {}",
        project.prompt,
        JsonValue::Array(lines_summary).to_compact_string()
    );

    let body = JsonValue::Object(vec![
        ("model".into(), JsonValue::String("grok-3-mini".into())),
        ("temperature".into(), JsonValue::Number(0.2)),
        (
            "messages".into(),
            JsonValue::Array(vec![
                JsonValue::Object(vec![
                    ("role".into(), JsonValue::String("system".into())),
                    ("content".into(), JsonValue::String(sys.into())),
                ]),
                JsonValue::Object(vec![
                    ("role".into(), JsonValue::String("user".into())),
                    ("content".into(), JsonValue::String(user_msg)),
                ]),
            ]),
        ),
    ])
    .to_compact_string();

    let out = match Command::new("curl")
        .args([
            "-sS",
            "--max-time",
            "20",
            "-X",
            "POST",
            "https://api.x.ai/v1/chat/completions",
            "-H",
            "Content-Type: application/json",
            "-H",
            &format!("Authorization: Bearer {}", api_key),
            "-d",
            &body,
        ])
        .output()
    {
        Ok(o) if o.status.success() => o,
        _ => return,
    };

    let stdout = String::from_utf8_lossy(&out.stdout);
    let resp = match json::parse(&stdout) {
        Ok(v) => v,
        Err(_) => return,
    };
    let content = resp
        .get_array("choices")
        .and_then(|c| c.first())
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get_str("content"))
        .unwrap_or("");

    // Strip optional markdown code fences
    let cleaned = content
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();

    let parsed = match json::parse(cleaned) {
        Ok(v) => v,
        Err(_) => return,
    };

    if let Some(decs) = parsed.get_array("decisions") {
        let mut kept_any = false;
        for d in decs {
            if let Some(id) = d.get_usize("id") {
                if let Some(line) = project.lines.iter_mut().find(|l| l.id == id) {
                    if let Some(k) = d.get_bool("keep") {
                        line.keep = k;
                        if k {
                            kept_any = true;
                        }
                    }
                    if let Some(b) = d.get_str("beat") {
                        if !b.trim().is_empty() {
                            line.beat = b.trim().to_string();
                        }
                    }
                }
            }
        }
        // Guard: never allow LLM to drop every single line
        if !kept_any && !project.lines.is_empty() {
            project.lines[0].keep = true;
        }
    }

    if let Some(note_text) = parsed.get_str("note") {
        if !note_text.trim().is_empty() {
            notes.push(DirectorNote {
                id: notes.len(),
                kind: "director".to_string(),
                line_id: -1,
                text: note_text.trim().to_string(),
            });
        }
    }
}

/// Run the full Editorial Brain + Cinematographer pass on `project`.
pub fn direct_project(project: &mut Project) -> Result<(), String> {
    let pacing = project.dials.pacing.clamp(0.0, 1.0);
    let visual_energy = project.dials.visual_energy.clamp(0.0, 1.0);

    let mut notes: Vec<DirectorNote> = Vec::new();

    // 1. Reset take metadata and group repeated takes (Jaccard >= 0.65)
    for line in &mut project.lines {
        line.take_group = 0;
        line.take_index = 1;
        line.take_count = 1;
        line.keep = true;
        line.camera_clip_id = line.clip_id;
        line.broll_beat_id = -1;
    }

    let n = project.lines.len();
    let mut visited = vec![false; n];
    let mut next_group = 1i64;

    for i in 0..n {
        if visited[i] {
            continue;
        }
        let mut group = vec![i];
        visited[i] = true;

        // Look ahead for repeated takes (within a reasonable window of 6 lines)
        for j in (i + 1)..n.min(i + 7) {
            if visited[j] {
                continue;
            }
            if project.lines[j].clip_id == project.lines[i].clip_id
                && jaccard_similarity(&project.lines[i].text, &project.lines[j].text) >= 0.65
            {
                group.push(j);
                visited[j] = true;
            }
        }

        if group.len() > 1 {
            let group_id = next_group;
            next_group += 1;
            let count = group.len() as i64;

            let mut best_pos = 0usize;
            let mut best_score = f64::NEG_INFINITY;
            for (pos, &idx) in group.iter().enumerate() {
                let sc = take_score(&project.lines[idx], pos);
                if sc > best_score {
                    best_score = sc;
                    best_pos = pos;
                }
            }

            let best_idx = group[best_pos];
            for (pos, &idx) in group.iter().enumerate() {
                let l = &mut project.lines[idx];
                l.take_group = group_id;
                l.take_index = (pos + 1) as i64;
                l.take_count = count;
                l.keep = pos == best_pos;
            }

            let best_line = &project.lines[best_idx];
            let reason = if best_line.delivery == "energetic" {
                "higher vocal energy, cleaner delivery"
            } else if count_fillers(best_line) == 0 {
                "cleanest delivery, zero fillers"
            } else {
                "strongest overall delivery"
            };
            notes.push(DirectorNote {
                id: notes.len(),
                kind: "retake".to_string(),
                line_id: best_line.id as i64,
                text: format!(
                    "Picked Take {} of {} ({}).",
                    best_pos + 1,
                    count,
                    reason
                ),
            });
        }
    }

    // 2. Mark filler words according to `pacing` (> 0.4 cuts fillers)
    let cut_fillers = pacing > 0.4;
    let mut total_fillers_cut = 0usize;
    for line in &mut project.lines {
        let mut prev_norm = String::new();
        for w in &mut line.words {
            let norm = normalize_word(&w.text);
            let is_filler = is_filler_token(&norm)
                || (norm == "like" && prev_norm == "like")
                || (!norm.is_empty() && norm == prev_norm);
            w.cut = cut_fillers && is_filler;
            if w.cut && line.keep {
                total_fillers_cut += 1;
            }
            prev_norm = norm;
        }
    }

    // 3. Optional cloud LLM director pass when prompt is present and XAI_API_KEY is set
    try_llm_director_pass(project, &mut notes);

    // 4. Assign narrative beat labels where empty
    let kept_indices: Vec<usize> = project
        .lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.keep)
        .map(|(i, _)| i)
        .collect();
    let kept_count = kept_indices.len();

    for (k_pos, &idx) in kept_indices.iter().enumerate() {
        if project.lines[idx].beat.is_empty() {
            let beat = if k_pos == 0 {
                "Opening"
            } else if k_pos + 1 == kept_count && kept_count > 1 {
                "Closing"
            } else if k_pos % 3 == 1 {
                "Core Point"
            } else {
                "Detail"
            };
            project.lines[idx].beat = beat.to_string();
        }
    }

    // 5. Cinematographer Pass: build timeline with asymmetric breath padding,
    //    2-cam cutting (0.35s L-cuts + 3.5s min hold), B-roll (sharpest beats, 0.25s J/L-cut),
    //    and single-cam jump-cut zoom (1.0..1.12).
    let pre_pad = lerp(0.18, 0.05, pacing);
    let post_pad = lerp(0.28, 0.08, pacing);

    // Prepare sorted B-roll beats (highest sharpness first)
    let mut sorted_broll = project.broll_beats.clone();
    sorted_broll.sort_by(|a, b| {
        b.sharpness
            .partial_cmp(&a.sharpness)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut broll_cursor = 0usize;

    // B-roll cadence: every 2..5 interior lines based on visual_energy
    let broll_interval = ((5.0 - 3.0 * visual_energy).round() as usize).max(2);
    let max_hold_secs = lerp(9.0, 4.0, visual_energy);

    let mut timeline: Vec<TimelineEntry> = Vec::with_capacity(kept_count);
    let mut timeline_cursor = 0.0f64;
    let mut last_cam_switch_t = -10.0f64; // allow first cut after 3.5s
    let mut on_angle_cam = false;
    let mut last_zoom = 1.0f64;
    let mut prev_line_idx: Option<usize> = None;
    let mut prev_beat = String::new();
    let mut angle_cuts = 0usize;
    let mut broll_cuts = 0usize;
    let mut longest_static = 0.0f64;
    let mut current_static = 0.0f64;

    for (k_pos, &line_idx) in kept_indices.iter().enumerate() {
        let clip_id = project.lines[line_idx].clip_id;
        let clip_dur = project
            .clip_by_id(clip_id)
            .map(|c| c.duration)
            .unwrap_or(project.lines[line_idx].end + 1.0);

        let src_start = (project.lines[line_idx].start - pre_pad).max(0.0);
        let src_end = (project.lines[line_idx].end + post_pad).min(clip_dur);
        let seg_dur = (src_end - src_start).max(0.2);

        let is_jump_cut = if let Some(pidx) = prev_line_idx {
            pidx + 1 != line_idx
                || (project.lines[line_idx].start - project.lines[pidx].end) > 0.6
        } else {
            false
        };
        let is_new_beat = !prev_beat.is_empty() && project.lines[line_idx].beat != prev_beat;
        let is_energetic = project.lines[line_idx].delivery == "energetic";

        // Find a synced second camera for this main clip
        let synced_angle = project
            .clips
            .iter()
            .find(|c| c.role == "angle" && c.sync_of == clip_id as i64)
            .cloned();

        let is_interior = k_pos > 0 && k_pos + 1 < kept_count;
        let want_broll = is_interior
            && visual_energy > 0.15
            && !sorted_broll.is_empty()
            && (k_pos % broll_interval == 1 || (broll_interval == 2 && k_pos % 2 == 1));

        let mut video_clip_id = clip_id;
        let mut video_start = src_start;
        let mut video_end = src_end;
        let mut kind = "main".to_string();
        let mut lcut = 0.0f64;
        let mut zoom = 1.0f64;

        if want_broll {
            let beat = &sorted_broll[broll_cursor % sorted_broll.len()];
            broll_cursor += 1;
            let bclip_dur = project
                .clip_by_id(beat.clip_id)
                .map(|c| c.duration)
                .unwrap_or(beat.end);
            let b_start = beat.start.max(0.0);
            let b_end = (b_start + seg_dur).min(beat.end.max(b_start + 0.5)).min(bclip_dur);

            video_clip_id = beat.clip_id;
            video_start = b_start;
            video_end = b_end;
            kind = "broll".to_string();
            lcut = 0.25;
            project.lines[line_idx].broll_beat_id = beat.id as i64;
            broll_cuts += 1;
            current_static = 0.0;
        } else if let Some(ref angle) = synced_angle {
            let held_secs = timeline_cursor - last_cam_switch_t;
            let want_switch = k_pos > 0
                && held_secs >= 3.5
                && (is_jump_cut
                    || is_new_beat
                    || (is_energetic && visual_energy >= 0.4)
                    || held_secs >= max_hold_secs);

            if want_switch {
                on_angle_cam = !on_angle_cam;
                last_cam_switch_t = timeline_cursor;
                current_static = 0.0;
            } else {
                current_static += seg_dur;
            }

            if on_angle_cam {
                let a_start = (src_start + angle.sync_offset).clamp(0.0, (angle.duration - 0.2).max(0.0));
                let a_end = (a_start + seg_dur).min(angle.duration);
                if a_end - a_start >= 0.2 {
                    video_clip_id = angle.id;
                    video_start = a_start;
                    video_end = a_end;
                    kind = "angle".to_string();
                    lcut = 0.35;
                    project.lines[line_idx].camera_clip_id = angle.id;
                    angle_cuts += 1;
                }
            }
        } else {
            // Single-camera: subtle punch-in zoom on jump cuts scaled by visual_energy
            if is_jump_cut && visual_energy > 0.1 {
                let punch = (1.0 + 0.12 * visual_energy).min(1.12);
                zoom = if (last_zoom - 1.0).abs() < 0.01 {
                    punch
                } else {
                    1.0
                };
                last_zoom = zoom;
                current_static = 0.0;
            } else {
                zoom = last_zoom;
                current_static += seg_dur;
            }
        }

        if current_static > longest_static {
            longest_static = current_static;
        }

        let t_start = timeline_cursor;
        let t_end = timeline_cursor + seg_dur;
        timeline_cursor = t_end;

        timeline.push(TimelineEntry {
            id: timeline.len(),
            line_id: project.lines[line_idx].id,
            source_clip_id: clip_id,
            audio_clip_id: clip_id,
            source_start: src_start,
            source_end: src_end,
            video_clip_id,
            video_start,
            video_end,
            kind,
            lcut,
            zoom,
            timeline_start: t_start,
            timeline_end: t_end,
            label: project.lines[line_idx].text.clone(),
        });

        prev_beat = project.lines[line_idx].beat.clone();
        prev_line_idx = Some(line_idx);
    }

    // 6. Add editorial summary notes
    if total_fillers_cut > 0 {
        notes.push(DirectorNote {
            id: notes.len(),
            kind: "pacing".to_string(),
            line_id: -1,
            text: format!(
                "Flagged {} filler word(s) at pacing {:.2} (breath pads {:.0}ms/{:.0}ms).",
                total_fillers_cut,
                pacing,
                pre_pad * 1000.0,
                post_pad * 1000.0
            ),
        });
    }

    if angle_cuts > 0 || broll_cuts > 0 {
        notes.push(DirectorNote {
            id: notes.len(),
            kind: "cinematography".to_string(),
            line_id: -1,
            text: format!(
                "Visual mix: {} 2-cam angle cut(s) with 0.35s L-cuts and {} B-roll cutaway(s) with 0.25s J/L-cuts.",
                angle_cuts, broll_cuts
            ),
        });
    } else if longest_static > 12.0 {
        notes.push(DirectorNote {
            id: notes.len(),
            kind: "pacing".to_string(),
            line_id: -1,
            text: format!(
                "Longest static single-cam stretch is {:.1}s — add B-roll or raise visual energy for more movement.",
                longest_static
            ),
        });
    }

    project.timeline = timeline;
    project.notes = notes;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edl::{BrollBeat, Clip, Word};

    fn make_line(id: usize, start: f64, end: f64, text: &str, energy_db: f64, delivery: &str) -> Line {
        let toks: Vec<&str> = text.split_whitespace().collect();
        let step = (end - start) / toks.len().max(1) as f64;
        let words = toks
            .iter()
            .enumerate()
            .map(|(i, w)| Word {
                text: (*w).to_string(),
                start: start + i as f64 * step,
                end: start + (i + 1) as f64 * step,
                cut: false,
            })
            .collect();
        Line {
            id,
            beat: String::new(),
            clip_id: 0,
            start,
            end,
            text: text.to_string(),
            keep: true,
            take_group: 0,
            take_index: 1,
            take_count: 1,
            energy_db,
            wpm: 150.0,
            delivery: delivery.to_string(),
            camera_clip_id: 0,
            broll_beat_id: -1,
            words,
        }
    }

    #[test]
    fn take_grouping_and_2cam_jlcut_timeline() {
        let mut p = Project::default();
        p.dials.pacing = 0.7;
        p.dials.visual_energy = 0.8;

        p.clips.push(Clip {
            id: 0,
            path: "/tmp/cam_a.mp4".into(),
            name: "cam_a.mp4".into(),
            role: "main".into(),
            duration: 40.0,
            width: 1920,
            height: 1080,
            fps: 30.0,
            sync_of: -1,
            sync_offset: 0.0,
            rms_db: -18.0,
            waveform: vec![],
        });
        p.clips.push(Clip {
            id: 1,
            path: "/tmp/cam_b.mp4".into(),
            name: "cam_b.mp4".into(),
            role: "angle".into(),
            duration: 40.0,
            width: 1920,
            height: 1080,
            fps: 30.0,
            sync_of: 0,
            sync_offset: 1.0,
            rms_db: -19.0,
            waveform: vec![],
        });
        p.clips.push(Clip {
            id: 2,
            path: "/tmp/broll.mp4".into(),
            name: "broll.mp4".into(),
            role: "broll".into(),
            duration: 12.0,
            width: 1920,
            height: 1080,
            fps: 30.0,
            sync_of: -1,
            sync_offset: 0.0,
            rms_db: -30.0,
            waveform: vec![],
        });
        p.broll_beats.push(BrollBeat {
            id: 0,
            clip_id: 2,
            start: 1.0,
            end: 4.5,
            sharpness: 150.0,
            thumb: "/tmp/broll_0.jpg".into(),
        });

        // Two takes of opening line (Take 2 is energetic and has no "um"), plus 3 more lines
        p.lines = vec![
            make_line(0, 0.5, 4.5, "Um here is the new version we shipped today", -20.0, ""),
            make_line(1, 5.0, 9.2, "Here is the new version we shipped today!", -15.5, "energetic"),
            make_line(2, 10.0, 14.5, "It renders locally on Intel Arc hardware.", -17.0, ""),
            make_line(3, 15.5, 20.0, "And the audio mix fills every cut with room tone.", -16.0, "energetic"),
            make_line(4, 21.0, 25.0, "Thanks for watching this quick demo.", -18.0, ""),
        ];

        direct_project(&mut p).unwrap();

        // Take 2 should win over Take 1
        assert_eq!(p.lines[0].take_group, 1);
        assert_eq!(p.lines[1].take_group, 1);
        assert!(!p.lines[0].keep);
        assert!(p.lines[1].keep);
        assert!(p.notes.iter().any(|n| n.kind == "retake" && n.line_id == 1));

        // 4 kept lines -> 4 timeline segments
        assert_eq!(p.timeline.len(), 4);
        // First and last lines must NOT be B-roll
        assert_ne!(p.timeline[0].kind, "broll");
        assert_ne!(p.timeline[3].kind, "broll");

        // Interior lines should include B-roll (0.25s lcut) and/or 2-cam angle (0.35s lcut)
        let has_broll = p.timeline.iter().any(|t| t.kind == "broll" && (t.lcut - 0.25).abs() < 1e-6);
        let has_angle = p.timeline.iter().any(|t| t.kind == "angle" && (t.lcut - 0.35).abs() < 1e-6);
        assert!(has_broll, "expected sharpest B-roll beat on interior line");
        assert!(has_angle, "expected 2-cam angle switch with 0.35s L-cut");
    }
}
