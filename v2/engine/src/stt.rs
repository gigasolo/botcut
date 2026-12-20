use crate::edl::Word;
use crate::json;
use std::env;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct TranscriptSegment {
    pub measured: bool,
    pub start: f64,
    pub end: f64,
    pub text: String,
    pub words: Vec<Word>,
}

/// Align plain text words proportionally across VAD speech intervals.
pub fn align_text_to_speech(text: &str, speech_segments: &[(f64, f64)]) -> Vec<TranscriptSegment> {
    let raw_words: Vec<&str> = text.split_whitespace().collect();
    if raw_words.is_empty() {
        return vad_fallback_segments(speech_segments);
    }
    if speech_segments.is_empty() {
        let dur = (raw_words.len() as f64 * 0.35).max(1.0);
        let step = dur / raw_words.len() as f64;
        let words = raw_words
            .iter()
            .enumerate()
            .map(|(i, w)| Word {
                text: (*w).to_string(),
                start: i as f64 * step,
                end: (i + 1) as f64 * step,
                cut: false,
                cut_reason: String::new(),
            })
            .collect();
        return vec![TranscriptSegment {
            measured: false,
            start: 0.0,
            end: dur,
            text: raw_words.join(" "),
            words,
        }];
    }

    let total_speech: f64 = speech_segments.iter().map(|(s, e)| (e - s).max(0.05)).sum();
    let mut out = Vec::with_capacity(speech_segments.len());
    let mut word_idx = 0usize;
    let mut elapsed = 0.;

    for (seg_i, &(s, e)) in speech_segments.iter().enumerate() {
        let seg_dur = (e - s).max(0.05);
        let remaining_words = raw_words.len().saturating_sub(word_idx);
        if remaining_words == 0 {
            break;
        }
        // Cumulative rounding avoids accumulating a word of drift per pause.
        elapsed += seg_dur;
        let boundary = if seg_i + 1 == speech_segments.len() {
            raw_words.len()
        } else {
            (raw_words.len() as f64 * elapsed / total_speech).round() as usize
        };
        let take = boundary.saturating_sub(word_idx).min(remaining_words);
        if take == 0 {
            continue;
        }
        let chunk = &raw_words[word_idx..word_idx + take];
        word_idx += take;

        let step = seg_dur / chunk.len() as f64;
        let words = chunk
            .iter()
            .enumerate()
            .map(|(i, w)| Word {
                text: (*w).to_string(),
                start: s + i as f64 * step,
                end: s + (i + 1) as f64 * step,
                cut: false,
                cut_reason: String::new(),
            })
            .collect();

        out.push(TranscriptSegment {
            measured: false,
            start: s,
            end: e,
            text: chunk.join(" "),
            words,
        });
    }
    out
}

pub fn vad_fallback_segments(speech_segments: &[(f64, f64)]) -> Vec<TranscriptSegment> {
    speech_segments
        .iter()
        .enumerate()
        .map(|(i, &(s, e))| {
            let label = format!("Speech segment {}", i + 1);
            let toks: Vec<&str> = label.split_whitespace().collect();
            let step = (e - s).max(0.1) / toks.len() as f64;
            let words = toks
                .iter()
                .enumerate()
                .map(|(wi, w)| Word {
                    text: (*w).to_string(),
                    start: s + wi as f64 * step,
                    end: s + (wi + 1) as f64 * step,
                    cut: false,
                    cut_reason: String::new(),
                })
                .collect();
            TranscriptSegment {
                measured: false,
                start: s,
                end: e,
                text: label,
                words,
            }
        })
        .collect()
}

fn group_words_into_segments(words: Vec<Word>) -> Vec<TranscriptSegment> {
    if words.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut cur: Vec<Word> = Vec::new();
    for w in words {
        if let Some(prev) = cur.last() {
            let gap = w.start - prev.end;
            let ends_sentence =
                prev.text.ends_with('.') || prev.text.ends_with('?') || prev.text.ends_with('!');
            if gap > 0.55 || (ends_sentence && cur.len() >= 10) || cur.len() >= 28 {
                let s = cur.first().map(|x| x.start).unwrap_or(0.0);
                let e = cur.last().map(|x| x.end).unwrap_or(s + 0.1);
                let text = cur
                    .iter()
                    .map(|x| x.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                out.push(TranscriptSegment {
                    measured: true,
                    start: s,
                    end: e,
                    text,
                    words: cur,
                });
                cur = Vec::new();
            }
        }
        cur.push(w);
    }
    if !cur.is_empty() {
        let s = cur.first().map(|x| x.start).unwrap_or(0.0);
        let e = cur.last().map(|x| x.end).unwrap_or(s + 0.1);
        let text = cur
            .iter()
            .map(|x| x.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        out.push(TranscriptSegment {
            measured: true,
            start: s,
            end: e,
            text,
            words: cur,
        });
    }
    out
}

pub fn parse_whisper_json(
    raw: &str,
    speech_segments: &[(f64, f64)],
) -> Option<Vec<TranscriptSegment>> {
    let val = json::parse(raw).ok()?;

    // Case 0: Top-level "words" array with no "segments" (e.g. xAI /v1/stt grok-voice-transcribe-2.0)
    if val.get_array("segments").is_none() {
        if let Some(w_arr) = val.get_array("words") {
            let words: Vec<Word> = w_arr
                .iter()
                .filter_map(|w| {
                    let t = w
                        .get_str("text")
                        .or_else(|| w.get_str("word"))
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    if t.is_empty() {
                        return None;
                    }
                    let s = w.get_f64("start").unwrap_or(0.0);
                    let e = w.get_f64("end").unwrap_or(s + 0.15).max(s + 0.02);
                    Some(Word {
                        text: t,
                        start: s,
                        end: e,
                        cut: false,
                        cut_reason: String::new(),
                    })
                })
                .collect();
            if !words.is_empty() {
                let mut groups = group_words_into_segments(words);
                if w_arr
                    .iter()
                    .any(|w| w.get_f64("start").is_none() || w.get_f64("end").is_none())
                {
                    for g in &mut groups {
                        g.measured = false;
                    }
                }
                return Some(groups);
            }
        }
    }

    // Case 1: Whisper verbose_json with segments + optional words
    if let Some(segs) = val.get_array("segments") {
        let mut all_words: Vec<Word> = Vec::new();
        if let Some(words_arr) = val.get_array("words") {
            for w in words_arr {
                let text = w
                    .get_str("word")
                    .or_else(|| w.get_str("text"))
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if !text.is_empty() {
                    all_words.push(Word {
                        text,
                        start: w.get_f64("start").unwrap_or(0.0),
                        end: w.get_f64("end").unwrap_or(0.0),
                        cut: false,
                        cut_reason: String::new(),
                    });
                }
            }
        }

        let mut out = Vec::new();
        for seg in segs {
            let s = seg.get_f64("start").unwrap_or(0.0);
            let e = seg.get_f64("end").unwrap_or(s + 0.5);
            let text = seg.get_str("text").unwrap_or("").trim().to_string();
            if text.is_empty() {
                continue;
            }
            let mut words: Vec<Word> = if let Some(wa) = seg.get_array("words") {
                wa.iter()
                    .filter_map(|w| {
                        let t = w
                            .get_str("word")
                            .or_else(|| w.get_str("text"))
                            .unwrap_or("")
                            .trim()
                            .to_string();
                        if t.is_empty() {
                            None
                        } else {
                            Some(Word {
                                text: t,
                                start: w.get_f64("start").unwrap_or(s),
                                end: w.get_f64("end").unwrap_or(e),
                                cut: false,
                                cut_reason: String::new(),
                            })
                        }
                    })
                    .collect()
            } else {
                all_words
                    .iter()
                    .filter(|w| w.start >= s - 0.05 && w.end <= e + 0.05)
                    .cloned()
                    .collect()
            };

            let measured = !words.is_empty()
                && seg
                    .get_array("words")
                    .or_else(|| val.get_array("words"))
                    .is_some_and(|ws| {
                        ws.iter()
                            .all(|w| w.get_f64("start").is_some() && w.get_f64("end").is_some())
                    });
            if words.is_empty() {
                let toks: Vec<&str> = text.split_whitespace().collect();
                let step = (e - s).max(0.1) / toks.len().max(1) as f64;
                words = toks
                    .iter()
                    .enumerate()
                    .map(|(i, w)| Word {
                        text: (*w).to_string(),
                        start: s + i as f64 * step,
                        end: s + (i + 1) as f64 * step,
                        cut: false,
                        cut_reason: String::new(),
                    })
                    .collect();
            }

            out.push(TranscriptSegment {
                measured,
                start: s,
                end: e,
                text,
                words,
            });
        }
        if !out.is_empty() {
            return Some(out);
        }
    }

    // Case 2: JSON with top-level "text" only
    if let Some(text) = val.get_str("text") {
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            return Some(align_text_to_speech(trimmed, speech_segments));
        }
    }
    None
}

fn superwhisper_json(args: &[&std::ffi::OsStr]) -> Option<serde_json::Value> {
    let out = Command::new("timeout")
        .arg("--foreground")
        .args(["-k", "3", "120", "superwhisper"])
        .args(args)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    serde_json::from_slice(&out.stdout).ok()
}

fn try_superwhisper(
    wav_path: &Path,
    speech_segments: &[(f64, f64)],
) -> Option<Vec<TranscriptSegment>> {
    // The Linux CLI queues a job. Never consume an unrelated last dictation.
    let status = superwhisper_json(&["status".as_ref()])?;
    if status["phase"] != "idle" {
        return None;
    }
    // Recheck at the boundary. A user may have changed providers while the
    // input was being decoded. Never silently upgrade offline consent.
    if let Ok(expected) = std::env::var("BOTCUT_SW_ROUTE") {
        let current = superwhisper_json(&["models".as_ref(), "show".as_ref()]);
        let mode = current
            .as_ref()
            .and_then(|v| v["processing"].as_str())
            .unwrap_or("unknown");
        if expected.is_empty() || (expected != "unknown" && mode != expected) {
            return None;
        }
    }
    let result = superwhisper_json(&["transcribe".as_ref(), wav_path.as_os_str()])?;
    if result["ok"] == false {
        return None;
    }
    let Some(id) = result["session_id"].as_u64() else {
        return parse_whisper_json(&result.to_string(), speech_segments);
    };
    let deadline = Instant::now() + Duration::from_secs(600);
    while Instant::now() < deadline {
        thread::sleep(Duration::from_millis(500));
        let state = superwhisper_json(&["status".as_ref()])?;
        if state["session_id"] != id {
            return None;
        }
        let last = &state["last"];
        if last["session_id"] == id {
            let text = last["raw"]
                .as_str()
                .or_else(|| last["text"].as_str())?
                .trim();
            if text.is_empty() {
                return None;
            }
            let aligned = align_text_to_speech(text, speech_segments);
            return Some(group_words_into_segments(
                aligned.into_iter().flat_map(|s| s.words).collect(),
            ));
        }
        if state["phase"] == "idle" {
            return None;
        }
    }
    None
}

fn try_xai(wav_path: &Path, speech_segments: &[(f64, f64)]) -> Option<Vec<TranscriptSegment>> {
    let api_key = env::var("XAI_API_KEY").ok()?;
    if api_key.trim().is_empty() {
        return None;
    }
    // Convert to compact 16 kHz mono FLAC for fast upload to xAI /v1/stt
    let flac_path = wav_path.with_extension("16k.flac");
    let flac_ok = Command::new("ffmpeg")
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-i",
            &wav_path.to_string_lossy(),
            "-ac",
            "1",
            "-ar",
            "16000",
            "-c:a",
            "flac",
            &flac_path.to_string_lossy(),
        ])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let upload_path = if flac_ok && flac_path.exists() {
        flac_path.as_path()
    } else {
        wav_path
    };
    let out = {
        use std::io::Write;
        use std::process::Stdio;
        let mut child = Command::new("curl")
            .args([
                "-sS",
                "--max-time",
                "180",
                "-X",
                "POST",
                "https://api.x.ai/v1/stt",
                "-H",
                "@-",
                "-F",
                "model=grok-voice-transcribe-2.0",
                "-F",
                "language=en",
                "-F",
                "filler_words=true",
                "-F",
                &format!("file=@{}", upload_path.display()),
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .ok()?;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = writeln!(stdin, "Authorization: Bearer {}", api_key.trim());
        }
        child.wait_with_output().ok()?
    };
    if !out.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    parse_whisper_json(&stdout, speech_segments)
}

fn try_local_faster_whisper(
    wav_path: &Path,
    speech_segments: &[(f64, f64)],
) -> Option<Vec<TranscriptSegment>> {
    let script = r#"
import json, sys, os
from faster_whisper import WhisperModel
import glob
models = glob.glob(os.path.expanduser("~/.cache/huggingface/hub/models--Systran--faster-*/snapshots/*/model.bin"))
cached = next((os.path.dirname(x) for x in sorted(models) if os.path.exists(x)), "base")
model_path = os.getenv("BOTCUT_WHISPER_MODEL",cached)
model = WhisperModel(model_path, device="cpu", compute_type="int8",cpu_threads=6,local_files_only=True)
segs, _ = model.transcribe(sys.argv[1], word_timestamps=True, language="en" if "distil" in model_path else None, beam_size=2)
out = []
for s in segs:
    words = [{"word": w.word.strip(), "start": w.start, "end": w.end} for w in (s.words or [])]
    out.append({"start": s.start, "end": s.end, "text": s.text.strip(), "words": words})
print(json.dumps({"segments": out}))
"#;
    let python = env::var_os("BOTCUT_PYTHON")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            env::current_exe()
                .ok()?
                .ancestors()
                .nth(4)
                .map(|dir| dir.join(".venv/bin/python"))
                .filter(|p| p.is_file())
        })
        .unwrap_or_else(|| "python3".into());
    let out = Command::new(python)
        .env("HF_HUB_OFFLINE", "1")
        .args(["-c", script])
        .arg(wav_path)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    parse_whisper_json(&stdout, speech_segments)
}

/// Pluggable transcription:
/// - "superwhisper" | "xai" | "local" | "auto"
/// Always succeeds via VAD-segment fallback when offline or no STT backend is installed.
pub fn transcribe(
    wav_path: &Path,
    backend: &str,
    speech_segments: &[(f64, f64)],
) -> (String, Vec<TranscriptSegment>) {
    match backend {
        "superwhisper" => {
            if let Some(s) = try_superwhisper(wav_path, speech_segments) {
                return ("superwhisper".to_string(), s);
            }
            ("vad".to_string(), vad_fallback_segments(speech_segments))
        }
        "xai" => {
            if let Some(s) = try_xai(wav_path, speech_segments) {
                return ("xai".to_string(), s);
            }
            ("vad".to_string(), vad_fallback_segments(speech_segments))
        }
        "vad" => ("vad".to_string(), vad_fallback_segments(speech_segments)),
        _ => {
            if let Some(s) = try_local_faster_whisper(wav_path, speech_segments) {
                return ("local".to_string(), s);
            }
            ("vad".to_string(), vad_fallback_segments(speech_segments))
        }
    }
}
