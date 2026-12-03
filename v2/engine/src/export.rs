use crate::dsp;
use crate::edl::{Project, TimelineEntry};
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

fn master_audio(mixed_wav: &Path, mastered_wav: &Path, audio_polish: f64) -> Result<(), String> {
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
    let pass1_filter = format!("{},loudnorm=I=-16:TP=-1.5:LRA=11:print_format=json", pre_chain);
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
        .args(["-af", &pass2_filter, "-ar", "48000", "-ac", "2", "-c:a", "pcm_s16le"])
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

/// Build an ASS subtitle script for a single video span, with times relative to `span_t_start`.
fn build_segment_ass(
    project: &Project,
    span_t_start: f64,
    span_t_end: f64,
    width: u32,
    height: u32,
) -> Option<String> {
    let font_size = ((height as f64) * 0.048).round() as u32;
    let margin_v = ((height as f64) * 0.075).round() as u32;
    let span_dur = (span_t_end - span_t_start).max(0.05);

    let mut events = String::new();

    for seg in &project.timeline {
        if seg.timeline_end <= span_t_start || seg.timeline_start >= span_t_end {
            continue;
        }
        let ids: Vec<usize> = if seg.line_ids.is_empty() {
            vec![seg.line_id]
        } else {
            seg.line_ids.clone()
        };

        for lid in ids {
            let line = match project.lines.iter().find(|l| l.id == lid) {
                Some(l) => l,
                None => continue,
            };
            let kept_words: Vec<_> = line
                .words
                .iter()
                .filter(|w| !w.cut && w.end >= seg.source_start - 0.05 && w.start <= seg.source_end + 0.05)
                .collect();

            if kept_words.is_empty() {
                continue;
            }
            for chunk in kept_words.chunks(5) {
                let first = chunk.first().unwrap();
                let last = chunk.last().unwrap();
                let abs_t0 = (seg.timeline_start + (first.start - seg.source_start))
                    .clamp(seg.timeline_start, seg.timeline_end);
                let abs_t1 = (seg.timeline_start + (last.end - seg.source_start))
                    .clamp(abs_t0 + 0.15, seg.timeline_end);

                if abs_t1 <= span_t_start || abs_t0 >= span_t_end {
                    continue;
                }
                let rel_t0 = (abs_t0 - span_t_start).clamp(0.0, span_dur);
                let rel_t1 = (abs_t1 - span_t_start).clamp(rel_t0 + 0.10, span_dur);
                let text: String = chunk
                    .iter()
                    .map(|w| w.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                events.push_str(&format!(
                    "Dialogue: 0,{},{},Default,,0,0,0,,{}\n",
                    format_ass_time(rel_t0),
                    format_ass_time(rel_t1),
                    text
                ));
            }
        }
    }

    if events.is_empty() {
        return None;
    }

    Some(format!(
        "[Script Info]\nScriptType: v4.00+\nPlayResX: {}\nPlayResY: {}\nWrapStyle: 2\n\n\
         [V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n\
         Style: Default,DejaVu Sans,{},&H00FFFFFF,&H0000FFFF,&H00101010,&H80000000,1,0,0,0,100,100,0,0,1,3,1,2,40,40,{},1\n\n\
         [Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n{}",
        width, height, font_size, margin_v, events
    ))
}

#[derive(Debug, Clone)]
struct VideoRenderJob {
    index: usize,
    src_path: PathBuf,
    video_start: f64,
    dur: f64,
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
) -> Result<Vec<VideoRenderJob>, String> {
    let n = project.timeline.len();
    let mut jobs = Vec::with_capacity(n);

    // Compute real L-cut picture offsets:
    // If segment i+1 has lcut > 0.01 (bounded 0.15-0.30s across leftover air),
    // segment i's picture extends by +lcut while segment i+1's audio starts,
    // and segment i+1's picture starts lcut later. Total picture duration stays exact.
    let mut lcut_in = vec![0.0f64; n];
    let mut lcut_out = vec![0.0f64; n];

    for i in 1..n {
        let seg = &project.timeline[i];
        let prev = &project.timeline[i - 1];
        if seg.lcut > 0.01 && seg.video_clip_id != prev.video_clip_id {
            let prev_dur = (prev.timeline_end - prev.timeline_start).max(0.05);
            let cur_dur = (seg.timeline_end - seg.timeline_start).max(0.05);
            let max_shift = (cur_dur * 0.35).min(prev_dur * 0.35).min(0.30);
            let shift = seg.lcut.min(max_shift);
            if shift >= 0.08 {
                lcut_out[i - 1] = shift;
                lcut_in[i] = shift;
            }
        }
    }

    for (idx, seg) in project.timeline.iter().enumerate() {
        let vclip = project
            .clip_by_id(seg.video_clip_id)
            .ok_or_else(|| format!("Missing video clip id {}", seg.video_clip_id))?;

        let base_dur = (seg.timeline_end - seg.timeline_start).max(0.05);
        let v_start = (seg.video_start + lcut_in[idx]).max(0.0);
        let v_dur = (base_dur - lcut_in[idx] + lcut_out[idx]).max(0.05);
        let span_t_start = seg.timeline_start + lcut_in[idx];
        let span_t_end = span_t_start + v_dur;

        let ass_content = if burn_captions {
            build_segment_ass(project, span_t_start, span_t_end, target_w, target_h)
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
            vclip.path,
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
        let seg_hash = fnv1a_hex(&key);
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
            index: idx,
            src_path: PathBuf::from(&vclip.path),
            video_start: v_start,
            dur: v_dur,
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

fn render_video_segment(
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

    let mut vf_parts = Vec::new();
    // Eye-locked zoom crop: keeps (eye_x, eye_y) anchored at the exact same screen coordinate
    if job.zoom > 1.001 {
        let ex = job.eye_x.clamp(0.15, 0.85);
        let ey = job.eye_y.clamp(0.15, 0.70);
        let inv = 1.0 - (1.0 / job.zoom);
        vf_parts.push(format!(
            "crop=iw/{:.4}:ih/{:.4}:iw*{:.5}:ih*{:.5}",
            job.zoom,
            job.zoom,
            inv * ex,
            inv * ey
        ));
    }
    vf_parts.push(format!(
        "scale={}:{}:force_original_aspect_ratio=increase,crop={}:{}",
        target_w, target_h, target_w, target_h
    ));
    vf_parts.push(look_filter(look).to_string());
    if let Some(ref ass_p) = job.ass_path {
        let ass_esc = ass_p
            .to_string_lossy()
            .replace('\\', "\\\\")
            .replace(':', "\\:");
        vf_parts.push(format!("ass={}", ass_esc));
    }
    vf_parts.push(format!("fps={:.3}", target_fps.clamp(24.0, 60.0)));
    let base_vf = vf_parts.join(",");

    let tmp_seg = job.out_seg.with_extension("tmp.mp4");

    if use_vaapi && !vaapi_device.is_empty() {
        let vaapi_vf = format!("{},format=nv12,hwupload", base_vf);
        let res = Command::new("ffmpeg")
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
            .arg(&tmp_seg)
            .output();

        if let Ok(o) = res {
            if o.status.success() {
                let _ = fs::rename(&tmp_seg, &job.out_seg);
                return Ok(());
            }
        }
        eprintln!("[export] VA-API segment render failed, falling back to libx264");
    }

    let sw = Command::new("ffmpeg")
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-ss",
            &format!("{:.3}", job.video_start.max(0.0)),
            "-t",
            &format!("{:.3}", job.dur.max(0.05)),
            "-i",
        ])
        .arg(&job.src_path)
        .args([
            "-an",
            "-vf",
            &base_vf,
            "-c:v",
            "libx264",
            "-preset",
            "fast",
            "-crf",
            "19",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
        ])
        .arg(&tmp_seg)
        .output()
        .map_err(|e| format!("ffmpeg video segment render failed: {}", e))?;

    if !sw.status.success() {
        let _ = fs::remove_file(&tmp_seg);
        return Err(format!(
            "ffmpeg libx264 render failed: {}",
            String::from_utf8_lossy(&sw.stderr).trim()
        ));
    }
    let _ = fs::rename(&tmp_seg, &job.out_seg);
    Ok(())
}

pub fn export_project(
    project: &Project,
    project_dir: &Path,
    out_mp4: &Path,
    burn_captions: bool,
) -> Result<(), String> {
    if project.timeline.is_empty() {
        return Err("Timeline is empty — nothing to export.".to_string());
    }

    let cache_dir = project_dir.join("cache");
    let render_dir = cache_dir.join("render");
    fs::create_dir_all(&render_dir)
        .map_err(|e| format!("Failed to create render dir: {}", e))?;

    // 1. Pure-Rust 32-bit float audio mix
    eprintln!("[export] Mixing 32-bit float audio timeline...");
    let mixed_wav = render_dir.join("mixed.wav");
    dsp::mix_timeline(project, &cache_dir, &mixed_wav)?;

    // 2. Two-pass EBU R128 loudnorm + voice polish
    eprintln!("[export] Mastering voice dynamics (EBU R128 -16 LUFS)...");
    let mastered_wav = render_dir.join("mastered.wav");
    master_audio(&mixed_wav, &mastered_wav, project.dials.audio_polish)?;

    // 3. Determine output geometry from main clip
    let main_clip = project
        .clips
        .iter()
        .find(|c| c.role == "main")
        .or_else(|| project.clips.first())
        .ok_or_else(|| "Project has no clips".to_string())?;
    let target_w = main_clip.width.max(320);
    let target_h = main_clip.height.max(240);
    let target_fps = if main_clip.fps > 1.0 {
        main_clip.fps
    } else {
        30.0
    };
    let use_vaapi = project.gpu.encoder == "h264_vaapi" && !project.gpu.vaapi_device.is_empty();
    let encoder_label = if use_vaapi { "h264_vaapi" } else { "libx264" };

    // 4. Build video render jobs (with real L-cuts, eye-locked zoom, single-pass captions, cache keys)
    let jobs = build_video_jobs(
        project,
        &render_dir,
        target_w,
        target_h,
        target_fps,
        burn_captions,
        encoder_label,
    )?;
    let total_jobs = jobs.len();

    // 5. Render uncached segments with bounded concurrency (2 for VA-API, up to 4 for CPU)
    let max_workers = if use_vaapi { 2 } else { 4 }.min(total_jobs.max(1));
    let queue = Arc::new(Mutex::new(jobs.clone()));
    let err_slot: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let look = project.dials.look.clone();
    let vaapi_dev = project.gpu.vaapi_device.clone();

    let mut handles = Vec::with_capacity(max_workers);
    for _ in 0..max_workers {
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
            if let Err(err) = render_video_segment(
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
        }));
    }

    for h in handles {
        let _ = h.join();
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
            "-c:v",
            "copy",
            "-c:a",
            "aac",
            "-b:a",
            "192k",
            "-shortest",
            "-movflags",
            "+faststart",
        ])
        .arg(out_mp4)
        .output()
        .map_err(|e| format!("ffmpeg final mux failed: {}", e))?;

    if !mux.status.success() {
        return Err(format!(
            "ffmpeg final mux failed: {}",
            String::from_utf8_lossy(&mux.stderr).trim()
        ));
    }

    eprintln!("[export] Done -> {}", out_mp4.display());
    Ok(())
}

// Keep unused import warning away if TimelineEntry isn't referenced directly
#[allow(dead_code)]
fn _touch(_: &TimelineEntry) {}
