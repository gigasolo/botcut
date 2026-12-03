use crate::dsp;
use crate::edl::Project;
use crate::json;
use std::fs;
use std::path::Path;
use std::process::Command;

fn look_filter(look: &str) -> &'static str {
    match look {
        "cinema" => {
            "eq=contrast=1.10:saturation=0.92:brightness=-0.02,colorbalance=rs=-0.02:gs=0.0:bs=0.04:rh=0.03:gh=0.01:bh=-0.02"
        }
        "social" => "eq=contrast=1.08:saturation=1.18:brightness=0.02",
        _ => "eq=contrast=1.03:saturation=1.05",
    }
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

fn write_ass_captions(project: &Project, width: u32, height: u32, ass_path: &Path) -> Result<(), String> {
    let font_size = ((height as f64) * 0.052).round() as u32;
    let margin_v = ((height as f64) * 0.08).round() as u32;

    let mut ass = format!(
        "[Script Info]\nScriptType: v4.00+\nPlayResX: {}\nPlayResY: {}\nWrapStyle: 2\n\n\
         [V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n\
         Style: Default,DejaVu Sans,{},&H00FFFFFF,&H0000FFFF,&H00101010,&H80000000,1,0,0,0,100,100,0,0,1,3,1,2,40,40,{},1\n\n\
         [Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n",
        width, height, font_size, margin_v
    );

    for seg in &project.timeline {
        let line = match project.lines.iter().find(|l| l.id == seg.line_id) {
            Some(l) => l,
            None => continue,
        };
        let kept_words: Vec<_> = line.words.iter().filter(|w| !w.cut).collect();
        if kept_words.is_empty() {
            let clean = line.text.replace('\n', " ");
            ass.push_str(&format!(
                "Dialogue: 0,{},{},Default,,0,0,0,,{}\n",
                format_ass_time(seg.timeline_start),
                format_ass_time(seg.timeline_end),
                clean
            ));
            continue;
        }

        // Group words into crisp 4-6 word caption chunks mapped to timeline time
        for chunk in kept_words.chunks(5) {
            let first = chunk.first().unwrap();
            let last = chunk.last().unwrap();
            let t0 = (seg.timeline_start + (first.start - seg.source_start))
                .clamp(seg.timeline_start, seg.timeline_end);
            let t1 = (seg.timeline_start + (last.end - seg.source_start))
                .clamp(t0 + 0.15, seg.timeline_end);
            let text: String = chunk
                .iter()
                .map(|w| w.text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            ass.push_str(&format!(
                "Dialogue: 0,{},{},Default,,0,0,0,,{}\n",
                format_ass_time(t0),
                format_ass_time(t1),
                text
            ));
        }
    }

    fs::write(ass_path, ass)
        .map_err(|e| format!("Failed to write ASS captions {}: {}", ass_path.display(), e))
}

fn render_video_segment(
    src_path: &Path,
    start: f64,
    dur: f64,
    target_w: u32,
    target_h: u32,
    target_fps: f64,
    zoom: f64,
    look: &str,
    vaapi_device: &str,
    use_vaapi: bool,
    out_seg: &Path,
) -> Result<(), String> {
    let mut vf_parts = Vec::new();
    if zoom > 1.001 {
        vf_parts.push(format!("crop=iw/{:.4}:ih/{:.4}", zoom, zoom));
    }
    vf_parts.push(format!(
        "scale={}:{}:force_original_aspect_ratio=increase,crop={}:{}",
        target_w, target_h, target_w, target_h
    ));
    vf_parts.push(look_filter(look).to_string());
    vf_parts.push(format!("fps={:.3}", target_fps.clamp(24.0, 60.0)));
    let base_vf = vf_parts.join(",");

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
                &format!("{:.3}", start.max(0.0)),
                "-t",
                &format!("{:.3}", dur.max(0.05)),
                "-i",
            ])
            .arg(src_path)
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
            .arg(out_seg)
            .output();

        if let Ok(o) = res {
            if o.status.success() {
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
            &format!("{:.3}", start.max(0.0)),
            "-t",
            &format!("{:.3}", dur.max(0.05)),
            "-i",
        ])
        .arg(src_path)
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
        .arg(out_seg)
        .output()
        .map_err(|e| format!("ffmpeg video segment render failed: {}", e))?;

    if !sw.status.success() {
        return Err(format!(
            "ffmpeg libx264 render failed: {}",
            String::from_utf8_lossy(&sw.stderr).trim()
        ));
    }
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

    // 4. Render each timeline video segment
    let mut concat_list = String::new();
    for (idx, seg) in project.timeline.iter().enumerate() {
        let vclip = project
            .clip_by_id(seg.video_clip_id)
            .ok_or_else(|| format!("Missing video clip id {}", seg.video_clip_id))?;
        let dur = (seg.timeline_end - seg.timeline_start).max(0.05);
        let seg_path = render_dir.join(format!("seg_{:04}.mp4", idx));
        eprintln!(
            "[export] Rendering segment {}/{} ({}, {:.2}s)...",
            idx + 1,
            project.timeline.len(),
            seg.kind,
            dur
        );
        render_video_segment(
            Path::new(&vclip.path),
            seg.video_start,
            dur,
            target_w,
            target_h,
            target_fps,
            seg.zoom,
            &project.dials.look,
            &project.gpu.vaapi_device,
            use_vaapi,
            &seg_path,
        )?;
        let escaped = seg_path.to_string_lossy().replace('\'', "'\\''");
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

    // 5. Mux video + mastered audio (with optional ASS captions burn-in)
    if burn_captions {
        eprintln!("[export] Generating and burning styled .ass captions...");
        let ass_path = render_dir.join("captions.ass");
        write_ass_captions(project, target_w, target_h, &ass_path)?;
        let ass_esc = ass_path
            .to_string_lossy()
            .replace('\\', "\\\\")
            .replace(':', "\\:");
        let vf = format!("ass={}", ass_esc);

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
                "-vf",
                &vf,
                "-c:v",
                "libx264",
                "-preset",
                "fast",
                "-crf",
                "19",
                "-pix_fmt",
                "yuv420p",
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
            .map_err(|e| format!("ffmpeg final mux (captions) failed: {}", e))?;

        if !mux.status.success() {
            return Err(format!(
                "ffmpeg final mux with captions failed: {}",
                String::from_utf8_lossy(&mux.stderr).trim()
            ));
        }
    } else {
        eprintln!("[export] Muxing final MP4...");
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
    }

    eprintln!("[export] Done -> {}", out_mp4.display());
    Ok(())
}
