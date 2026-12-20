use crate::edl::{DirectorNote, Line, Project, TimelineEntry};
use crate::json::{self, JsonValue};
use std::collections::HashSet;
use std::env;
use std::process::Command;

// ---------------------------------------------------------------------------
// Context-aware pause profiles (Light default, Tight optional)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
struct PauseProfile {
    mid_sentence_cut: f64,
    sentence_end_cut: f64,
    beat_break_cut: f64,
    always_cut: f64,
    min_savings: f64,
    min_cut_gap: f64,
    air_out: f64,
    air_in: f64,
}

fn pause_profile(edit_mode: &str) -> PauseProfile {
    if edit_mode == "tight" {
        PauseProfile {
            mid_sentence_cut: 0.40,
            sentence_end_cut: 0.55,
            beat_break_cut: 0.80,
            always_cut: 1.50,
            min_savings: 0.25,
            min_cut_gap: 1.50,
            air_out: 0.16,
            air_in: 0.12,
        }
    } else {
        // Light (default — minimal, broadcast-clean editing)
        PauseProfile {
            mid_sentence_cut: 0.60,
            sentence_end_cut: 0.85,
            beat_break_cut: 1.20,
            always_cut: 1.50,
            min_savings: 0.35,
            min_cut_gap: 2.50,
            air_out: 0.22,
            air_in: 0.18,
        }
    }
}

// ---------------------------------------------------------------------------
// Text normalization, closed-class fillers, and cut-offer generation
// ---------------------------------------------------------------------------

fn normalize_word(w: &str) -> String {
    w.chars()
        .filter(|c| c.is_alphanumeric() || *c == '\'')
        .collect::<String>()
        .to_lowercase()
}

fn word_vec(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(normalize_word)
        .filter(|s| !s.is_empty())
        .collect()
}

fn same_take(a: &str, b: &str) -> bool {
    // Compare core words (without vocal fillers), protecting numeric tokens,
    // negations, and parallel examples with distinct objects.
    let core = |t: &str| {
        word_vec(t)
            .into_iter()
            .filter(|w| !is_closed_filler(w))
            .collect::<Vec<_>>()
    };
    let x = core(a);
    let y = core(b);
    if x.len() < 4 || y.len() < 4 {
        return false;
    }
    if x == y {
        return true;
    }
    // Extract numeric tokens and negation polarity; any mismatch means distinct claims.
    let nums = |v: &[String]| -> Vec<String> {
        v.iter()
            .filter(|w| w.chars().any(|c| c.is_ascii_digit()))
            .cloned()
            .collect()
    };
    let has_neg = |v: &[String]| {
        v.iter().any(|w| {
            matches!(
                w.as_str(),
                "no" | "not" | "never" | "dont" | "don't" | "cant" | "can't" | "wont" | "won't" | "without" | "none"
            )
        })
    };
    if nums(&x) != nums(&y) || has_neg(&x) != has_neg(&y) {
        return false;
    }
    // Allow fuzzy retake match only when the opening 3-word prefix agrees AND
    // content-word Jaccard similarity >= 0.72 (catches minor flubs/restarts without
    // merging parallel examples like "my first computer / my first phone").
    let prefix_match = x.len() >= 3 && y.len() >= 3 && x[..3] == y[..3];
    if !prefix_match {
        return false;
    }
    let sx: HashSet<&str> = x.iter().map(String::as_str).collect();
    let sy: HashSet<&str> = y.iter().map(String::as_str).collect();
    let shared = sx.intersection(&sy).count();
    let union = sx.union(&sy).count().max(1);
    shared >= 4 && (shared as f64 / union as f64) >= 0.72
}

/// Closed-class vocal fillers only. Never "like", "so", "you know", or emphasis doubles.
fn is_closed_filler(norm: &str) -> bool {
    matches!(
        norm,
        "um" | "uh" | "er" | "ah" | "hmm" | "erm" | "uhh" | "umm" | "mm" | "hm"
    )
}

fn is_emphasis_repeat(norm: &str) -> bool {
    matches!(
        norm,
        "no" | "yes"
            | "very"
            | "really"
            | "so"
            | "more"
            | "much"
            | "never"
            | "always"
            | "wait"
            | "go"
    )
}

fn is_restart_cue_line(text: &str) -> bool {
    matches!(
        word_vec(text).join(" ").as_str(),
        "let me do that again"
            | "let me try that again"
            | "let me start over"
            | "start that again"
            | "sorry"
            | "take two"
            | "take three"
            | "i messed that up"
    )
}

fn is_filler_only_line(line: &Line) -> bool {
    let toks = word_vec(&line.text);
    !toks.is_empty() && toks.iter().all(|t| is_closed_filler(t))
}

fn ends_sentence(text: &str) -> bool {
    let t = text.trim_end();
    t.ends_with('.') || t.ends_with('!') || t.ends_with('?')
}

/// Check if timestamp `t` sits inside or adjacent to a detected silence interval.
/// When `silences` is empty (e.g. unit tests without audio), falls back to word-gap check.
fn has_silence_near(silences: &[(f64, f64)], t: f64, radius: f64) -> bool {
    if silences.is_empty() {
        return true;
    }
    silences.iter().any(|&(s, e)| {
        let overlap_start = s.max(t - radius);
        let overlap_end = e.min(t + radius);
        (overlap_end - overlap_start) >= 0.03 || (t >= s - 0.02 && t <= e + 0.02)
    })
}

/// Snap a cut edge into detected silence when possible so we never chop a plosive.
fn snap_cut_out(silences: &[(f64, f64)], speech_end: f64, desired_air: f64, max_end: f64) -> f64 {
    let target = (speech_end + desired_air).min(max_end);
    for &(s, e) in silences {
        if s >= speech_end - 0.05 && s <= target && e > speech_end + 0.02 {
            return target.min(e - 0.02);
        }
    }
    target
}

fn snap_cut_in(
    silences: &[(f64, f64)],
    speech_start: f64,
    desired_air: f64,
    min_start: f64,
) -> f64 {
    let target = (speech_start - desired_air).max(min_start);
    for &(s, e) in silences.iter().rev() {
        if e <= speech_start + 0.05 && e >= target && s < speech_start - 0.02 {
            return target.max(s + 0.02);
        }
    }
    target
}

#[derive(Debug, Clone)]
struct CutOffer {
    word_indices: Vec<usize>,
    reason: String, // "filler" | "restart"
    label: String,
}

/// Engine proposes acoustically isolated filler and stumbled-restart cut offers for a line.
/// Requirements:
/// - Closed filler class or immediate 1-3 word repeated prefix (excluding emphasis doubles).
/// - Removes >= 150ms.
/// - Leaves >= 40ms air against neighboring kept word (or sits at line boundary).
/// - Both sides sit in detected non-speech (~80ms tolerance) when silence map is present.
fn propose_cut_offers(line: &Line, silences: &[(f64, f64)]) -> Vec<CutOffer> {
    let mut offers = Vec::new();
    let n = line.words.len();
    if n < 2 {
        return offers;
    }
    let norms: Vec<String> = line.words.iter().map(|w| normalize_word(&w.text)).collect();
    let mut used = vec![false; n];

    // 1. Immediate 1-3 word repeated prefix restarts ("so the — so the API")
    let mut i = 0usize;
    while i < n {
        let mut matched_len = 0usize;
        for plen in (1..=3).rev() {
            if i + 2 * plen <= n {
                let mut same = true;
                for k in 0..plen {
                    if norms[i + k].is_empty() || norms[i + k] != norms[i + plen + k] {
                        same = false;
                        break;
                    }
                }
                if same {
                    // Reject emphasis doubles like "no, no" or "very, very"
                    if plen == 1 && is_emphasis_repeat(&norms[i]) {
                        continue;
                    }
                    matched_len = plen;
                    break;
                }
            }
        }
        if matched_len > 0 {
            let indices: Vec<usize> = (i..i + matched_len).collect();
            if is_offer_acoustically_safe(line, &indices, silences) {
                let label = indices
                    .iter()
                    .map(|&idx| line.words[idx].text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                for &idx in &indices {
                    used[idx] = true;
                }
                offers.push(CutOffer {
                    word_indices: indices,
                    reason: "restart".to_string(),
                    label,
                });
                i += matched_len * 2;
                continue;
            }
        }
        i += 1;
    }

    // 2. Closed-class vocal fillers
    for idx in 0..n {
        if used[idx] {
            continue;
        }
        if is_closed_filler(&norms[idx]) {
            let indices = vec![idx];
            if is_offer_acoustically_safe(line, &indices, silences) {
                used[idx] = true;
                offers.push(CutOffer {
                    word_indices: indices,
                    reason: "filler".to_string(),
                    label: line.words[idx].text.clone(),
                });
            }
        }
    }

    offers.sort_by_key(|o| o.word_indices[0]);
    offers
}

fn is_offer_acoustically_safe(line: &Line, indices: &[usize], silences: &[(f64, f64)]) -> bool {
    if indices.is_empty() || indices.len() >= line.words.len() {
        return false;
    }
    let first_idx = *indices.first().unwrap();
    let last_idx = *indices.last().unwrap();
    let w_start = line.words[first_idx].start;
    let w_end = line.words[last_idx].end;
    let dur = w_end - w_start;

    // Must remove at least ~150ms
    if dur < 0.15 {
        return false;
    }

    // Check air against neighboring words (~40ms)
    let left_ok = if first_idx == 0 {
        true
    } else {
        (w_start - line.words[first_idx - 1].end) >= 0.04
    };
    let right_ok = if last_idx + 1 >= line.words.len() {
        true
    } else {
        (line.words[last_idx + 1].start - w_end) >= 0.04
    };

    if !left_ok || !right_ok {
        return false;
    }

    // Check detected non-speech on both sides (~80ms radius)
    let left_silent = first_idx == 0 || has_silence_near(silences, w_start, 0.08);
    let right_silent = last_idx + 1 >= line.words.len() || has_silence_near(silences, w_end, 0.08);

    left_silent && right_silent
}

// ---------------------------------------------------------------------------
// Deterministic Retake Selection (later complete clean take, no loudness bias)
// ---------------------------------------------------------------------------

fn count_line_fillers(line: &Line) -> usize {
    line.words
        .iter()
        .filter(|w| is_closed_filler(&normalize_word(&w.text)))
        .count()
}

fn deterministic_retakes(project: &mut Project) -> Vec<bool> {
    let n = project.lines.len();
    let mut is_in_retake_group = vec![false; n];

    for line in &mut project.lines {
        line.take_group = 0;
        line.take_index = 1;
        line.take_count = 1;
        line.keep = true;
        line.cut_reason.clear();
        line.camera_clip_id = line.clip_id;
        line.broll_beat_id = -1;
        for w in &mut line.words {
            w.cut = false;
            w.cut_reason.clear();
        }
    }

    // Drop pure filler-only lines or explicit restart-cue lines
    for line in &mut project.lines {
        if is_filler_only_line(line) {
            line.keep = false;
            line.cut_reason = "filler".to_string();
        } else if is_restart_cue_line(&line.text) && word_vec(&line.text).len() <= 8 {
            line.keep = false;
            line.cut_reason = "restart".to_string();
        }
    }

    let mut visited = vec![false; n];
    let editorial = matches!(project.story.mode.as_str(), "demo" | "update");
    let protected = |i: usize| {
        let l = &project.lines[i];
        project.story.pinned.contains(&l.id)
            || l.broll_beat_id >= 0
            || project
                .lines
                .get(i + 1)
                .is_some_and(|n| n.clip_id == l.clip_id && crate::story::qualifies(&n.text))
    };
    let guarded: Vec<bool> = (0..n).map(|i| editorial && protected(i)).collect();
    let mut next_group = 1i64;

    for i in 0..n {
        if visited[i] || guarded[i] || !project.lines[i].keep {
            continue;
        }
        let mut group = vec![i];
        visited[i] = true;

        for j in (i + 1)..n.min(i + 7) {
            if visited[j] || guarded[j] || !project.lines[j].keep {
                continue;
            }
            if project.lines[j].clip_id != project.lines[i].clip_id {
                continue;
            }
            let time_dist = (project.lines[j].start - project.lines[i].end).abs();
            // The normalizer drops punctuation. Preserve prices, decimal
            // points, percentages and signs when comparing product claims.
            let quantities = |s: &str| {
                s.split_whitespace()
                    .filter(|w| w.chars().any(|c| c.is_numeric()))
                    .map(|w| w.trim_end_matches([',', '.', '!', '?']).to_owned())
                    .collect::<Vec<_>>()
            };
            if editorial && quantities(&project.lines[i].text) != quantities(&project.lines[j].text)
            {
                continue;
            }
            if time_dist <= 25.0 && same_take(&project.lines[i].text, &project.lines[j].text) {
                group.push(j);
                visited[j] = true;
            }
        }

        if group.len() > 1 {
            let group_id = next_group;
            next_group += 1;
            let count = group.len() as i64;

            // Default to the LAST complete clean take (never score by loudness!)
            let max_words = group
                .iter()
                .map(|&idx| project.lines[idx].words.len())
                .max()
                .unwrap_or(1);
            let mut best_pos = group.len() - 1;
            let mut best_score = f64::NEG_INFINITY;

            for (pos, &idx) in group.iter().enumerate() {
                let l = &project.lines[idx];
                let completeness = if l.words.len() * 10 >= max_words * 7 {
                    5.0
                } else {
                    0.0
                };
                let sentence_bonus = if ends_sentence(&l.text) { 1.5 } else { 0.0 };
                let filler_penalty = count_line_fillers(l) as f64 * 2.0;
                // Strong preference for later takes (people usually nail the final attempt)
                let recency_bonus = pos as f64 * 1.8;
                let score = if editorial {
                    // Completion and clean delivery beat an arbitrary number of retries.
                    let natural = if (90.0..=210.0).contains(&l.wpm) {
                        0.25
                    } else {
                        0.
                    };
                    sentence_bonus * 4.0 - filler_penalty + natural + pos as f64 * 0.01
                } else {
                    completeness + sentence_bonus + recency_bonus - filler_penalty
                };
                if score > best_score {
                    best_score = score;
                    best_pos = pos;
                }
            }

            for (pos, &idx) in group.iter().enumerate() {
                is_in_retake_group[idx] = true;
                let l = &mut project.lines[idx];
                l.take_group = group_id;
                l.take_index = (pos + 1) as i64;
                l.take_count = count;
                l.keep = pos == best_pos;
                if !l.keep {
                    l.cut_reason = "retake".to_string();
                }
            }
        }
    }

    is_in_retake_group
}

// ---------------------------------------------------------------------------
// Single Grok 4.7 Director Pass (ID / cut-index / trim-string schema)
// ---------------------------------------------------------------------------

fn transcript_hash(project: &Project) -> String {
    // Simple deterministic FNV-1a 64-bit hash over transcript + prompt
    let mut h: u64 = 0xcbf29ce484222325;
    let mut mix = |bytes: &[u8]| {
        for &b in bytes {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    };
    if project.story.mode != "cleanup" {
        mix(b"editorial-14");
        mix(project.story.strategy.as_bytes());
    }
    mix(project.prompt.as_bytes());
    mix(project.story.mode.as_bytes());
    mix(project.story.brief.as_bytes());
    mix(&project.story.limit.to_le_bytes());
    mix(b"|");
    for l in &project.lines {
        mix(&l.id.to_le_bytes());
        mix(l.text.as_bytes());
        mix(b"\n");
    }
    format!("{:016x}", h)
}

fn apply_trim_phrase(line: &mut Line, phrase: &str, silences: &[(f64, f64)]) -> bool {
    let target = word_vec(phrase);
    if target.is_empty() || line.words.len() <= target.len() + 1 {
        return false;
    }
    // Reject if trim eats > 60% of line or leaves < 2 words
    let remaining = line.words.len().saturating_sub(target.len());
    if remaining < 2 || (target.len() as f64 / line.words.len() as f64) > 0.60 {
        return false;
    }
    let norms: Vec<String> = line.words.iter().map(|w| normalize_word(&w.text)).collect();

    // Only allow leading false start or trailing chatter
    let is_leading = norms.starts_with(&target);
    let is_trailing = norms.ends_with(&target);
    if !is_leading && !is_trailing {
        return false;
    }

    let indices: Vec<usize> = if is_leading {
        (0..target.len()).collect()
    } else {
        (line.words.len() - target.len()..line.words.len()).collect()
    };

    if !is_offer_acoustically_safe(line, &indices, silences) {
        return false;
    }
    for idx in indices {
        line.words[idx].cut = true;
        line.words[idx].cut_reason = "trim".to_string();
    }
    true
}

fn try_grok_director_pass(
    project: &mut Project,
    offers_per_line: &[Vec<CutOffer>],
    in_retake_group: &[bool],
) -> bool {
    if project.lines.is_empty() {
        return false;
    }
    let api_key = match env::var("XAI_API_KEY") {
        Ok(k) if !k.trim().is_empty() => k.trim().to_string(),
        _ => return false,
    };

    let model = env::var("BOTCUT_LLM_MODEL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "grok-4.7".to_string());
    let base_url = env::var("BOTCUT_LLM_BASE_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "https://api.x.ai/v1".to_string());
    let endpoint = format!("{}/chat/completions", base_url.trim_end_matches('/'));

    // Build compact utterance list with engine-proposed numbered cut offers
    let mut transcript_rows = String::new();
    for (idx, l) in project.lines.iter().enumerate() {
        let gap_after =
            if idx + 1 < project.lines.len() && project.lines[idx + 1].clip_id == l.clip_id {
                (project.lines[idx + 1].start - l.end).max(0.0)
            } else {
                0.0
            };
        transcript_rows.push_str(&format!(
            "[{}] {:.2}-{:.2} (gap after {:.2}s, {:.0} wpm) {}\n",
            l.id, l.start, l.end, gap_after, l.wpm, l.text
        ));
        if let Some(offers) = offers_per_line.get(idx) {
            if !offers.is_empty() {
                let items: Vec<String> = offers
                    .iter()
                    .enumerate()
                    .map(|(oi, o)| format!("{}=\"{}\"", oi, o.label))
                    .collect();
                transcript_rows.push_str(&format!("     {{cuts: {}}}\n", items.join(", ")));
            }
        }
    }

    let sys = "These clips are one movie, in order. Keep each moment. \
Drop false starts, flubs, filler-only lines, dead intro/outro chatter, and a retake of the same line. \
When you keep one of a retake, keep the last complete clean take unless an earlier one is clearly better. \
Keep a beat that appears only once. \
For a kept line, return the numbers of the offered cuts that should come out: take a filler or stumbled restart, leave emphasis like 'no, no' and 'very, very'. \
Return as trim only a leading false start or trailing chatter, copied verbatim from the line. Almost every trim list is empty. Do not return times. \
Optionally group consecutive kept lines into coarse beats (at least 2 lines, roughly one every 20-40s). \
Return ONLY strict JSON matching: {\"keep\":[{\"id\":0,\"reason\":\"clean take\",\"cuts\":[0],\"trim\":[]}],\"beats\":[{\"name\":\"Opening\",\"from\":0,\"through\":3}]}";

    let user_msg = if project.prompt.trim().is_empty() {
        transcript_rows
    } else {
        format!(
            "Optional user note: {}\n\nTranscript:\n{}",
            project.prompt.trim(),
            transcript_rows
        )
    };

    let mut body_fields = vec![
        ("model".into(), JsonValue::String(model.clone())),
        ("temperature".into(), JsonValue::Number(0.0)),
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
    ];
    if model.starts_with("grok-4.") {
        let effort = env::var("BOTCUT_LLM_EFFORT")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "low".to_string());
        body_fields.push(("reasoning_effort".into(), JsonValue::String(effort)));
    }
    let body = JsonValue::Object(body_fields).to_compact_string();

    let out = {
        use std::io::Write;
        use std::process::Stdio;
        let mut child = match Command::new("curl")
            .args([
                "-sS",
                "--max-time",
                "45",
                "-X",
                "POST",
                &endpoint,
                "-H",
                "Content-Type: application/json",
                "-H",
                "@-",
                "-d",
                &body,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(c) => c,
            Err(_) => return false,
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = writeln!(stdin, "Authorization: Bearer {}", api_key);
        }
        match child.wait_with_output() {
            Ok(o) if o.status.success() => o,
            _ => return false,
        }
    };

    let stdout = String::from_utf8_lossy(&out.stdout);
    let resp = match json::parse(&stdout) {
        Ok(v) => v,
        Err(_) => return false,
    };
    let content = resp
        .get_array("choices")
        .and_then(|c| c.first())
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get_str("content"))
        .unwrap_or("");

    let cleaned = content
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();

    let parsed = match json::parse(cleaned) {
        Ok(v) => v,
        Err(_) => return false,
    };

    let keep_arr = match parsed.get_array("keep") {
        Some(a) if !a.is_empty() => a,
        _ => return false,
    };

    let mut kept_ids: HashSet<usize> = HashSet::new();
    let valid_ids: HashSet<usize> = project.lines.iter().map(|l| l.id).collect();

    for entry in keep_arr {
        let id = match entry.get_usize("id") {
            Some(id) if valid_ids.contains(&id) => id,
            _ => continue,
        };
        kept_ids.insert(id);

        if let Some(pos) = project.lines.iter().position(|l| l.id == id) {
            let silences = project.silences_for(project.lines[pos].clip_id).to_vec();
            let line = &mut project.lines[pos];
            line.keep = true;
            line.cut_reason.clear();
            for w in &mut line.words {
                w.cut = false;
                w.cut_reason.clear();
            }

            // Apply accepted cut offer indices
            if let Some(cuts) = entry.get_array("cuts") {
                if let Some(offers) = offers_per_line.get(pos) {
                    for c in cuts {
                        if let Some(oi) = c.as_f64().map(|v| v as usize) {
                            if let Some(offer) = offers.get(oi) {
                                for &widx in &offer.word_indices {
                                    if widx < line.words.len() {
                                        line.words[widx].cut = true;
                                        line.words[widx].cut_reason = offer.reason.clone();
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Apply validated leading/trailing verbatim trims
            if let Some(trims) = entry.get_array("trim") {
                for tr in trims {
                    if let Some(phrase) = tr.as_str() {
                        apply_trim_phrase(line, phrase, &silences);
                    }
                }
            }
        }
    }

    if kept_ids.is_empty() {
        return false;
    }

    // Apply drops with unique-line guard:
    // Allow dropping retakes, filler-only lines, restart cues, or first/last intro/outro lines.
    // A note about pacing never authorizes removal of unique interior lines.
    let n = project.lines.len();

    for idx in 0..n {
        let id = project.lines[idx].id;
        if kept_ids.contains(&id) {
            continue;
        }
        let is_edge = idx == 0 || idx + 1 == n;
        let allow_drop = in_retake_group.get(idx).copied().unwrap_or(false)
            || is_filler_only_line(&project.lines[idx])
            || is_restart_cue_line(&project.lines[idx].text)
            || is_edge && project.story.mode != "cleanup";

        if allow_drop {
            project.lines[idx].keep = false;
            if project.lines[idx].cut_reason.is_empty() {
                project.lines[idx].cut_reason =
                    if in_retake_group.get(idx).copied().unwrap_or(false) {
                        "retake".to_string()
                    } else if is_filler_only_line(&project.lines[idx]) {
                        "filler".to_string()
                    } else if idx == 0 {
                        "intro".to_string()
                    } else if idx + 1 == n {
                        "outro".to_string()
                    } else {
                        "flub".to_string()
                    };
            }
        } else {
            // Unique-line guard: preserve it
            project.lines[idx].keep = true;
        }
    }

    // Apply optional coarse beats
    if let Some(beats) = parsed.get_array("beats") {
        for b in beats {
            let name = b.get_str("name").unwrap_or("").trim().to_string();
            let from = b.get_usize("from");
            let through = b.get_usize("through");
            if !name.is_empty() {
                if let (Some(f), Some(t)) = (from, through) {
                    for l in &mut project.lines {
                        if l.id >= f && l.id <= t {
                            l.beat = name.clone();
                        }
                    }
                }
            }
        }
    }

    true
}

// ---------------------------------------------------------------------------
// True Coalesced Timeline Builder (runs locally in <2ms on every preset toggle)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct RawSpan {
    clip_id: usize,
    start: f64,
    end: f64,
    line_ids: Vec<usize>,
    join_kind: String, // "start" | "pause" | "word" | "retake"
    air_before: f64,
    removed_gap: f64,
    ends_with_sentence: bool,
    beat_changed: bool,
    label: String,
}

/// Rebuild `project.timeline` and `project.notes` purely from `project.lines`, `project.silences`,
/// and `project.dials` (`edit_mode`: light|tight, `motion`: subtle|off).
/// Never calls the network — safe to run instantaneously on every UI toggle or word/line click.
pub fn rebuild_timeline(project: &mut Project) -> Result<(), String> {
    let profile = pause_profile(&project.dials.edit_mode);
    let kept_indices: Vec<usize> = project
        .lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.keep)
        .map(|(i, _)| i)
        .collect();

    project.source_duration = project
        .clips
        .iter()
        .filter(|c| c.role == "main")
        .map(|c| c.duration)
        .sum();

    if kept_indices.is_empty() {
        project.timeline.clear();
        project.notes.clear();
        project.cut_count = 0;
        return Ok(());
    }

    // 1. Build atomic kept sub-spans per kept line (splitting ONLY on cut words)
    let mut spans: Vec<RawSpan> = Vec::new();
    let mut last_cut_timeline_t = -100.0f64;
    let mut est_timeline_t = 0.0f64;
    let mut prev_kept_line_idx: Option<usize> = None;
    let mut prev_beat = String::new();
    let mut prev_ended_sentence = false;

    for &line_idx in &kept_indices {
        let line = &project.lines[line_idx];
        let silences = project.silences_for(line.clip_id);

        let clip_dur = project
            .clip_by_id(line.clip_id)
            .map(|c| c.duration)
            .unwrap_or(line.end + 1.0);

        // Extract contiguous kept word runs inside this line
        let mut word_runs: Vec<(f64, f64, String)> = Vec::new();
        if line.words.is_empty() {
            word_runs.push((line.start, line.end, line.text.clone()));
        } else {
            let mut run_start: Option<f64> = None;
            let mut run_end = 0.0f64;
            let mut run_words: Vec<&str> = Vec::new();
            for w in &line.words {
                if w.cut {
                    if let Some(rs) = run_start.take() {
                        word_runs.push((rs, run_end, run_words.join(" ")));
                        run_words.clear();
                    }
                } else {
                    if let Some(rs) = run_start {
                        if crate::screen::quiet(project, line, run_end, w.start) {
                            word_runs.push((rs, run_end + 0.18, run_words.join(" ")));
                            run_words.clear();
                            run_start = Some(w.start - 0.12);
                        }
                    }
                    if run_start.is_none() {
                        run_start = Some(w.start);
                    }
                    run_end = w.end;
                    run_words.push(&w.text);
                }
            }
            if let Some(rs) = run_start {
                word_runs.push((rs, run_end, run_words.join(" ")));
            }
        }

        if word_runs.is_empty() {
            continue;
        }

        let is_new_beat = !prev_beat.is_empty() && !line.beat.is_empty() && line.beat != prev_beat;
        let had_dropped_between = line.words.first().is_some_and(|w| w.cut)
            || prev_kept_line_idx
                .is_some_and(|idx: usize| project.lines[idx].words.last().is_some_and(|w| w.cut))
            || prev_kept_line_idx
                .map(|pidx| pidx + 1 != line_idx)
                .unwrap_or(false);

        for (run_pos, (r_start, r_end, r_text)) in word_runs.into_iter().enumerate() {
            let is_intra_line_cut = run_pos > 0;

            if let Some(last) = spans.last_mut() {
                if is_intra_line_cut {
                    // Split across a cut filler/restart word inside the same line
                    let out_edge = last.end.min(clip_dur);
                    last.end = out_edge.max(last.start + 0.05);
                    let last_end = last.end;
                    let in_edge = r_start.max(0.0);
                    let end_edge = r_end.min(clip_dur);
                    est_timeline_t += (last_end - last.start).max(0.0);
                    last_cut_timeline_t = est_timeline_t;

                    spans.push(RawSpan {
                        clip_id: line.clip_id,
                        start: in_edge,
                        end: end_edge,
                        line_ids: vec![line.id],
                        join_kind: "word".to_string(),
                        air_before: 0.0,
                        removed_gap: (in_edge - last_end).max(0.0),
                        ends_with_sentence: ends_sentence(&r_text),
                        beat_changed: false,
                        label: r_text,
                    });
                } else if last.clip_id != line.clip_id {
                    // Different source clip -> must split
                    let outgoing = project
                        .clip_by_id(last.clip_id)
                        .ok_or("Missing outgoing source")?;
                    let out_edge = snap_cut_out(
                        project.silences_for(last.clip_id),
                        last.end,
                        profile.air_out,
                        outgoing.duration,
                    );
                    last.end = out_edge.max(last.start + 0.05);
                    est_timeline_t += (last.end - last.start).max(0.0);
                    last_cut_timeline_t = est_timeline_t;

                    let in_edge = snap_cut_in(&silences, r_start, profile.air_in, 0.0);
                    spans.push(RawSpan {
                        clip_id: line.clip_id,
                        start: in_edge,
                        end: r_end.min(clip_dur),
                        line_ids: vec![line.id],
                        join_kind: "pause".to_string(),
                        air_before: profile.air_out + profile.air_in,
                        removed_gap: 1.0,
                        ends_with_sentence: ends_sentence(&r_text),
                        beat_changed: is_new_beat,
                        label: r_text,
                    });
                } else {
                    // Same clip, next kept line: decide whether to COALESCE or CUT
                    let gap = (r_start - last.end).max(0.0);
                    let threshold = if is_new_beat {
                        profile.beat_break_cut
                    } else if prev_ended_sentence {
                        profile.sentence_end_cut
                    } else {
                        profile.mid_sentence_cut
                    };

                    let target_air = profile.air_out + profile.air_in;
                    let savings = (gap - target_air).max(0.0);
                    let since_last_cut =
                        est_timeline_t + (last.end - last.start) - last_cut_timeline_t;
                    let cooldown_ok =
                        since_last_cut >= profile.min_cut_gap || gap >= profile.always_cut;

                    // Keep a short delivery pause inside a thought or before
                    // its qualification. Explicit cuts and Tight still win.
                    let natural_pause = matches!(project.story.mode.as_str(), "demo" | "update")
                        && project.dials.edit_mode != "tight"
                        && gap <= 1.0
                        && (!prev_ended_sentence || crate::story::qualifies(&line.text));
                    let should_cut_pause = !natural_pause
                        && (gap >= profile.always_cut
                            || (gap > threshold && savings >= profile.min_savings))
                        && cooldown_ok;

                    if had_dropped_between
                        || should_cut_pause
                        || prev_kept_line_idx
                            .is_some_and(|i| project.lines[i].broll_beat_id != line.broll_beat_id)
                    {
                        // Real cut: snap edges into silence leaving natural air
                        let max_out = (r_start - 0.04).max(last.end);
                        let out_edge = snap_cut_out(&silences, last.end, profile.air_out, max_out);
                        last.end = out_edge.max(last.start + 0.05);

                        let min_in = (last.end + 0.04).min(r_start);
                        let in_edge = snap_cut_in(&silences, r_start, profile.air_in, min_in);
                        let air_left = (last.end - project.lines[prev_kept_line_idx.unwrap()].end)
                            .max(0.0)
                            + (r_start - in_edge).max(0.0);
                        let removed = (in_edge - last.end).max(0.0);

                        est_timeline_t += (last.end - last.start).max(0.0);
                        last_cut_timeline_t = est_timeline_t;

                        spans.push(RawSpan {
                            clip_id: line.clip_id,
                            start: in_edge,
                            end: r_end.min(clip_dur),
                            line_ids: vec![line.id],
                            join_kind: if had_dropped_between {
                                "retake".to_string()
                            } else {
                                "pause".to_string()
                            },
                            air_before: air_left,
                            removed_gap: removed,
                            ends_with_sentence: ends_sentence(&r_text),
                            beat_changed: is_new_beat,
                            label: r_text,
                        });
                    } else {
                        // COALESCE: continuous unbroken speech! No cut, no duplicated breath.
                        last.end = r_end.min(clip_dur).max(last.end);
                        if !last.line_ids.contains(&line.id) {
                            last.line_ids.push(line.id);
                        }
                        last.ends_with_sentence = ends_sentence(&r_text);
                    }
                }
            } else {
                // First kept span: trim dead intro, leave gentle air_in snapped into silence.
                // In demo mode (or when lead_in_ms is set), pull in_edge slightly earlier to catch
                // an immediate pre-speech UI/camera switch without entering excluded speech.
                let mut desired_air = profile.air_in.max(project.story.lead_in_ms as f64 / 1000.0);
                if project.story.mode == "demo" {
                    if let Some(events) = project.story.changes.get(&line.clip_id) {
                        if let Some(&ev) = events
                            .iter()
                            .rev()
                            .find(|&&t| t >= r_start - 0.85 && t < r_start - 0.05)
                        {
                            desired_air = desired_air.max((r_start - ev + 0.15).min(0.90));
                        }
                    }
                }
                let in_edge = snap_cut_in(&silences, r_start, desired_air, 0.0);
                spans.push(RawSpan {
                    clip_id: line.clip_id,
                    start: in_edge,
                    end: r_end.min(clip_dur),
                    line_ids: vec![line.id],
                    join_kind: "start".to_string(),
                    air_before: 0.0,
                    removed_gap: in_edge,
                    ends_with_sentence: ends_sentence(&r_text),
                    beat_changed: false,
                    label: r_text,
                });
            }
        }

        prev_kept_line_idx = Some(line_idx);
        prev_ended_sentence = ends_sentence(&line.text);
        if !line.beat.is_empty() {
            prev_beat = line.beat.clone();
        }
    }

    // Add gentle outro tail on the final span (trims dead outro automatically)
    if let Some(last) = spans.last_mut() {
        let clip_dur = project
            .clip_by_id(last.clip_id)
            .map(|c| c.duration)
            .unwrap_or(last.end + 0.5);
        last.end = snap_cut_out(
            project.silences_for(last.clip_id),
            last.end,
            profile.air_out,
            clip_dur,
        );
    }

    // Padded handles must never contain removed speech. Do this after coalescing
    // so leading, trailing and cross-file edits share the same exclusion rule.
    let mut excluded = std::collections::HashMap::<usize, Vec<(f64, f64)>>::new();
    for l in &project.lines {
        let blocked = excluded.entry(l.clip_id).or_default();
        if !l.keep {
            blocked.push((l.start, l.end));
        } else {
            blocked.extend(l.words.iter().filter(|w| w.cut).map(|w| (w.start, w.end)));
        }
    }
    for span in &mut spans {
        let limit = project
            .clip_by_id(span.clip_id)
            .ok_or("Missing source clip")?
            .duration;
        span.end = span.end.min(limit);
        let mut first = span.end;
        let mut last = span.start;
        for line in project
            .lines
            .iter()
            .filter(|l| span.line_ids.contains(&l.id))
        {
            if line.words.is_empty() {
                first = first.min(line.start);
                last = last.max(line.end);
            }
            for w in line
                .words
                .iter()
                .filter(|w| !w.cut && w.end > span.start && w.start < span.end)
            {
                first = first.min(w.start);
                last = last.max(w.end);
            }
        }
        for &(a, b) in &excluded[&span.clip_id] {
            if b <= first + 0.001 {
                span.start = span.start.max(b);
            }
            if a >= last - 0.001 {
                span.end = span.end.min(a);
            }
        }
        if span.line_ids.iter().all(|id| {
            project.lines.iter().find(|l| l.id == *id).is_some_and(|l| {
                l.words.is_empty()
                    && l.delivery != "silent"
                    && !project.story.untimed.contains(&l.clip_id)
            })
        }) {
            span.start = first;
            span.end = last.min(limit);
        }
        if span.start >= span.end {
            return Err("A selected range has no playable frames".into());
        }
    }

    // 2. Choose the camera and framing once for both preview and output.
    let motion_on = project.story.mode != "demo"
        && project.dials.motion != "off"
        && project.dials.visual_energy > 0.05;
    let span_count = spans.len();

    let mut timeline: Vec<TimelineEntry> = Vec::with_capacity(span_count);
    let mut timeline_cursor = 0.0f64;
    let mut last_cam_switch_t = -100.0f64;
    let mut on_angle_cam = false;
    let mut last_zoom = 1.0f64;
    let mut last_zoom_change_t = -100.0f64;
    let mut angle_cuts = 0usize;
    let mut zoom_steps = 0usize;

    for (s_idx, sp) in spans.into_iter().enumerate() {
        let dur = sp.end - sp.start;
        let main_clip = project.clip_by_id(sp.clip_id);
        let mid_t = (sp.start + sp.end) * 0.5;
        let tracked_eye = project
            .story
            .eye_tracks
            .get(&sp.clip_id)
            .and_then(|track| {
                track
                    .iter()
                    .min_by(|a, b| (a[0] - mid_t).abs().total_cmp(&(b[0] - mid_t).abs()))
                    .map(|pt| (pt[1], pt[2]))
            });
        let (eye_x, eye_y) = tracked_eye.unwrap_or_else(|| {
            main_clip
                .map(|c| (c.eye_x, c.eye_y))
                .unwrap_or((0.50, 0.34))
        });

        let synced_angle = project
            .clips
            .iter()
            .find(|c| {
                c.role == "angle"
                    && c.sync_of == sp.clip_id as i64
                    && (c.sync_confidence >= 0.45 || c.sync_confidence == 0.0)
            })
            .cloned();

        let is_opening = s_idx == 0;
        let is_closing = s_idx + 1 == span_count && span_count > 1;
        let is_inter_line_jump =
            sp.join_kind == "retake" || (sp.join_kind == "pause" && sp.removed_gap >= 0.45);

        let mut video_clip_id = sp.clip_id;
        let mut video_start = sp.start;
        let mut video_end = sp.end;
        let mut kind = "main".to_string();
        let mut lcut = 0.0f64;
        let mut zoom = 1.0f64;
        let mut v_eye_x = eye_x;
        let mut v_eye_y = eye_y;

        if motion_on {
            if let Some(ref angle) = synced_angle {
                let held_secs = timeline_cursor - last_cam_switch_t;
                let want_switch = if is_opening || is_closing {
                    // Opening and closing stay on main camera
                    on_angle_cam
                } else {
                    held_secs >= 8.0
                        && (is_inter_line_jump
                            || (held_secs >= 26.0 && (sp.ends_with_sentence || sp.beat_changed)))
                };

                if want_switch {
                    on_angle_cam = if is_opening || is_closing {
                        false
                    } else {
                        !on_angle_cam
                    };
                    last_cam_switch_t = timeline_cursor;
                    if !is_opening && dur >= 1.5 && !project.story.screen.redact {
                        lcut = 0.25;
                    }
                }

                if on_angle_cam {
                    let a_start =
                        (sp.start + angle.sync_offset).clamp(0.0, (angle.duration - 0.1).max(0.0));
                    let a_end = (a_start + dur).min(angle.duration);
                    if sp.start + angle.sync_offset >= 0. && a_end - a_start >= dur - 0.001 {
                        video_clip_id = angle.id;
                        video_start = a_start;
                        video_end = a_end;
                        kind = "angle".to_string();
                        v_eye_x = angle.eye_x;
                        v_eye_y = angle.eye_y;
                        angle_cuts += 1;
                    }
                }
            } else {
                // Single-camera: subtle eye-locked 1.08x step ONLY at real inter-line jumps, >=8s hold
                let held_zoom = timeline_cursor - last_zoom_change_t;
                if !is_opening && is_inter_line_jump && held_zoom >= 8.0 {
                    zoom = if (last_zoom - 1.0).abs() < 0.01 {
                        1.08
                    } else {
                        1.0
                    };
                    last_zoom = zoom;
                    last_zoom_change_t = timeline_cursor;
                    zoom_steps += 1;
                } else {
                    zoom = last_zoom;
                }
            }
        }

        // Update line camera_clip_id for UI
        for &lid in &sp.line_ids {
            if let Some(l) = project.lines.iter_mut().find(|l| l.id == lid) {
                l.camera_clip_id = video_clip_id;
            }
        }

        let t_start = timeline_cursor;
        let t_end = timeline_cursor + dur;
        timeline_cursor = t_end;

        let first_line_id = sp.line_ids.first().copied().unwrap_or(0);
        timeline.push(TimelineEntry {
            id: timeline.len(),
            line_id: first_line_id,
            line_ids: sp.line_ids,
            source_clip_id: sp.clip_id,
            audio_clip_id: sp.clip_id,
            source_start: sp.start,
            source_end: sp.end,
            video_clip_id,
            video_start,
            video_end,
            kind,
            join_kind: sp.join_kind,
            air_before: sp.air_before,
            lcut,
            zoom,
            eye_x: v_eye_x,
            eye_y: v_eye_y,
            timeline_start: t_start,
            timeline_end: t_end,
            label: sp.label,
        });
    }

    // 3. Honest notes reflecting ONLY real cuts in the timeline
    let mut notes = Vec::new();
    let retake_drops = project
        .lines
        .iter()
        .filter(|l| !l.keep && l.cut_reason == "retake")
        .count();
    let word_cuts = timeline.iter().filter(|t| t.join_kind == "word").count();
    let pause_cuts = timeline.iter().filter(|t| t.join_kind == "pause").count();

    if retake_drops > 0 {
        notes.push(DirectorNote {
            id: notes.len(),
            kind: "retake".to_string(),
            line_id: -1,
            text: format!("Removed {} retake(s).", retake_drops),
        });
    }
    if word_cuts > 0 {
        notes.push(DirectorNote {
            id: notes.len(),
            kind: "filler".to_string(),
            line_id: -1,
            text: format!("Cut {} isolated filler/restart(s).", word_cuts),
        });
    }
    if pause_cuts > 0 {
        notes.push(DirectorNote {
            id: notes.len(),
            kind: "pause".to_string(),
            line_id: -1,
            text: format!("Tightened {} long pause(s).", pause_cuts),
        });
    }
    if angle_cuts > 0 || zoom_steps > 0 {
        notes.push(DirectorNote {
            id: notes.len(),
            kind: "motion".to_string(),
            line_id: -1,
            text: if angle_cuts > 0 {
                format!("Switched to Cam B on {} beat(s).", angle_cuts)
            } else {
                format!(
                    "Applied {} subtle 1.08× eye-locked zoom step(s).",
                    zoom_steps
                )
            },
        });
    }
    if !project.sync_warning.is_empty() {
        notes.push(DirectorNote {
            id: notes.len(),
            kind: "warning".to_string(),
            line_id: -1,
            text: project.sync_warning.clone(),
        });
    }

    project.cut_count = timeline.len().saturating_sub(1);
    project.timeline = timeline;
    project.notes = notes;
    crate::story::compile(project)?;
    crate::screen::frame(project);
    Ok(())
}

/// Full editorial + timeline pass:
/// - Runs deterministic retakes + acoustic cut-offer generation.
/// - Calls `grok-4.7` ONCE per transcript+prompt hash (cached; skipped on local preset toggles).
/// - Builds the true coalesced timeline via `rebuild_timeline`.
pub fn direct_project(project: &mut Project) -> Result<(), String> {
    direct_with_provider(project, false)
}

pub fn direct_with_provider(project: &mut Project, cloud: bool) -> Result<(), String> {
    project.story.validate()?;
    let hash = transcript_hash(project);
    let already_directed = !project.director_cache_hash.is_empty()
        && project.director_cache_hash == hash
        && !project.timeline.is_empty();

    if !already_directed {
        let pinned: Vec<_> = project
            .lines
            .iter()
            .filter(|l| {
                project.story.pinned.contains(&l.id)
                    || l.broll_beat_id >= 0
                    || l.cut_reason == "manual"
                    || l.words.iter().any(|w| w.cut_reason == "manual")
            })
            .cloned()
            .collect();
        let in_retake_group = deterministic_retakes(project);
        // Propose acoustically safe filler/restart cut offers per line
        let offers_per_line: Vec<Vec<CutOffer>> = project
            .lines
            .iter()
            .map(|l| {
                if project.story.estimated.contains(&l.id) || project.story.pinned.contains(&l.id) {
                    vec![]
                } else {
                    propose_cut_offers(l, project.silences_for(l.clip_id))
                }
            })
            .collect();

        // Apply deterministic cut offers by default (model can refine/override)
        for (idx, offers) in offers_per_line.iter().enumerate() {
            let line = &mut project.lines[idx];
            if !line.keep {
                continue;
            }
            for offer in offers {
                for &widx in &offer.word_indices {
                    if widx < line.words.len() {
                        line.words[widx].cut = true;
                        line.words[widx].cut_reason = offer.reason.clone();
                    }
                }
            }
        }

        if cloud && !try_grok_director_pass(project, &offers_per_line, &in_retake_group) {
            return Err(
                "Director unavailable or invalid response. Your previous cut is unchanged.".into(),
            );
        }
        for old in &pinned {
            if let Some(cur) = project.lines.iter_mut().find(|l| l.id == old.id) {
                *cur = old.clone();
            }
        }
        crate::story::select(project)?;
        crate::vision_director::auto_lay_broll(project);
        project.director_cache_hash = hash;
    }

    rebuild_timeline(project)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edl::{Clip, Word};

    fn make_line(id: usize, start: f64, end: f64, text: &str) -> Line {
        let toks: Vec<&str> = text.split_whitespace().collect();
        let step = (end - start) / toks.len().max(1) as f64;
        let words = toks
            .iter()
            .enumerate()
            .map(|(i, w)| Word {
                text: (*w).to_string(),
                start: start + i as f64 * step,
                end: start + (i + 1) as f64 * step - 0.05, // 50ms air between words
                cut: false,
                cut_reason: String::new(),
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
            cut_reason: String::new(),
            take_group: 0,
            take_index: 1,
            take_count: 1,
            energy_db: -18.0,
            wpm: 150.0,
            delivery: String::new(),
            camera_clip_id: 0,
            broll_beat_id: -1,
            words,
        }
    }

    fn base_clip() -> Clip {
        Clip {
            id: 0,
            path: "/tmp/cam_a.mp4".into(),
            name: "cam_a.mp4".into(),
            role: "main".into(),
            duration: 60.0,
            width: 1920,
            height: 1080,
            fps: 30.0,
            sync_of: -1,
            sync_offset: 0.0,
            sync_confidence: 1.0,
            eye_x: 0.48,
            eye_y: 0.31,
            rms_db: -18.0,
            waveform: vec![],
        }
    }

    #[test]
    fn coalesces_continuous_speech_and_cuts_real_pauses() {
        let mut p = Project::default();
        p.dials.edit_mode = "light".into();
        p.clips.push(base_clip());

        // Lines 0 and 1 have a natural 0.50s breath -> MUST coalesce into 1 span!
        // Line 2 has a 2.2s dead pause after line 1 -> MUST cut into a 2nd span!
        p.lines = vec![
            make_line(0, 1.0, 5.0, "Here is the new version we shipped today."),
            make_line(
                1,
                5.5,
                10.0,
                "It edits cleanly without chopping natural breaths.",
            ),
            make_line(2, 12.2, 16.0, "And long dead pauses get tightened cleanly."),
        ];

        direct_project(&mut p).unwrap();

        assert_eq!(p.timeline.len(), 2, "Expected 2 coalesced spans, not 3");
        assert_eq!(p.timeline[0].line_ids, vec![0, 1]);
        assert_eq!(p.timeline[1].line_ids, vec![2]);
        assert_eq!(p.timeline[1].join_kind, "pause");
        assert_eq!(p.cut_count, 1);
    }

    #[test]
    fn cuts_closed_fillers_but_preserves_emphasis_doubles() {
        let mut p = Project::default();
        p.dials.edit_mode = "light".into();
        p.clips.push(base_clip());

        p.lines = vec![
            make_line(0, 1.0, 5.0, "No, no, this is very, very clean."),
            make_line(1, 5.4, 9.4, "We um shipped the update today."),
        ];

        direct_project(&mut p).unwrap();

        // Line 0 must NOT cut "no" or "very"
        assert!(p.lines[0].words.iter().all(|w| !w.cut));
        // Line 1 MUST cut "um" and actually split the timeline around it!
        assert!(p.lines[1].words[1].cut);
        assert_eq!(p.lines[1].words[1].cut_reason, "filler");
        assert!(
            p.timeline.iter().any(|t| t.join_kind == "word"),
            "Expected timeline to actually split around cut filler word"
        );
    }

    #[test]
    fn retakes_prefer_later_clean_take_and_2cam_holds_8s() {
        let mut p = Project::default();
        p.dials.edit_mode = "light".into();
        p.dials.motion = "subtle".into();
        p.clips.push(base_clip());
        p.clips.push(Clip {
            id: 1,
            path: "/tmp/cam_b.mp4".into(),
            name: "cam_b.mp4".into(),
            role: "angle".into(),
            duration: 60.0,
            width: 1920,
            height: 1080,
            fps: 30.0,
            sync_of: 0,
            sync_offset: 1.0,
            sync_confidence: 0.92,
            eye_x: 0.52,
            eye_y: 0.30,
            rms_db: -19.0,
            waveform: vec![],
        });

        // Take 1 (louder) vs Take 2 (calm, clean, later) -> Take 2 wins!
        let mut t1 = make_line(0, 0.5, 4.5, "Um here is the new version we shipped today.");
        t1.energy_db = -14.0;
        let mut t2 = make_line(1, 5.0, 14.0, "Here is the new version we shipped today.");
        t2.energy_db = -19.0;
        // Real pause jump at 16.5s (after 9s hold) -> Cam B switch with bounded L-cut!
        let l3 = make_line(2, 16.5, 25.0, "It renders locally on Intel Arc hardware.");
        // Closing line stays on Cam A
        let l4 = make_line(3, 27.5, 32.0, "Thanks for watching this quick demo.");

        p.lines = vec![t1, t2, l3, l4];
        direct_project(&mut p).unwrap();

        assert!(!p.lines[0].keep);
        assert_eq!(p.lines[0].cut_reason, "retake");
        assert!(p.lines[1].keep);

        // Opening and closing must stay on main cam
        assert_eq!(p.timeline.first().unwrap().kind, "main");
        assert_eq!(p.timeline.last().unwrap().kind, "main");
        // Interior jump after 9s hold should switch to angle with bounded L-cut <= 0.30s
        let angle = p.timeline.iter().find(|t| t.kind == "angle");
        assert!(angle.is_some(), "Expected 2-cam switch after >=8s hold");
        assert!(angle.unwrap().lcut <= 0.30);
    }

    #[test]
    fn kept_tail_cannot_reintroduce_omitted_material() {
        let mut p = Project::default();
        p.clips.push(base_clip());
        p.silences = vec![
            (0.18, 0.46),
            (0.98, 1.3),
            (2., 2.34),
            (3.56, 3.86),
            (12., 13.),
        ];
        let mut before = make_line(0, 0.46, 3.56, "Remove this introduction entirely.");
        before.keep = false;
        p.lines = vec![before, make_line(1, 3.86, 5.18, "Keep only this line.")];
        rebuild_timeline(&mut p).unwrap();
        assert!(
            (p.timeline[0].source_start - 3.68).abs() < 0.0001 && p.timeline[0].source_end <= 5.40
        );
        assert!(p.story.cues.iter().all(|c| !c.text.contains("Remove")));
    }

    fn editorial_project(rows: &[&str]) -> Project {
        let mut p = Project::default();
        p.clips.push(base_clip());
        p.story.mode = "demo".into();
        p.story.limit = 15;
        p.lines = rows
            .iter()
            .enumerate()
            .map(|(i, t)| make_line(i, i as f64 * 2., i as f64 * 2. + 1.8, t))
            .collect();
        p
    }
    fn retained(p: &Project) -> Vec<usize> {
        p.lines.iter().filter(|l| l.keep).map(|l| l.id).collect()
    }

    #[test]
    fn long_demo_prefers_a_passage_to_an_isolated_action() {
        let mut p = editorial_project(&[
            "Click here to export the report.",
            "Open the dashboard.",
            "Choose the current month.",
            "Pick a region.",
            "Select the currency.",
            "Review the totals.",
            "Download the spreadsheet.",
        ]);
        p.story.limit = 45;
        p.story.changes.insert(0, vec![0.1, 0.2, 0.4, 0.5]);
        for line in p.lines.iter_mut().skip(1) {
            *line = make_line(line.id, line.start + 12., line.end + 12., &line.text);
        }
        crate::story::select(&mut p).unwrap();
        assert_eq!(retained(&p), vec![1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn brief_leads_to_action_and_related_payoff() {
        let mut p = editorial_project(&[
            "Welcome back to the report demo.",
            "And then click export report.",
            "Click export on the report.",
            "Off the record the report saves $500.",
            "Open the theme settings.",
            "Your report is ready to download.",
            "Thanks for watching.",
        ]);
        p.story.brief = "Export report".into();
        p.story
            .changes
            .insert(0, vec![0.1, 0.2, 0.3, 0.4, 2.2, 2.5, 2.8]);
        direct_project(&mut p).unwrap();
        assert_eq!(retained(&p), [2, 5]);
        assert_eq!(p.timeline[0].line_id, 2);
        assert!(p.story.cues.iter().all(|c| !c.text.contains("$500")));
    }

    #[test]
    fn update_connects_announcement_to_proof_without_menu_detour() {
        let mut p = editorial_project(&[
            "Today we shipped report sharing.",
            "Click the theme settings.",
            "Select report sharing.",
            "Report sharing saves a manual step.",
        ]);
        p.story.brief = "report sharing".into();
        p.story.mode = "update".into();
        direct_project(&mut p).unwrap();
        assert_eq!(retained(&p), [0, 2, 3]);
    }

    #[test]
    fn retakes_keep_different_claims_and_prefer_complete_delivery() {
        let mut p = editorial_project(&[
            "The price is $1.50 today.",
            "The price is $150 today.",
            "You can export this report.",
            "You cannot export this report.",
            "Choose export in the menu.",
            "Um choose export in the menu",
            "Um choose export in the menu",
            "Um choose export in the menu",
            "You can export this report.",
            "Only on the paid plan.",
        ]);
        deterministic_retakes(&mut p);
        assert_eq!(retained(&p), [0, 1, 2, 3, 4, 8, 9]);
    }

    #[test]
    fn pinned_claim_finishes_even_over_target() {
        let mut p = editorial_project(&[
            "Select a template to",
            "generate a report.",
            "Only for paid accounts.",
            "Thanks for watching.",
        ]);
        p.story.limit = 3;
        p.story.pinned = vec![0];
        direct_project(&mut p).unwrap();
        assert_eq!(retained(&p), [0, 1, 2]);
        assert!(p.timeline.last().unwrap().timeline_end > 3.);
    }

    #[test]
    fn preserve_qualification_pause_and_skip_unrelated_claims() {
        let mut p = editorial_project(&["Click export on the report.", "Only for paid accounts."]);
        p.lines[1] = make_line(1, 2.72, 5., "Only for paid accounts.");
        p.dials.edit_mode = "light".into();
        direct_project(&mut p).unwrap();
        assert_eq!(p.timeline.len(), 1);
        let mut q = editorial_project(&[
            "Click export on the report.",
            "Payroll saves hours every week.",
        ]);
        direct_project(&mut q).unwrap();
        assert_eq!(retained(&q), [0]);
    }

    #[test]
    fn production_chatter_stays_out_of_continuations_and_fallbacks() {
        let mut p = editorial_project(&["Click export on the report", "Thanks for watching."]);
        direct_project(&mut p).unwrap();
        assert_eq!(retained(&p), [0]);
        let mut q = editorial_project(&[
            "Off the record the price changed.",
            "Scheduling is coming soon.",
        ]);
        direct_project(&mut q).unwrap();
        assert_eq!(retained(&q), [1]);
    }

    #[test]
    fn brief_match_beats_unrelated_action_and_result() {
        let mut p = editorial_project(&[
            "Click the report.",
            "This saves hours.",
            "Scheduling is available.",
        ]);
        p.story.brief = "Scheduling".into();
        p.story.changes.insert(0, vec![0.1, 0.2, 0.4]);
        direct_project(&mut p).unwrap();
        assert_eq!(retained(&p), [2]);
        assert!(!same_take(
            "The plan costs $150 today.",
            "The plan costs not $150 today."
        ));
    }

    #[test]
    fn cleanup_does_not_apply_editorial_filters() {
        let mut p = editorial_project(&[
            "Welcome back to the demo.",
            "Click the share button.",
            "Thanks for watching.",
        ]);
        p.story.mode = "cleanup".into();
        direct_project(&mut p).unwrap();
        assert_eq!(retained(&p), [0, 1, 2]);
    }
    #[test]
    fn longer_brief_grows_a_passage_around_the_action() {
        let mut p = Project::default();
        let mut clip = base_clip();
        clip.duration = 130.;
        p.clips.push(clip);
        p.story.mode = "demo".into();
        p.story.limit = 30;
        p.story.changes.insert(0, vec![52., 53., 54.]);
        p.lines = [
            "Start with a sales report.",
            "Select the date range.",
            "Choose the current fiscal year.",
            "Check the totals for this year.",
            "Read the summary.",
            "Click export for the sales report.",
            "The completed file appears here.",
            "Review the downloaded data.",
            "Send the report to the team.",
            "The team can review the report.",
            "A copy is available for later.",
            "Thanks for watching.",
        ]
        .into_iter()
        .enumerate()
        .map(|(id, text)| make_line(id, id as f64 * 10., id as f64 * 10. + 9.8, text))
        .collect();
        direct_project(&mut p).unwrap();
        let short = p.timeline.last().unwrap().timeline_end;
        p.story.limit = 90;
        direct_project(&mut p).unwrap();
        let long = p.timeline.last().unwrap().timeline_end;
        assert!(
            short <= 30. && long > 70. && long <= 90.,
            "short {short} long {long}"
        );
        assert!(p.lines[5].keep && !p.lines[11].keep);
        p.story.pinned = vec![5, 7];
        p.lines[7].keep = false;
        p.director_cache_hash.clear();
        direct_project(&mut p).unwrap();
        assert_eq!(p.timeline[0].line_id, 5);
        assert!(!p.lines[7].keep);
    }

    #[test]
    fn explicit_ranges_have_no_implicit_handles() {
        let mut p = Project::default();
        let mut clip = base_clip();
        clip.duration = 238.;
        p.clips.push(clip);
        p.silences = vec![(0., 0.46), (3., 4.), (87.3, 89.36), (105.9, 106.3)];
        p.lines = vec![
            make_line(0, 82.8, 87.2, "First"),
            make_line(1, 98.23, 105.33, "Second"),
        ];
        for line in &mut p.lines {
            line.words.clear();
        }
        rebuild_timeline(&mut p).unwrap();
        assert_eq!(p.timeline.len(), 2);
        assert_eq!(p.timeline[0].source_start, 82.8);
        assert_eq!(p.timeline[1].source_end, 105.33);
        assert!((p.timeline[1].timeline_end - 11.5).abs() < 1e-6);
    }

    #[test]
    fn missing_punctuation_cannot_double_the_target() {
        let mut p = Project::default();
        let mut c = base_clip();
        c.duration = 120.;
        p.clips.push(c);
        p.story.mode = "demo".into();
        p.story.limit = 45;
        p.lines = (0..20)
            .map(|i| {
                make_line(
                    i,
                    i as f64 * 5.,
                    i as f64 * 5. + 4.9,
                    &format!("The report shows item {i}"),
                )
            })
            .collect();
        p.story.changes.insert(0, vec![1., 2., 3.]);
        direct_project(&mut p).unwrap();
        assert!(p.timeline.last().unwrap().timeline_end <= 45.1);
    }

    #[test]
    fn quiet_wait_needs_silence_and_no_interaction() {
        let mut p = Project::default();
        p.clips.push(base_clip());
        p.story.mode = "demo".into();
        p.story.screen.waits = true;
        p.story.changes.insert(0, vec![]);
        p.lines = vec![make_line(0, 1., 7., "Upload complete.")];
        p.lines[0].words[0].end = 2.;
        p.lines[0].words[1].start = 6.;
        rebuild_timeline(&mut p).unwrap();
        assert_eq!(p.timeline.len(), 1);
        p.story.silences.insert(0, vec![(2., 6.)]);
        rebuild_timeline(&mut p).unwrap();
        assert_eq!(p.timeline.len(), 2);
        assert_eq!(p.story.cues.len(), 2);
        assert!(p.timeline[1].timeline_end < 3.);
        p.story.pinned.push(0);
        rebuild_timeline(&mut p).unwrap();
        assert_eq!(p.timeline.len(), 1);
        p.story.pinned.clear();
        p.story.activity.insert(0, vec![[3., 0.3, 0.4]]);
        rebuild_timeline(&mut p).unwrap();
        assert_eq!(p.timeline.len(), 1);
    }

    #[test]
    fn pins_keep_later_conditions_but_never_restore_manual_removals() {
        let mut p = Project::default();
        p.clips.push(base_clip());
        p.story.mode = "demo".into();
        p.story.limit = 3;
        p.story.pinned.push(0);
        p.lines = vec![
            make_line(0, 1., 5., "You can share the link."),
            make_line(1, 5.1, 8., "Only when your admin approves."),
            make_line(2, 8.1, 10., "Except for shared folders."),
        ];
        p.lines[2].keep = false;
        p.lines[2].cut_reason = "manual".into();
        direct_project(&mut p).unwrap();
        assert!(p.lines[0].keep && p.lines[1].keep && !p.lines[2].keep);
    }

    #[test]
    fn parallel_phrasing_is_not_a_retake() {
        let mut p = Project::default();
        p.clips.push(base_clip());
        p.lines = vec![
            make_line(0, 1., 4., "I got one of the first personal computers."),
            make_line(1, 4.5, 7., "I got one of the first cell phones."),
            make_line(2, 8., 10., "I got one of the first internet connections."),
            make_line(3, 11., 13., "You can change it later."),
            make_line(4, 14., 16., "You can not change it later."),
        ];
        direct_project(&mut p).unwrap();
        assert!(p.lines.iter().all(|l| l.keep));
    }

    #[test]
    fn demo_keeps_context_and_respects_pins_after_reselection() {
        let mut p = Project::default();
        p.clips.push(base_clip());
        p.story.mode = "demo".into();
        p.story.limit = 15;
        p.story.changes.insert(0, vec![6., 7., 8.]);
        p.lines = vec![
            make_line(0, 0., 3., "Welcome back to another tutorial."),
            make_line(1, 5., 9., "Click to export a report."),
            make_line(2, 11., 14., "Only if your plan includes export."),
            make_line(3, 16., 20., "We might add charts next year."),
        ];
        direct_project(&mut p).unwrap();
        assert_eq!(
            p.lines.iter().map(|l| l.keep).collect::<Vec<_>>(),
            [false, true, true, false]
        );
        p.lines[1].words[0].text = "Tap".into();
        p.lines[2].keep = false;
        p.story.pinned = vec![1, 2];
        p.story.mode = "cleanup".into();
        direct_project(&mut p).unwrap();
        assert_eq!(p.lines[1].words[0].text, "Tap");
        assert!(!p.lines[2].keep);
    }

    #[test]
    fn file_join_uses_outgoing_bounds_and_separate_silence_maps() {
        let mut p = Project::default();
        let mut a = base_clip();
        a.duration = 5.184;
        let mut b = base_clip();
        b.id = 1;
        b.duration = 7.488;
        p.clips = vec![a, b];
        p.story.silences.insert(0, vec![(0., 0.4)]);
        p.story.silences.insert(1, vec![(0., 1.55)]);
        p.lines = vec![
            make_line(0, 1., 5.18, "First scene."),
            make_line(1, 1.6, 6.8, "Next scene."),
        ];
        p.lines[1].clip_id = 1;
        rebuild_timeline(&mut p).unwrap();
        assert!(p.timeline[0].source_end <= 5.184);
        assert!(p.timeline[1].source_start >= 1.42);
        assert!((p.source_duration - 12.672).abs() < 0.0001);
    }
}
