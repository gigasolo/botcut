mod director;
mod dsp;
mod edl;
mod export;
mod json;
mod media;
mod stt;

use edl::{Clip, Line, Project};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

fn abs_path(p: &Path) -> PathBuf {
    fs::canonicalize(p).unwrap_or_else(|_| {
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            env::current_dir()
                .map(|cwd| cwd.join(p))
                .unwrap_or_else(|_| p.to_path_buf())
        }
    })
}

fn usage() {
    eprintln!(
        "BotCut v2 Engine (pure Rust)\n\n\
         Usage:\n\
         \x20 botcut-engine ingest <file1> [file2 ...] --out <project.edl.json> [--stt superwhisper|xai|local|auto] [--edit light|tight] [--motion subtle|off] [--broll <file>] [--music <file>] [--prompt \"...\"]\n\
         \x20 botcut-engine direct <project.edl.json> [--edit light|tight] [--motion subtle|off] [--rebuild-only] [--prompt \"...\"] [--pacing 0.0..1.0] [--energy 0.0..1.0] [--polish 0.0..1.0] [--look clean|cinema|social]\n\
         \x20 botcut-engine export <project.edl.json> --out <movie.mp4> [--captions]\n\
         \x20 botcut-engine play <project.edl.json>"
    );
}

fn cmd_ingest(args: &[String]) -> Result<(), String> {
    let mut inputs: Vec<PathBuf> = Vec::new();
    let mut broll_inputs: Vec<PathBuf> = Vec::new();
    let mut out_path: Option<PathBuf> = None;
    let mut stt_backend = "auto".to_string();
    let mut edit_mode = "light".to_string();
    let mut motion = "subtle".to_string();
    let mut music_path = String::new();
    let mut prompt = String::new();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" | "-o" => {
                i += 1;
                out_path = Some(PathBuf::from(
                    args.get(i).ok_or("--out requires a path")?,
                ));
            }
            "--stt" => {
                i += 1;
                stt_backend = args.get(i).ok_or("--stt requires a backend")?.clone();
            }
            "--edit" => {
                i += 1;
                let m = args.get(i).ok_or("--edit requires light|tight")?;
                match m.as_str() {
                    "light" | "tight" => edit_mode = m.clone(),
                    _ => return Err(format!("Unsupported --edit '{}', expected light|tight", m)),
                }
            }
            "--motion" => {
                i += 1;
                let m = args.get(i).ok_or("--motion requires subtle|off")?;
                match m.as_str() {
                    "subtle" | "off" => motion = m.clone(),
                    _ => return Err(format!("Unsupported --motion '{}', expected subtle|off", m)),
                }
            }
            "--broll" => {
                i += 1;
                broll_inputs.push(PathBuf::from(
                    args.get(i).ok_or("--broll requires a file path")?,
                ));
            }
            "--music" => {
                i += 1;
                let mp = PathBuf::from(args.get(i).ok_or("--music requires a file path")?);
                music_path = abs_path(&mp).to_string_lossy().to_string();
            }
            "--prompt" => {
                i += 1;
                prompt = args.get(i).ok_or("--prompt requires a string")?.clone();
            }
            flag if flag.starts_with("--") => {
                return Err(format!("Unknown ingest option: {}", flag));
            }
            file => {
                inputs.push(PathBuf::from(file));
            }
        }
        i += 1;
    }

    if inputs.is_empty() {
        return Err("ingest requires at least one input media file".to_string());
    }
    let out_edl = out_path.ok_or("ingest requires --out <project.edl.json>")?;
    let out_edl_abs = abs_path(&out_edl);
    let project_dir = out_edl_abs
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let cache_dir = project_dir.join("cache");
    fs::create_dir_all(&cache_dir)
        .map_err(|e| format!("Failed to create cache dir: {}", e))?;

    let mut project = Project::default();
    project.prompt = prompt;
    project.music_path = music_path;
    project.dials.edit_mode = edit_mode;
    project.dials.motion = motion;
    if let Some(stem) = inputs[0].file_stem().and_then(|s| s.to_str()) {
        project.title = stem.to_string();
    }

    eprintln!("[ingest] Detecting GPU hardware acceleration...");
    project.gpu = media::detect_vaapi();
    eprintln!(
        "[ingest] Encoder: {} (device: {})",
        project.gpu.encoder,
        if project.gpu.vaapi_device.is_empty() {
            "cpu"
        } else {
            &project.gpu.vaapi_device
        }
    );

    // Probe and decode primary/multi-cam inputs
    let mut main_wav_buf: Option<dsp::AudioBuffer> = None;
    let mut main_vad: Option<dsp::SpeechAnalysis> = None;
    let mut main_clip_id: Option<usize> = None;

    for (idx, raw_path) in inputs.iter().enumerate() {
        let abs = abs_path(raw_path);
        let name = abs
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("clip.mp4")
            .to_string();
        eprintln!("[ingest] Probing {}...", name);
        let info = media::probe(&abs)?;

        let clip_id = project.clips.len();
        let wav_path = cache_dir.join(format!("clip_{}.wav", clip_id));

        let mut rms_db = -60.0;
        let mut waveform = vec![0.0; 160];
        let mut role = if idx == 0 {
            "main".to_string()
        } else {
            "main".to_string()
        };
        let mut sync_of = -1i64;
        let mut sync_offset = 0.0f64;
        let mut sync_confidence = if idx == 0 { 1.0 } else { 0.0 };

        if info.has_audio {
            eprintln!("[ingest] Decoding 48 kHz audio for {}...", name);
            media::decode_wav_48k(&abs, &wav_path)?;
            let buf = dsp::read_wav_f32(&wav_path)?;
            waveform = dsp::waveform_peaks(&buf, 160);
            let vad = dsp::detect_speech_segments(&buf);
            rms_db = vad.median_rms_db;

            if idx == 0 {
                project.silences = vad.silences.clone();
                main_clip_id = Some(clip_id);
                main_wav_buf = Some(buf);
                main_vad = Some(vad);
            } else if let (Some(ref mbuf), Some(mid)) = (&main_wav_buf, main_clip_id) {
                eprintln!("[ingest] Checking multi-cam audio sync for {}...", name);
                let sync = dsp::sync_second_camera(mbuf, &buf);
                sync_confidence = sync.confidence;
                if sync.confidence >= 0.45 {
                    eprintln!(
                        "[ingest] Synced {} as Cam B (offset {:+.3}s, confidence {:.2})",
                        name, sync.offset_secs, sync.confidence
                    );
                    role = "angle".to_string();
                    sync_of = mid as i64;
                    sync_offset = sync.offset_secs;
                } else if vad.speech.is_empty() {
                    role = "broll".to_string();
                } else {
                    eprintln!(
                        "[ingest] Weak 2-cam sync for {} (confidence {:.2}) — staying single-camera.",
                        name, sync.confidence
                    );
                    project.sync_warning = format!(
                        "Second camera ({}) did not lock — editing single-camera.",
                        name
                    );
                }
            }
        } else {
            role = if idx == 0 {
                "main".to_string()
            } else {
                "broll".to_string()
            };
        }

        let sample_ts = (info.duration * 0.25).clamp(0.5, (info.duration - 0.5).max(0.0));
        let (eye_x, eye_y) = if role == "main" || role == "angle" {
            media::detect_eye_point(&abs, sample_ts, &cache_dir)
        } else {
            (0.50, 0.34)
        };

        project.clips.push(Clip {
            id: clip_id,
            path: abs.to_string_lossy().to_string(),
            name,
            role,
            duration: info.duration,
            width: info.width,
            height: info.height,
            fps: info.fps,
            sync_of,
            sync_offset,
            sync_confidence,
            eye_x,
            eye_y,
            rms_db,
            waveform,
        });
    }

    // Probe explicit --broll files
    for raw_path in &broll_inputs {
        let abs = abs_path(raw_path);
        let name = abs
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("broll.mp4")
            .to_string();
        eprintln!("[ingest] Probing B-roll {}...", name);
        let info = media::probe(&abs)?;
        let clip_id = project.clips.len();
        let mut rms_db = -60.0;
        let mut waveform = vec![0.0; 160];
        if info.has_audio {
            let wav_path = cache_dir.join(format!("clip_{}.wav", clip_id));
            if media::decode_wav_48k(&abs, &wav_path).is_ok() {
                if let Ok(buf) = dsp::read_wav_f32(&wav_path) {
                    waveform = dsp::waveform_peaks(&buf, 160);
                    rms_db = dsp::detect_speech_segments(&buf).median_rms_db;
                }
            }
        }
        project.clips.push(Clip {
            id: clip_id,
            path: abs.to_string_lossy().to_string(),
            name,
            role: "broll".to_string(),
            duration: info.duration,
            width: info.width,
            height: info.height,
            fps: info.fps,
            sync_of: -1,
            sync_offset: 0.0,
            sync_confidence: 0.0,
            eye_x: 0.50,
            eye_y: 0.34,
            rms_db,
            waveform,
        });
    }

    // Slice all B-roll clips into sharp beats
    let broll_clips: Vec<Clip> = project
        .clips
        .iter()
        .filter(|c| c.role == "broll")
        .cloned()
        .collect();
    for bclip in &broll_clips {
        eprintln!("[ingest] Slicing B-roll beats for {}...", bclip.name);
        let beats = media::slice_broll(bclip, &cache_dir, project.broll_beats.len())?;
        project.broll_beats.extend(beats);
    }

    // Transcribe main clip(s) and compute prosody
    let mut used_backend = stt_backend.clone();
    let main_clips: Vec<Clip> = project
        .clips
        .iter()
        .filter(|c| c.role == "main")
        .cloned()
        .collect();

    for mclip in &main_clips {
        let wav_path = cache_dir.join(format!("clip_{}.wav", mclip.id));
        if !wav_path.exists() {
            continue;
        }
        let buf = if Some(mclip.id) == main_clip_id {
            main_wav_buf.clone().unwrap()
        } else {
            dsp::read_wav_f32(&wav_path)?
        };
        let vad = if Some(mclip.id) == main_clip_id {
            main_vad.clone().unwrap()
        } else {
            dsp::detect_speech_segments(&buf)
        };

        eprintln!(
            "[ingest] Transcribing {} via '{}' ({} VAD segments)...",
            mclip.name,
            stt_backend,
            vad.speech.len()
        );
        let (backend_used, segs) = stt::transcribe(&wav_path, &stt_backend, &vad.speech);
        used_backend = backend_used;

        for seg in segs {
            let prosody = dsp::utterance_prosody(
                &buf,
                seg.start,
                seg.end,
                seg.words.len(),
                mclip.rms_db,
            );
            let line_id = project.lines.len();
            project.lines.push(Line {
                id: line_id,
                beat: String::new(),
                clip_id: mclip.id,
                start: seg.start,
                end: seg.end,
                text: seg.text,
                keep: true,
                cut_reason: String::new(),
                take_group: 0,
                take_index: 1,
                take_count: 1,
                energy_db: prosody.energy_db,
                wpm: prosody.wpm,
                delivery: prosody.delivery,
                camera_clip_id: mclip.id,
                broll_beat_id: -1,
                words: seg.words,
            });
        }
    }
    project.stt_backend = used_backend;

    // Run initial Director + Cinematographer pass
    eprintln!("[ingest] Running Director + Cinematographer pass...");
    director::direct_project(&mut project)?;

    // Mix crossfaded preview audio so live playback plays the real room-tone joins
    if !project.timeline.is_empty() {
        let preview_wav = cache_dir.join("preview_mix.wav");
        if dsp::mix_timeline(&project, &cache_dir, &preview_wav).is_ok() {
            project.preview_audio = preview_wav.to_string_lossy().to_string();
        }
    }

    project.save(&out_edl_abs)?;
    println!(
        "Ingested {} clip(s), {} line(s), {} timeline segment(s) -> {}",
        project.clips.len(),
        project.lines.len(),
        project.timeline.len(),
        out_edl_abs.display()
    );
    Ok(())
}

fn cmd_direct(args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        return Err("direct requires <project.edl.json>".to_string());
    }
    let edl_path = abs_path(Path::new(&args[0]));
    let mut project = Project::load(&edl_path)?;

    let mut rebuild_only = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--rebuild-only" => {
                rebuild_only = true;
            }
            "--edit" => {
                i += 1;
                let m = args.get(i).ok_or("--edit requires light|tight")?;
                match m.as_str() {
                    "light" | "tight" => {
                        project.dials.edit_mode = m.clone();
                        project.dials.pacing = if m == "tight" { 0.8 } else { 0.45 };
                    }
                    _ => return Err(format!("Unsupported --edit '{}', expected light|tight", m)),
                }
            }
            "--motion" => {
                i += 1;
                let m = args.get(i).ok_or("--motion requires subtle|off")?;
                match m.as_str() {
                    "subtle" | "off" => {
                        project.dials.motion = m.clone();
                        project.dials.visual_energy = if m == "off" { 0.0 } else { 0.45 };
                    }
                    _ => return Err(format!("Unsupported --motion '{}', expected subtle|off", m)),
                }
            }
            "--prompt" => {
                i += 1;
                project.prompt = args.get(i).ok_or("--prompt requires a value")?.clone();
                project.director_cache_hash.clear(); // force re-direct on new prompt
            }
            "--pacing" => {
                i += 1;
                project.dials.pacing = args
                    .get(i)
                    .ok_or("--pacing requires a float")?
                    .parse::<f64>()
                    .map_err(|_| "Invalid --pacing value")?
                    .clamp(0.0, 1.0);
                project.dials.edit_mode = if project.dials.pacing >= 0.65 {
                    "tight".to_string()
                } else {
                    "light".to_string()
                };
            }
            "--energy" => {
                i += 1;
                project.dials.visual_energy = args
                    .get(i)
                    .ok_or("--energy requires a float")?
                    .parse::<f64>()
                    .map_err(|_| "Invalid --energy value")?
                    .clamp(0.0, 1.0);
                project.dials.motion = if project.dials.visual_energy <= 0.05 {
                    "off".to_string()
                } else {
                    "subtle".to_string()
                };
            }
            "--polish" => {
                i += 1;
                project.dials.audio_polish = args
                    .get(i)
                    .ok_or("--polish requires a float")?
                    .parse::<f64>()
                    .map_err(|_| "Invalid --polish value")?
                    .clamp(0.0, 1.0);
            }
            "--look" => {
                i += 1;
                let look = args.get(i).ok_or("--look requires clean|cinema|social")?;
                match look.as_str() {
                    "clean" | "cinema" | "social" => project.dials.look = look.clone(),
                    _ => return Err(format!("Unsupported look '{}', expected clean|cinema|social", look)),
                }
            }
            flag => return Err(format!("Unknown direct option: {}", flag)),
        }
        i += 1;
    }

    if rebuild_only {
        director::rebuild_timeline(&mut project)?;
    } else {
        director::direct_project(&mut project)?;
    }

    let project_dir = edl_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let cache_dir = project_dir.join("cache");
    if !project.timeline.is_empty() && cache_dir.exists() {
        let preview_wav = cache_dir.join("preview_mix.wav");
        if dsp::mix_timeline(&project, &cache_dir, &preview_wav).is_ok() {
            project.preview_audio = preview_wav.to_string_lossy().to_string();
        }
    }

    project.save(&edl_path)?;
    println!(
        "Directed {} timeline segment(s), {} note(s) -> {}",
        project.timeline.len(),
        project.notes.len(),
        edl_path.display()
    );
    Ok(())
}

fn cmd_export(args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        return Err("export requires <project.edl.json> --out <movie.mp4>".to_string());
    }
    let edl_path = abs_path(Path::new(&args[0]));
    let mut out_mp4: Option<PathBuf> = None;
    let mut captions = false;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--out" | "-o" => {
                i += 1;
                out_mp4 = Some(PathBuf::from(
                    args.get(i).ok_or("--out requires a path")?,
                ));
            }
            "--captions" => {
                captions = true;
            }
            flag => return Err(format!("Unknown export option: {}", flag)),
        }
        i += 1;
    }

    let out_path = out_mp4.ok_or("export requires --out <movie.mp4>")?;
    let project = Project::load(&edl_path)?;
    let project_dir = edl_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));

    export::export_project(&project, &project_dir, &out_path, captions)?;
    println!("Exported -> {}", out_path.display());
    Ok(())
}

fn cmd_play(args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        return Err("play requires <project.edl.json>".to_string());
    }
    let edl_path = abs_path(Path::new(&args[0]));
    let project = Project::load(&edl_path)?;
    let (uri, split_audio) = edl::build_mpv_edl(&project);
    println!("{}", uri);

    let mut cmd = Command::new("mpv");
    cmd.arg("--hwdec=auto");
    if split_audio {
        cmd.arg("--aid=2");
    }
    cmd.arg(&uri);

    let status = cmd
        .status()
        .map_err(|e| format!("Failed to launch mpv: {}", e))?;
    if !status.success() {
        return Err(format!("mpv exited with status {}", status));
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        usage();
        return ExitCode::from(1);
    }

    let result = match args[1].as_str() {
        "ingest" => cmd_ingest(&args[2..]),
        "direct" => cmd_direct(&args[2..]),
        "export" => cmd_export(&args[2..]),
        "play" => cmd_play(&args[2..]),
        "-h" | "--help" | "help" => {
            usage();
            Ok(())
        }
        other => Err(format!("Unknown subcommand '{}'", other)),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {}", e);
            ExitCode::from(1)
        }
    }
}
