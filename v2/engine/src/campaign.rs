// Each package belongs to one displayed revision. Only the completed
// directory crosses the studio publication gate.
use crate::{director, edl::Project, events, export, screen, storage, story};
use rustix::fs::{renameat_with, RenameFlags, CWD};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};

fn copy(p: &Project) -> (String, String) {
    let clean = |s: &str, n| {
        s.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(n)
            .collect::<String>()
    };
    let cues = &p.story.cues;
    let title = if !p.story.headline.trim().is_empty() {
        clean(&p.story.headline, 64)
    } else if cues.is_empty() {
        format!(
            "V{} · {:.1} seconds",
            p.cut_id,
            p.timeline.last().unwrap().timeline_end
        )
    } else {
        clean(
            &cues
                .iter()
                .take(2)
                .map(|c| c.text.as_str())
                .collect::<Vec<_>>()
                .join(" "),
            58,
        )
    };
    let full_speech = clean(
        &cues
            .iter()
            .map(|c| c.text.as_str())
            .collect::<Vec<_>>()
            .join(" "),
        900,
    );
    let mut text = format!("Suggested title\n{title}\n");
    if full_speech.is_empty() {
        text.push_str("\nNo timed speech. Write a description after watching the clip.\n")
    } else {
        // Group spoken sentences for cleaner, human-readable social copy instead of blind slices
        let sentences: Vec<String> = full_speech
            .split_inclusive(['.', '!', '?'])
            .map(|s| s.trim().to_string())
            .filter(|s| s.chars().count() >= 8)
            .collect();
        let hook = sentences
            .first()
            .cloned()
            .unwrap_or_else(|| clean(&cues[0].text, 110));
        let body = if sentences.len() > 1 {
            sentences[1..].iter().take(4).cloned().collect::<Vec<_>>().join(" ")
        } else {
            full_speech
                .strip_prefix(&hook)
                .unwrap_or(&full_speech)
                .trim()
                .to_string()
        };
        let x_post = if !p.story.headline.trim().is_empty() {
            clean(&format!("{} — {}", p.story.headline.trim(), hook), 240)
        } else {
            clean(&hook, 240)
        };
        let length = p.timeline.last().unwrap().timeline_end.ceil() as usize;
        text += &format!(
            "\nLinkedIn draft\n{hook}\n\n{body}\n\nX draft\n{x_post}\n\nYouTube description\nIn {length}s: {title}\n\n{full_speech}\n\nChapters\n"
        );
        // Semantic chapters aligned to real timeline shot/beat boundaries (minimum 4s spacing)
        let mut last_chapter = -10.0f64;
        for (i, seg) in p.timeline.iter().enumerate() {
            let t = if i == 0 { 0.0 } else { seg.timeline_start };
            if i == 0 || t - last_chapter >= 4.0 {
                let label = if !seg.label.trim().is_empty() {
                    clean(&seg.label, 56)
                } else {
                    format!("Part {}", i + 1)
                };
                let sec = t.floor() as usize;
                text += &format!("{:02}:{:02} {label}\n", sec / 60, sec % 60);
                last_chapter = t;
            }
        }
    }
    (title, text)
}
fn images(dir: &Path, name: &str, seconds: f64, accent: &str) -> Result<(), String> {
    let thumb = format!("{name}-thumbnail.jpg");
    let mp4 = dir.join(format!("{name}.mp4"));
    // Sample up to 5 points across the clip and pick the sharpest frame (avoiding mid-motion blur)
    let mut best_ts = (seconds * 0.35).min(1.5).max(0.1);
    let mut best_sharp = -1.0f64;
    if seconds >= 1.2 {
        for frac in [0.15, 0.32, 0.50, 0.68, 0.82] {
            let ts = (seconds * frac).clamp(0.1, (seconds - 0.1).max(0.1));
            let s = crate::media::measure_frame_sharpness(&mp4, ts);
            if s > best_sharp {
                best_sharp = s;
                best_ts = ts;
            }
        }
    }
    let run = |args: &[&str]| -> Result<(), String> {
        let status = Command::new("ffmpeg")
            .current_dir(dir)
            .args(["-nostdin", "-v", "error"])
            .args(args)
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() {
            return Err("Cannot create campaign images".into());
        }
        Ok(())
    };
    run(&[
        "-ss",
        &format!("{best_ts:.3}"),
        "-i",
        &format!("{name}.mp4"),
        "-frames:v",
        "1",
        "-q:v",
        "2",
        "-update",
        "1",
        &thumb,
    ])?;
    let color = match accent {
        "mint" => "0x8AF5B4",
        "sky" => "0x8DE3FF",
        "gold" => "0xFFD500",
        _ => "white",
    };
    run(&["-i",&thumb,"-vf",&format!("drawbox=color=black@0.60:t=fill,drawtext=textfile=title.txt:expansion=none:fontsize=min(w\\,h)/22:fontcolor={color}:x=(w-text_w)/2:y=(h-text_h)/2:line_spacing=10"),"-frames:v","1","-update","1",&format!("{name}-title.png")])
}
pub fn run(args: &[String]) -> Result<(), String> {
    let file = crate::abs_path(Path::new(args.first().ok_or("Choose a project")?));
    let (cache, _lock) = storage::workspace(&file)?;
    let hash = format!(
        "{:x}",
        Sha256::digest(fs::read(&file).map_err(|e| e.to_string())?)
    );
    let mut opts = &args[1..];
    if opts.first().is_some_and(|v| v == "--revision") {
        crate::verify_revision(&file, opts.get(1).ok_or("Missing revision")?)?;
        opts = &opts[2..];
    }
    if opts.len() < 2
        || opts[0] != "--out"
        || opts[2..]
            .iter()
            .any(|v| !matches!(v.as_str(), "--pack" | "--captions" | "--reviewed-masks"))
    {
        return Err("Use campaign FILE --out NEW_FOLDER [--pack] [--captions]".into());
    }
    let dest = crate::abs_path(Path::new(&opts[1]));
    if dest.symlink_metadata().is_ok() {
        return Err("Choose a new campaign folder".into());
    }
    let has = |key: &str| opts[2..].iter().any(|v| v == key);
    let mut base = Project::load(&file)?;
    base.saved_cuts.clear();
    if base.story.sources.is_empty() || base.timeline.is_empty() {
        return Err("Rebuild this cut first.".into());
    }
    storage::check_sources(&mut base)?;
    if base.story.screen.redact && (has("--pack") || !has("--reviewed-masks")) {
        return Err("Only the reviewed masked version can be packaged.".into());
    }
    screen::verify(&base)?;
    let parent = dest.parent().ok_or("Choose a folder")?;
    let stage = std::env::var_os("BOTCUT_STAGE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| parent.to_owned());
    let tmp = tempfile::Builder::new()
        .prefix(".botcut-package-")
        .tempdir_in(stage)
        .map_err(|e| e.to_string())?;
    let targets: &[u32] = if has("--pack") {
        &[15, 30, 60, 90, 0]
    } else {
        &[0]
    };
    let mut report = format!(
        "Campaign from V{}\nReview captions, crops and draft copy before sharing.\n",
        base.cut_id
    );
    for (i, &seconds) in targets.iter().enumerate() {
        let mut p = base.clone();
        let mut variant = "current".to_owned();
        if has("--pack") {
            variant = if seconds == 0 {
                "full".into()
            } else {
                format!("{seconds}s")
            };
            events::stage(&format!("Selecting {variant}"));
            p.story.ranker = "local".into();
            p.story.mode = if seconds == 0 { "cleanup" } else { "demo" }.into();
            if seconds > 0 {
                p.story.limit = seconds
            }
            p.director_cache_hash.clear();
            director::direct_with_provider(&mut p, false)?;
        }
        if p.timeline.is_empty() {
            return Err(format!("No safe selection for {variant}"));
        }
        story::compile(&mut p)?;
        story::finish(&mut p, &cache)?;
        let actual = p.timeline.last().unwrap().timeline_end;
        report += &format!(
            "\n{variant} · {actual:.2}s {}\n",
            if seconds > 0 && actual > seconds as f64 + 0.001 {
                "(over target)"
            } else {
                ""
            }
        );
        let dir = tmp.path().join(&variant);
        let write =
            |name: &str, data: String| fs::write(dir.join(name), data).map_err(|e| e.to_string());
        fs::create_dir(&dir).map_err(|e| e.to_string())?;
        let (title, drafts) = copy(&p);
        write("drafts.txt", drafts)?;
        let mut lines = String::new();
        let mut width = 0;
        for word in title.split_whitespace() {
            let n = word.chars().count();
            if width > 0 && width + n + 1 > 22 {
                lines.push('\n');
                width = 0;
            } else if width > 0 {
                lines.push(' ');
                width += 1;
            }
            lines.push_str(word);
            width += n;
        }
        write("title.txt", lines)?;
        for (j, (name, size)) in [
            ("wide", (1920, 1080)),
            ("square", (1080, 1080)),
            ("vertical", (1080, 1920)),
        ]
        .into_iter()
        .enumerate()
        {
            events::emit(
                "variant",
                &format!("{variant} · {name}"),
                i * 3 + j + 1,
                targets.len() * 3,
            );
            export::render(
                &p,
                &cache,
                &dir.join(format!("{name}.mp4")),
                has("--captions"),
                false,
                Some(size),
                j == 0,
            )?;
            events::stage("Preparing thumbnail and title card");
            images(&dir, name, actual, &p.story.accent)?;
        }
    }
    fs::write(tmp.path().join("campaign.txt"), report).map_err(|e| e.to_string())?;
    events::publish("Saving campaign folder")?;
    storage::check_sources(&mut base)?;
    crate::verify_revision(&file, &hash)?;
    renameat_with(CWD, tmp.path(), CWD, &dest, RenameFlags::NOREPLACE)
        .map_err(|e| format!("Campaign not published. {e}"))?;
    Ok(())
}
