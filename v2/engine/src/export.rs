use crate::dsp;
use crate::edl::Project;
use crate::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;

fn look_filter(look: &str) -> &'static str {
    match look {
        "cinema" => {
            "eq=contrast=1.10:saturation=0.92:brightness=-0.02,colorbalance=rs=-0.02:gs=0.0:bs=0.04:rh=0.03:gh=0.01:bh=-0.02"
        }
        "social" => "eq=contrast=1.08:saturation=1.18:brightness=0.02",
        _ => "eq=contrast=1.02:saturation=1.03",
    }
}

fn fnv1a_hex(data: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in data.as_bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{:016x}", h)
}

pub fn master_audio(
    mixed_wav: &Path,
    mastered_wav: &Path,
    audio_polish: f64,
) -> Result<(), String> {
    crate::events::stage("Leveling speech");
    let polish = audio_polish.clamp(0.0, 1.0);
    let pre_chain = if polish > 0.05 {
        let ratio = 1.5 + 2.0 * polish;
        format!(
            "highpass=f=70,acompressor=threshold=-20dB:ratio={:.2}:attack=10:release=120,alimiter=limit=0.95",
            ratio
        )
    } else {
        "anull".to_string()
    };

    // Pass 1: measure loudnorm stats
    let pass1_filter = format!(
        "{},loudnorm=I=-16:TP=-1.5:LRA=11:print_format=json",
        pre_chain
    );
    let p1 = Command::new("ffmpeg")
        .args(["-hide_banner", "-i"])
        .arg(mixed_wav)
        .args(["-af", &pass1_filter, "-f", "null", "-"])
        .output()
        .map_err(|e| format!("ffmpeg loudnorm pass 1 failed: {}", e))?;

    let stderr = String::from_utf8_lossy(&p1.stderr);
    let mut loudnorm_pass2 = "loudnorm=I=-16:TP=-1.5:LRA=11".to_string();

    if let (Some(start), Some(end)) = (stderr.rfind('{'), stderr.rfind('}')) {
        if end > start {
            if let Ok(stats) = json::parse(&stderr[start..=end]) {
                if let (Some(mi), Some(mtp), Some(mlra), Some(mthresh), Some(off)) = (
                    stats.get_str("input_i"),
                    stats.get_str("input_tp"),
                    stats.get_str("input_lra"),
                    stats.get_str("input_thresh"),
                    stats.get_str("target_offset"),
                ) {
                    if mi != "-inf" && mtp != "-inf" {
                        loudnorm_pass2 = format!(
                            "loudnorm=I=-16:TP=-1.5:LRA=11:measured_I={}:measured_TP={}:measured_LRA={}:measured_thresh={}:offset={}:linear=true",
                            mi, mtp, mlra, mthresh, off
                        );
                    }
                }
            }
        }
    }

    let pass2_filter = format!("{},{}", pre_chain, loudnorm_pass2);
    let p2 = Command::new("ffmpeg")
        .args(["-y", "-hide_banner", "-loglevel", "error", "-i"])
        .arg(mixed_wav)
        .args([
            "-af",
            &pass2_filter,
            "-ar",
            "48000",
            "-ac",
            "2",
            "-c:a",
            "pcm_s16le",
        ])
        .arg(mastered_wav)
        .output()
        .map_err(|e| format!("ffmpeg loudnorm pass 2 failed: {}", e))?;

    if !p2.status.success() {
        return Err(format!(
            "ffmpeg audio mastering failed: {}",
            String::from_utf8_lossy(&p2.stderr).trim()
        ));
    }
    Ok(())
}

fn format_ass_time(secs: f64) -> String {
    let s = secs.max(0.0);
    let h = (s / 3600.0) as u32;
    let m = ((s % 3600.0) / 60.0) as u32;
    let sec = s % 60.0;
    format!("{}:{:02}:{:05.2}", h, m, sec)
}

fn editorial_font() -> &'static str {
    static FONT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    FONT.get_or_init(|| {
        if let Ok(out) = Command::new("fc-list").args([":", "family"]).output() {
            let list = String::from_utf8_lossy(&out.stdout);
            for candidate in [
                "Inter",
                "IBM Plex Sans",
                "Adwaita Sans",
                "Liberation Sans",
                "Noto Sans",
            ] {
                if list.lines().any(|line| {
                    line.split(',')
                        .any(|part| part.trim().eq_ignore_ascii_case(candidate))
                }) {
                    return candidate.to_string();
                }
            }
        }
        "DejaVu Sans".to_string()
    })
}

fn ass_escape(s: &str) -> String {
    s.replace(['{', '}', '\\', '\n', '\r'], " ")
}

/// Build an ASS subtitle script for a single video span, with times relative to `span_t_start`.
/// Supports:
/// - Clean editorial typography (Inter / IBM Plex Sans)
/// - Format-aware safe margins (16% vertical for 9:16 social, 10% square, 6.5% landscape)
/// - Real karaoke phrase highlighting in `"words"` mode (active word highlighted inside its phrase)
/// - Optional Swiss top editorial headline/brand bar (`story.headline` / `story.brand_name`)
fn build_segment_ass(
    project: &Project,
    span_t_start: f64,
    span_t_end: f64,
    width: u32,
    height: u32,
    burn_captions: bool,
) -> Option<String> {
    let font = editorial_font();
    let is_vertical = height > width;
    let is_square = height == width;
    let height_for_text = height.min(width * 5 / 4);
    let bold = matches!(project.story.caption_style.as_str(), "bold" | "words");
    let accent_bgr = match project.story.accent.as_str() {
        "mint" => "B4F58A",
        "sky" => "FFE38D",
        "gold" => "00D5FF",
        _ => {
            if bold {
                "00D5FF"
            } else {
                "FFFFFF"
            }
        }
    };
    let primary_bgr = if project.story.caption_style == "words" {
        "FFFFFF"
    } else {
        accent_bgr
    };
    let font_size = ((height_for_text as f64) * if bold { 0.052 } else { 0.044 }).round() as u32;
    let margin_lr = ((width as f64) * 0.06).round() as u32;
    let margin_v = if is_vertical {
        ((height as f64) * 0.16).round() as u32
    } else if is_square {
        ((height as f64) * 0.10).round() as u32
    } else if !project.story.headline.is_empty() || !project.story.brand_name.is_empty() {
        ((height as f64) * 0.032).round() as u32
    } else {
        ((height as f64) * 0.065).round() as u32
    };
    let span_dur = (span_t_end - span_t_start).max(0.05);

    let mut events = String::new();

    // Optional clean Swiss top headline / brand bar across the video (matches reference framing)
    let has_header =
        !project.story.headline.trim().is_empty() || !project.story.brand_name.trim().is_empty();
    let bar_h = ((height as f64) * 0.068).round() as u32;
    let header_font_size = ((bar_h as f64) * 0.48).round().max(18.0) as u32;
    if has_header {
        let fade_tag = if span_t_start < 0.05 { "{\\fad(220,0)}" } else { "" };
        // Matte dark top strip (100% opaque so source chrome never ghosts through)
        events.push_str(&format!(
            "Dialogue: 1,{},{},HeaderBg,,0,0,0,,{{\\an7\\pos(0,0)\\p1\\c&H0D0D0F&\\alpha&H00&\\bord0\\shad0}}m 0 0 l {width} 0 l {width} {bar_h} l 0 {bar_h}{{\\p0}}\n",
            format_ass_time(0.0),
            format_ass_time(span_dur)
        ));
        let brand = ass_escape(project.story.brand_name.trim());
        let headline = ass_escape(project.story.headline.trim());
        let ty = bar_h / 2;
        if !brand.is_empty() {
            events.push_str(&format!(
                "Dialogue: 2,{},{},Header,,0,0,0,,{fade_tag}{{\\an4\\pos({},{ty})\\b1\\c&HFFFFFF&}}{brand}\n",
                format_ass_time(0.0),
                format_ass_time(span_dur),
                margin_lr / 2
            ));
        }
        if !headline.is_empty() {
            let align = if brand.is_empty() {
                format!("{{\\an5\\pos({},{ty})}}", width / 2)
            } else {
                format!("{{\\an6\\pos({},{ty})}}", width.saturating_sub(margin_lr / 2))
            };
            events.push_str(&format!(
                "Dialogue: 2,{},{},Header,,0,0,0,,{fade_tag}{align}{{\\b0\\c&HE8E8EC&}}{headline}\n",
                format_ass_time(0.0),
                format_ass_time(span_dur)
            ));
        }
    }

    if burn_captions {
        // When a studio frame header is present on landscape screen demos, add a clean matte bottom
        // caption strip so captions sit below app toolbars instead of colliding with UI buttons.
        if has_header && !is_vertical && !is_square {
            let cap_h = ((height as f64) * 0.095).round() as u32;
            let cap_y = height.saturating_sub(cap_h);
            events.push_str(&format!(
                "Dialogue: 1,{},{},HeaderBg,,0,0,0,,{{\\an7\\pos(0,{cap_y})\\p1\\c&H0D0D0F&\\alpha&H00&\\bord0\\shad0}}m 0 0 l {width} 0 l {width} {cap_h} l 0 {cap_h}{{\\p0}}\n",
                format_ass_time(0.0),
                format_ass_time(span_dur)
            ));
        }

        if project.story.caption_style == "words" && !project.story.word_cues.is_empty() {
            // Karaoke-style active-word highlight inside complete readable phrases!
            for cue in &project.story.cues {
                if cue.start >= span_t_end || cue.end <= span_t_start {
                    continue;
                }
                let phrase_words: Vec<&str> = cue.text.split_whitespace().collect();
                let matching: Vec<_> = project
                    .story
                    .word_cues
                    .iter()
                    .filter(|w| {
                        let mid = (w.start + w.end) * 0.5;
                        mid >= cue.start - 0.01 && mid <= cue.end + 0.01
                    })
                    .collect();
                if !matching.is_empty() {
                    let tokens: Vec<&str> = if matching.len() == phrase_words.len() {
                        phrase_words
                    } else {
                        matching.iter().map(|w| w.text.as_str()).collect()
                    };
                    for (active_idx, w) in matching.iter().enumerate() {
                        let ws = (w.start - span_t_start).clamp(0.0, span_dur);
                        let next_s = matching
                            .get(active_idx + 1)
                            .map(|nw| (nw.start - span_t_start).clamp(0.0, span_dur))
                            .unwrap_or_else(|| (cue.end - span_t_start).clamp(0.0, span_dur));
                        let we = next_s.max((w.end - span_t_start).clamp(0.0, span_dur));
                        if we <= ws {
                            continue;
                        }
                        let mut rendered = String::new();
                        for (wi, token) in tokens.iter().enumerate() {
                            if wi > 0 {
                                rendered.push(' ');
                            }
                            let esc = ass_escape(token);
                            if wi == active_idx {
                                rendered.push_str(&format!(
                                    "{{\\c&H00{accent_bgr}&\\fscx106\\fscy106}}{esc}{{\\c&H00FFFFFF&\\fscx100\\fscy100}}"
                                ));
                            } else {
                                rendered.push_str(&esc);
                            }
                        }
                        events.push_str(&format!(
                            "Dialogue: 3,{},{},Default,,0,0,0,,{}\n",
                            format_ass_time(ws),
                            format_ass_time(we),
                            rendered
                        ));
                    }
                    continue;
                }
                let start = (cue.start - span_t_start).clamp(0., span_dur);
                let end = (cue.end - span_t_start).clamp(0., span_dur);
                if end > start {
                    events.push_str(&format!(
                        "Dialogue: 3,{},{},Default,,0,0,0,,{}\n",
                        format_ass_time(start),
                        format_ass_time(end),
                        ass_escape(&cue.text)
                    ));
                }
            }
        } else {
            for cue in &project.story.cues {
                if cue.start >= span_t_end || cue.end <= span_t_start {
                    continue;
                }
                let start = (cue.start - span_t_start).clamp(0., span_dur);
                let end = (cue.end - span_t_start).clamp(0., span_dur);
                if end > start {
                    events.push_str(&format!(
                        "Dialogue: 3,{},{},Default,,0,0,0,,{}\n",
                        format_ass_time(start),
                        format_ass_time(end),
                        ass_escape(&cue.text)
                    ));
                }
            }
        }
    }

    if events.is_empty() {
        return None;
    }

    Some(format!(
        "[Script Info]\nScriptType: v4.00+\nPlayResX: {width}\nPlayResY: {height}\nWrapStyle: 2\n\n\
         [V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n\
         Style: Default,{font},{font_size},&H00{primary_bgr},&H00{accent_bgr},&H00121214,&H70000000,1,0,0,0,100,100,0,0,1,2.4,1.2,2,{margin_lr},{margin_lr},{margin_v},1\n\
         Style: Header,{font},{header_font_size},&H00FFFFFF,&H00FFFFFF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,0,0,5,0,0,0,1\n\
         Style: HeaderBg,{font},20,&H00000000,&H00000000,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,0,0,7,0,0,0,1\n\n\
         [Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n{events}"
    ))
}

#[derive(Debug, Clone)]
struct VideoRenderJob {
    reframe: bool,
    studio_frame: bool,
    has_header: bool,
    burn_captions: bool,
    color_filter: String,
    masks: Vec<[u32; 4]>,
    fade: bool,
    black: bool,
    hold: Option<String>,
    index: usize,
    src_path: PathBuf,
    video_start: f64,
    dur: f64,
    frames: usize,
    zoom: f64,
    eye_x: f64,
    eye_y: f64,
    kind: String,
    out_seg: PathBuf,
    ass_path: Option<PathBuf>,
}

fn build_video_jobs(
    project: &Project,
    render_dir: &Path,
    target_w: u32,
    target_h: u32,
    target_fps: f64,
    burn_captions: bool,
    encoder: &str,
    campaign: bool,
) -> Result<Vec<VideoRenderJob>, String> {
    let n = project.timeline.len();
    let mut jobs = Vec::with_capacity(n);

    // Round cumulative boundaries once, never each duration independently.
    let mut cursor = 0;
    for (idx, seg) in project.timeline.iter().enumerate() {
        let vclip = project
            .clip_by_id(seg.video_clip_id)
            .ok_or_else(|| format!("Missing video clip id {}", seg.video_clip_id))?;

        let end_frame = (seg.timeline_end * target_fps).round() as usize;
        let frames = end_frame.saturating_sub(cursor);
        if frames == 0 {
            continue;
        }
        cursor = end_frame;
        let v_start = seg.video_start;
        let v_dur = seg.video_end - seg.video_start;
        if v_start < 0. || seg.video_end > vclip.duration + 0.002 || v_dur <= 0. {
            return Err("Picture range outside source. Rebuild this cut.".into());
        }
        let span_t_start = seg.timeline_start;
        let span_t_end = seg.timeline_end;

        let has_header = !project.story.headline.trim().is_empty()
            || !project.story.brand_name.trim().is_empty();
        let ass_content = if burn_captions || has_header {
            build_segment_ass(
                project,
                span_t_start,
                span_t_end,
                target_w,
                target_h,
                burn_captions,
            )
        } else {
            None
        };
        let ass_hash = ass_content
            .as_deref()
            .map(fnv1a_hex)
            .unwrap_or_else(|| "nocap".to_string());

        let mtime = fs::metadata(&vclip.path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let key = format!(
            "{}|{}|{:.3}|{:.3}|{}x{}|{:.3}|{:.3}|{:.3}|{:.3}|{}|{}|{}",
            format!(
                "pts1-{}-{}-{}",
                vclip.path,
                crate::storage::identity(Path::new(&vclip.path))?,
                frames
            ),
            mtime,
            v_start,
            v_dur,
            target_w,
            target_h,
            target_fps,
            seg.zoom,
            seg.eye_x,
            seg.eye_y,
            project.dials.look,
            ass_hash,
            encoder
        );
        let masks = if project.story.screen.redact {
            project
                .story
                .screen
                .scans
                .get(&seg.id)
                .ok_or("Missing mask scan")?
                .boxes
                .clone()
        } else {
            vec![]
        };
        let fade = project.story.screen.fade && idx > 0 && v_dur >= 1.;
        let black = project.story.screen.black && v_dur >= 0.5;
        let hold = crate::joins::name(project, idx)?;
        // Reframe vertical & square outputs around tracked speaker eye or focused UI region
        // instead of letterboxing 16:9 inside black bars (while keeping masked or static full-screen
        // UI uncropped when no focal anchor exists).
        let has_focal_anchor = seg.zoom > 1.001
            || (seg.eye_x - 0.5).abs() > 0.02
            || (seg.eye_y - 0.5).abs() > 0.02;
        let reframe = campaign
            && target_h >= target_w
            && !project.story.screen.dissolve
            && !project.story.screen.redact
            && (has_focal_anchor || project.story.screen.frame);
        let studio_frame = target_w >= 1280
            && target_w > target_h
            && !reframe
            && !project.story.screen.redact
            && (project.story.screen.studio
                || (project.story.mode == "demo" && (burn_captions || has_header)));
        let color_filter = project
            .story
            .color_filters
            .get(&seg.video_clip_id)
            .cloned()
            .unwrap_or_default();
        if hold.as_ref() != project.story.screen.holds.get(&seg.id) {
            return Err("Rebuild this dissolve before exporting.".into());
        }
        use sha2::{Digest, Sha256};
        let seg_hash = format!(
            "{:x}",
            Sha256::digest(
                format!(
                    "screen-v7|{reframe}|{studio_frame}|{color_filter}|{key}|{masks:?}|{fade}|{black}|{hold:?}|{}|{}",
                    project.story.headline, project.story.brand_name
                )
                .as_bytes()
            )
        );
        let out_seg = render_dir.join(format!("span_{}.mp4", seg_hash));

        let ass_path = if let Some(ref content) = ass_content {
            let p = render_dir.join(format!("span_{}.ass", seg_hash));
            if !p.exists() {
                fs::write(&p, content)
                    .map_err(|e| format!("Failed to write segment ASS {}: {}", p.display(), e))?;
            }
            Some(p)
        } else {
            None
        };

        jobs.push(VideoRenderJob {
            reframe,
            studio_frame,
            has_header,
            burn_captions,
            color_filter,
            masks,
            fade,
            black,
            hold,
            index: idx,
            src_path: PathBuf::from(&vclip.path),
            video_start: v_start,
            dur: v_dur,
            frames,
            zoom: seg.zoom,
            eye_x: seg.eye_x,
            eye_y: seg.eye_y,
            kind: seg.kind.clone(),
            out_seg,
            ass_path,
        });
    }

    Ok(jobs)
}

// Read ffmpeg's measured frame count while a long span is still encoding.
// Retries (including GPU fallback) advance only past their previous high water mark.
fn encode(
    cmd: &mut Command,
    progress: &mut impl FnMut(usize),
) -> std::io::Result<std::process::Output> {
    use std::{
        io::{BufRead, BufReader},
        process::Stdio,
    };
    let mut child = cmd
        .args(["-nostdin", "-progress", "pipe:1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdout = child.stdout.take().unwrap();
    let wait = std::thread::spawn(move || child.wait_with_output());
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        if let Some(n) = line
            .strip_prefix("frame=")
            .and_then(|s| s.trim().parse().ok())
        {
            progress(n)
        }
    }
    wait.join()
        .map_err(|_| std::io::Error::other("Encoder stopped"))?
}
fn render_video_segment(
    progress: &mut impl FnMut(usize),
    job: &VideoRenderJob,
    target_w: u32,
    target_h: u32,
    target_fps: f64,
    look: &str,
    vaapi_device: &str,
    use_vaapi: bool,
) -> Result<(), String> {
    // Content-addressed cache hit
    if let Ok(meta) = fs::metadata(&job.out_seg) {
        if meta.len() > 1024 {
            return Ok(());
        }
    }

    let mut vf_parts = vec!["setpts=PTS-STARTPTS".to_string()];
    let animate_zoom = !job.reframe && job.masks.is_empty() && job.zoom > 1.001 && job.dur >= 1.8;
    let (inner_w, inner_h, pad_x, pad_y) = if job.studio_frame {
        let top = ((target_h as f64) * if job.has_header { 0.072 } else { 0.025 }).round() as u32;
        let bot = ((target_h as f64) * if job.burn_captions { 0.105 } else { 0.030 }).round() as u32;
        let side = ((target_w as f64) * 0.022).round() as u32;
        let iw = target_w.saturating_sub(side * 2) & !1;
        let ih = target_h.saturating_sub(top + bot) & !1;
        (iw.max(320), ih.max(240), side, top)
    } else {
        (target_w, target_h, 0, 0)
    };
    if animate_zoom {
        vf_parts.extend(crate::joins::transform_animated(
            &job.masks,
            job.zoom,
            job.eye_x,
            job.eye_y,
            job.dur,
            inner_w,
            inner_h,
            true,
        ));
    } else {
        vf_parts.extend(crate::joins::transform(
            &job.masks, job.zoom, job.eye_x, job.eye_y,
        ));
        if job.reframe {
            let r = target_w as f64 / target_h as f64;
            vf_parts.push(format!("crop=w='min(iw,ih*{r})':h='min(ih,iw/{r})':x='clip(iw*{}-ow/2,0,iw-ow)':y='clip(ih*{}-oh/2,0,ih-oh)'",job.eye_x.clamp(0.,1.),job.eye_y.clamp(0.,1.)));
        }
        vf_parts.push(format!(
            "scale={inner_w}:{inner_h}:force_original_aspect_ratio=decrease,pad={inner_w}:{inner_h}:(ow-iw)/2:(oh-ih)/2:color=#0D0D0F,setsar=1"
        ));
    }
    if job.studio_frame {
        // Place the clean framed recording onto the studio matte canvas with a subtle 1px bezel.
        let bx = pad_x.saturating_sub(1);
        let by = pad_y.saturating_sub(1);
        let bw = (inner_w + 2).min(target_w.saturating_sub(bx));
        let bh = (inner_h + 2).min(target_h.saturating_sub(by));
        vf_parts.push(format!(
            "pad={target_w}:{target_h}:{pad_x}:{pad_y}:color=#0D0D0F,drawbox=x={bx}:y={by}:w={bw}:h={bh}:color=#2A2A2E:t=1"
        ));
    }
    if !job.color_filter.is_empty() {
        vf_parts.push(job.color_filter.clone());
    }
    vf_parts.push(look_filter(look).to_string());
    if let Some(name) = &job.hold {
        let ms = crate::transitions::DISSOLVE_MS;
        let live_name = crate::joins::live_clip_name(name);
        let cache_parent = job.out_seg.parent().and_then(Path::parent);
        let use_live = cache_parent.is_some_and(|dir| dir.join(&live_name).is_file());
        let src_movie = if use_live { live_name } else { name.clone() };
        // Normalize VFR footage first. FFmpeg blend may evaluate T in
        // the secondary stream time base. N counts incoming frames from 1.
        let alpha = format!("min(1,(N-1)*1000/({target_fps:.3}*{ms}))");
        let prev_pad = if job.studio_frame {
            format!(
                "scale={inner_w}:{inner_h}:force_original_aspect_ratio=decrease,pad={inner_w}:{inner_h}:(ow-iw)/2:(oh-ih)/2:color=#0D0D0F,pad={target_w}:{target_h}:{pad_x}:{pad_y}:color=#0D0D0F,setsar=1"
            )
        } else {
            format!(
                "scale={target_w}:{target_h}:force_original_aspect_ratio=decrease,pad={target_w}:{target_h}:(ow-iw)/2:(oh-ih)/2,setsar=1"
            )
        };
        vf_parts.push(format!(
            "fps={target_fps:.3},format=yuv420p[incoming];movie=filename=../{src_movie}:dec_threads=1,setpts=PTS-STARTPTS,fps={target_fps:.3},tpad=stop_mode=clone:stop_duration=0.25,{prev_pad},{},format=yuv420p[previous];[incoming][previous]blend=enable='lt(t,{ms}/1000)':all_expr='A*{alpha}+B*(1-{alpha})'",
            look_filter(look)
        ));
    }
    if job.black {
        vf_parts.push(format!(
            "fade=t=in:d=0.15,fade=t=out:st={:.6}:d=0.15",
            job.dur - 0.15
        ))
    }
    if job.fade {
        vf_parts.push("fade=t=in:st=0:d=0.12".into())
    }
    if let Some(ref ass_p) = job.ass_path {
        // Only expose a generated basename to the FFmpeg filter parser.
        vf_parts.push(format!(
            "ass={}",
            ass_p.file_name().unwrap().to_string_lossy()
        ));
    }
    vf_parts.push(format!(
        "fps={target_fps:.3},tpad=stop_mode=clone:stop_duration=0.2,trim=end_frame={}",
        job.frames
    ));
    let base_vf = vf_parts.join(",");

    let tmp_seg = job.out_seg.with_extension("tmp.mp4");

    if use_vaapi && !vaapi_device.is_empty() {
        // Attempt full-GPU VA-API hardware decode + CPU filter + VA-API encode first for 2-4x faster 4K exports,
        // automatically falling back to CPU decode + VA-API encode, then software libx264.
        let hwdec_vf = format!("hwdownload,format=nv12,{base_vf},format=nv12,hwupload");
        let hw_res = encode(
            Command::new("ffmpeg")
                .current_dir(job.out_seg.parent().unwrap())
                .args([
                    "-y",
                    "-hide_banner",
                    "-loglevel",
                    "error",
                    "-hwaccel",
                    "vaapi",
                    "-hwaccel_device",
                    vaapi_device,
                    "-hwaccel_output_format",
                    "vaapi",
                    "-ss",
                    &format!("{:.3}", job.video_start.max(0.0)),
                    "-t",
                    &format!("{:.3}", job.dur.max(0.05)),
                    "-i",
                ])
                .arg(&job.src_path)
                .args([
                    "-map",
                    "0:V:0",
                    "-an",
                    "-vf",
                    &hwdec_vf,
                    "-c:v",
                    "h264_vaapi",
                    "-qp",
                    "20",
                    "-movflags",
                    "+faststart",
                ])
                .arg(&tmp_seg),
            progress,
        );
        if let Ok(o) = hw_res {
            if o.status.success() {
                fs::rename(&tmp_seg, &job.out_seg).map_err(|e| e.to_string())?;
                return Ok(());
            }
        }
        let vaapi_vf = format!("{},format=nv12,hwupload", base_vf);
        let res = encode(
            Command::new("ffmpeg")
                .current_dir(job.out_seg.parent().unwrap())
                .args([
                    "-y",
                    "-hide_banner",
                    "-loglevel",
                    "error",
                    "-vaapi_device",
                    vaapi_device,
                    "-ss",
                    &format!("{:.3}", job.video_start.max(0.0)),
                    "-t",
                    &format!("{:.3}", job.dur.max(0.05)),
                    "-i",
                ])
                .arg(&job.src_path)
                .args([
                    "-map",
                    "0:V:0",
                    "-an",
                    "-vf",
                    &vaapi_vf,
                    "-c:v",
                    "h264_vaapi",
                    "-qp",
                    "20",
                    "-movflags",
                    "+faststart",
                ])
                .arg(&tmp_seg),
            progress,
        );

        if let Ok(o) = res {
            if o.status.success() {
                fs::rename(&tmp_seg, &job.out_seg).map_err(|e| e.to_string())?;
                return Ok(());
            }
        }
        eprintln!("[export] VA-API segment render failed, falling back to libx264");
    }

    let sw = encode(
        Command::new("ffmpeg")
            .current_dir(job.out_seg.parent().unwrap())
            .args([
                "-y",
                "-hide_banner",
                "-loglevel",
                "error",
                "-threads",
                "4",
                "-ss",
                &format!("{:.3}", job.video_start.max(0.0)),
                "-t",
                &format!("{:.3}", job.dur.max(0.05)),
                "-i",
            ])
            .arg(&job.src_path)
            .args([
                "-map",
                "0:V:0",
                "-an",
                "-vf",
                &base_vf,
                "-c:v",
                "libx264",
                "-threads",
                "4",
                "-g",
                "30",
                "-preset",
                "veryfast",
                "-crf",
                "19",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+faststart",
            ])
            .arg(&tmp_seg),
        progress,
    )
    .map_err(|e| format!("ffmpeg video segment render failed: {}", e))?;

    if !sw.status.success() {
        let _ = fs::remove_file(&tmp_seg);
        return Err(format!(
            "ffmpeg libx264 render failed: {}",
            String::from_utf8_lossy(&sw.stderr).trim()
        ));
    }
    fs::rename(&tmp_seg, &job.out_seg).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn export_project(
    project: &Project,
    cache_dir: &Path,
    out_mp4: &Path,
    burn_captions: bool,
    replace: bool,
) -> Result<(), String> {
    render(project, cache_dir, out_mp4, burn_captions, replace, None, true)
}

pub(super) fn render(
    project: &Project,
    cache_dir: &Path,
    out_mp4: &Path,
    burn_captions: bool,
    replace: bool,
    geometry: Option<(u32, u32)>,
    run_audio_report: bool,
) -> Result<(), String> {
    if project.timeline.is_empty() {
        return Err("Timeline is empty — nothing to export.".to_string());
    }

    if out_mp4
        .extension()
        .is_none_or(|e| !e.eq_ignore_ascii_case("mp4"))
    {
        return Err("Choose an MP4 output filename.".into());
    }
    if out_mp4.exists() && !replace {
        return Err("Output exists. Choose another name or use --replace.".into());
    }
    let srt = out_mp4.with_extension("srt");
    if !project.story.cues.is_empty() && srt.exists() && !replace {
        return Err("Subtitle file already exists. Choose another name.".into());
    }
    let dest_dir = out_mp4.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dest_dir).map_err(|e| e.to_string())?;
    let stage_dir = std::env::var_os("BOTCUT_STAGE")
        .map(PathBuf::from)
        .unwrap_or_else(|| dest_dir.to_owned());
    let staged = tempfile::Builder::new()
        .suffix(".mp4")
        .tempfile_in(stage_dir)
        .map_err(|e| e.to_string())?;

    let render_dir = cache_dir.join("render");
    fs::create_dir_all(&render_dir).map_err(|e| format!("Failed to create render dir: {}", e))?;

    let expected_preview = crate::story::preview_audio_path(project, cache_dir).ok();
    let mastered_wav = if geometry.is_some() && Path::new(&project.preview_audio).is_file() {
        // Freshly prepared by the campaign worker under the same project lock.
        PathBuf::from(&project.preview_audio)
    } else if let Some(ref cached) = expected_preview.filter(|p| p.is_file()) {
        // Reuse the verified content-addressed mastered WAV already built for preview.
        eprintln!("[export] Reusing verified mastered audio cache...");
        cached.clone()
    } else {
        // 1. Pure-Rust 32-bit float audio mix
        crate::events::stage("Mixing audio");
        eprintln!("[export] Mixing 32-bit float audio timeline...");
        let mixed_wav = render_dir.join("mixed.wav");
        dsp::mix_timeline(project, cache_dir, &mixed_wav)?;

        // 2. Two-pass EBU R128 loudnorm + voice polish
        crate::events::stage("Balancing speech");
        eprintln!("[export] Mastering voice dynamics (EBU R128 -16 LUFS)...");
        let mastered_wav = render_dir.join("mastered.wav");
        master_audio(&mixed_wav, &mastered_wav, project.dials.audio_polish)?;

        mastered_wav
    };
    // 3. Determine output geometry from main clip
    let main_clip = project
        .clips
        .iter()
        .find(|c| c.role == "main")
        .or_else(|| project.clips.first())
        .ok_or_else(|| "Project has no clips".to_string())?;
    let (target_w, target_h) = if let Some(size) = geometry {
        size
    } else if project.story.mode == "demo"
        && main_clip.width >= 1920
        && main_clip.width >= main_clip.height
    {
        (1920, 1080)
    } else {
        (
            main_clip.width.next_multiple_of(2),
            main_clip.height.next_multiple_of(2),
        )
    };
    let target_fps = if main_clip.fps > 1.0 {
        main_clip.fps.min(60.)
    } else {
        30.0
    };
    let use_vaapi = project.gpu.encoder == "h264_vaapi" && !project.gpu.vaapi_device.is_empty();
    let encoder_label = if use_vaapi { "h264_vaapi" } else { "libx264" };

    // 4. Build video render jobs (with hard picture cuts and shared cues)
    let jobs = build_video_jobs(
        project,
        &render_dir,
        target_w,
        target_h,
        target_fps,
        burn_captions,
        encoder_label,
        geometry.is_some(),
    )?;
    let total_jobs = jobs.len();

    // 5. Render uncached segments with bounded concurrency (2 for VA-API, up to 4 for CPU)
    if jobs.is_empty() {
        return Err("No complete frames selected".into());
    }
    let max_workers = if use_vaapi {
        2
    } else if target_w > 2400 {
        2
    } else {
        4
    }
    .min(total_jobs.max(1));
    let queue = Arc::new(Mutex::new(jobs.clone()));
    let err_slot: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let look = project.dials.look.clone();
    let vaapi_dev = project.gpu.vaapi_device.clone();

    let completed = Arc::new(Mutex::new(0usize));
    let total_frames = jobs.iter().map(|j| j.frames).sum::<usize>();
    crate::events::emit("render", "Rendering video", 0, total_frames);
    let mut handles = Vec::with_capacity(max_workers);
    for _ in 0..max_workers {
        let completed = completed.clone();
        let q = Arc::clone(&queue);
        let e_slot = Arc::clone(&err_slot);
        let look_c = look.clone();
        let vaapi_c = vaapi_dev.clone();
        handles.push(thread::spawn(move || loop {
            if e_slot.lock().unwrap().is_some() {
                break;
            }
            let next_job = {
                let mut guard = q.lock().unwrap();
                if guard.is_empty() {
                    None
                } else {
                    Some(guard.remove(0))
                }
            };
            let job = match next_job {
                Some(j) => j,
                None => break,
            };
            let cached = fs::metadata(&job.out_seg)
                .map(|m| m.len() > 1024)
                .unwrap_or(false);
            if cached {
                eprintln!(
                    "[export] Reusing cached span {}/{} ({}, {:.2}s)",
                    job.index + 1,
                    total_jobs,
                    job.kind,
                    job.dur
                );
            } else {
                eprintln!(
                    "[export] Rendering span {}/{} ({}, {:.2}s, {:.2}x)...",
                    job.index + 1,
                    total_jobs,
                    job.kind,
                    job.dur,
                    job.zoom
                );
            }
            let mut reported = 0;
            let mut progress = |n: usize| {
                let current = n.min(job.frames);
                if current <= reported {
                    return;
                }
                let mut count = completed.lock().unwrap();
                *count += current - reported;
                reported = current;
                crate::events::emit("render", "Rendering frames", *count, total_frames);
            };
            if let Err(err) = render_video_segment(
                &mut progress,
                &job,
                target_w,
                target_h,
                target_fps,
                &look_c,
                &vaapi_c,
                use_vaapi,
            ) {
                let mut eg = e_slot.lock().unwrap();
                if eg.is_none() {
                    *eg = Some(err);
                }
                break;
            }
            progress(job.frames);
        }));
    }

    for h in handles {
        h.join().map_err(|_| "Renderer stopped unexpectedly")?;
    }
    if let Some(err) = err_slot.lock().unwrap().take() {
        return Err(err);
    }

    // 6. Single-pass stream-copy mux (captions already burned in step 5 — zero double-encode!)
    let mut concat_list = String::new();
    for job in &jobs {
        let escaped = job.out_seg.to_string_lossy().replace('\'', "'\\''");
        concat_list.push_str(&format!("file '{}'\n", escaped));
    }
    let concat_txt = render_dir.join("concat.txt");
    fs::write(&concat_txt, concat_list)
        .map_err(|e| format!("Failed to write concat list: {}", e))?;

    if let Some(parent) = out_mp4.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create output dir: {}", e))?;
        }
    }

    crate::events::stage("Combining picture and sound");
    eprintln!("[export] Muxing final MP4 (stream copy)...");
    let mux = Command::new("ffmpeg")
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "concat",
            "-safe",
            "0",
            "-i",
        ])
        .arg(&concat_txt)
        .arg("-i")
        .arg(&mastered_wav)
        .args([
            "-map",
            "0:v:0",
            "-map",
            "1:a:0",
            "-map_metadata",
            "-1",
            "-write_tmcd",
            "0",
            "-c:v",
            "copy",
            "-c:a",
            "aac",
            "-b:a",
            "192k",
            "-t",
            &format!("{:.6}", project.timeline.last().unwrap().timeline_end),
            "-movflags",
            "+faststart",
        ])
        .arg(staged.path())
        .output()
        .map_err(|e| format!("ffmpeg final mux failed: {}", e))?;

    if !mux.status.success() {
        return Err(format!(
            "ffmpeg final mux failed: {}",
            String::from_utf8_lossy(&mux.stderr).trim()
        ));
    }

    crate::events::stage("Checking audio and video");
    let probe = crate::media::probe(staged.path())?;
    let expected = project.timeline.last().unwrap().timeline_end;
    if !probe.has_audio
        || probe
            .audio_duration
            .is_none_or(|duration| (duration - expected).abs() > 0.025)
        || probe.width != target_w
        || probe.height != target_h
        || (probe.duration - expected).abs() > 0.5 / target_fps + 0.004
    {
        return Err(format!("Export verification failed. Expected {expected:.3}s, got {:.3}s video and {:.3}s audio.",probe.duration,probe.audio_duration.unwrap_or_default()));
    }
    crate::storage::verify_sources(project)?;
    if run_audio_report {
        crate::events::stage("Measuring encoded audio");
        let audit = audio_report(staged.path())?;
        eprintln!("[export] {audit}");
        crate::events::emit("audio_report", &audit, 0, 0);
    }
    staged.as_file().sync_all().map_err(|e| e.to_string())?;
    crate::storage::verify_sources(project)?;
    if geometry.is_none() {
        crate::events::publish("Saving MP4")?;
    }
    if replace {
        staged.persist(out_mp4)
    } else {
        staged.persist_noclobber(out_mp4)
    }
    .map_err(|e| e.to_string())?;
    if !project.story.cues.is_empty() {
        fn stamp(t: f64) -> String {
            let ms = (t * 1000.).round() as u64;
            format!(
                "{:02}:{:02}:{:02},{:03}",
                ms / 3600000,
                ms / 60000 % 60,
                ms / 1000 % 60,
                ms % 1000
            )
        }
        let mut captions = String::new();
        for (i, c) in project.story.cues.iter().enumerate() {
            captions.push_str(&format!(
                "{}\n{} --> {}\n{}\n\n",
                i + 1,
                stamp(c.start),
                stamp(c.end),
                c.text.replace(['\\', '{', '}', '\r', '\n', '<', '>'], " ")
            ));
        }
        crate::storage::publish(&srt, captions.as_bytes(), replace)
            .map_err(|e| format!("MP4 saved. Subtitle save failed. {e}"))?;
    }
    crate::storage::prune_cache(project, cache_dir, 1_500_000_000, 7 * 86400);
    Ok(())
}

fn audio_report(path: &Path) -> Result<String, String> {
    let out = Command::new("ffmpeg")
        .args(["-nostdin", "-hide_banner", "-nostats", "-i"])
        .arg(path)
        .args([
            "-map",
            "0:a:0",
            "-af",
            "loudnorm=I=-16:TP=-1.5:print_format=json",
            "-f",
            "null",
            "-",
        ])
        .output()
        .map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stderr);
    let err = "Could not verify encoded audio";
    if !out.status.success() {
        return Err(err.into());
    }
    let stats: serde_json::Value = serde_json::from_str(
        text.get(text.rfind('{').ok_or(err)?..=text.rfind('}').ok_or(err)?)
            .ok_or(err)?,
    )
    .map_err(|_| err)?;
    let metric = |k: &str| {
        stats[k]
            .as_str()
            .ok_or(err)?
            .parse::<f64>()
            .map_err(|_| err)
    };
    let (level, peak) = (metric("input_i")?, metric("input_tp")?);
    Ok(if peak == f64::NEG_INFINITY {
        "Silent audio · Check source".into()
    } else if !level.is_finite() {
        "Too short or quiet to measure".into()
    } else {
        format!(
            "{}{level:.1} LUFS · {peak:.1} dBTP",
            if peak > -0.5 || (level + 16.).abs() > 2. {
                "Check audio · "
            } else {
                ""
            }
        )
    })
}
