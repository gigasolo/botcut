mod alternatives;
mod ask;
mod campaign;
mod color;
mod director;
mod dsp;
mod edl;
mod events;
mod evidence;
mod export;
mod joins;
mod json;
mod media;
mod preview;
mod proof;
mod qwen;
mod screen;
mod storage;
mod story;
mod stt;
#[path = "../../transitions.rs"]
mod transitions;
mod vision_director;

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
         \x20 botcut-engine ingest <file1> [file2 ...] --out <project.edl.json> [--mode demo|update|cleanup] [--brief TEXT] [--seconds N] [--reference VERSION] [--transcript FILE] [--stt local|vad|superwhisper|xai] [--ranker local|vision|auto|huey|duey] [--cloud-director] [--edit light|tight] [--motion subtle|off] [--broll <file>] [--music <file>] [--prompt \"...\"]\n\
         \x20 botcut-engine direct <project.edl.json> [--new-cut | --switch-cut N | --ask local|huey|duey|grok TEXT] [--strategy balanced|action|benefit|all] [--review-timing] [--voice original|speech] [--caption-style classic|bold|words] [--headline TEXT] [--brand TEXT] [--screen studio,frame,waits,dissolve,black,redact|off] [--pointer-track FILE] [--ranker local|vision|auto|huey|duey] [--music FILE] [--broll FILE] [--edit light|tight] [--motion subtle|off] [--mode demo|update|cleanup] [--brief TEXT] [--seconds N] [--reference VERSION] [--replace-shot INDEX FILE] [--cloud-director] [--rebuild-only] [--prompt \"...\"] [--pacing 0.0..1.0] [--energy 0.0..1.0] [--polish 0.0..1.0] [--look clean|cinema|social]\n\
         \x20 botcut-engine export <project.edl.json> --out <movie.mp4> [--captions] [--reviewed-masks] [--replace]\n\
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
    let mut story = story::Story::default();
    let mut transcript = None;
    let mut cloud = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" | "-o" => {
                i += 1;
                out_path = Some(PathBuf::from(args.get(i).ok_or("--out requires a path")?));
            }
            "--ranker" => {
                i += 1;
                story.ranker = args.get(i).ok_or("Missing ranker")?.clone();
            }
            "--mode" => {
                i += 1;
                story.mode = args.get(i).ok_or("Missing mode")?.clone();
            }
            "--seconds" => {
                i += 1;
                story.limit = args
                    .get(i)
                    .ok_or("Missing duration")?
                    .parse()
                    .map_err(|_| "Invalid duration")?;
            }
            "--brief" => {
                i += 1;
                story.brief = args.get(i).ok_or("Missing brief")?.clone();
            }
            "--reference" => {
                i += 1;
                story.reference = args.get(i).ok_or("Missing reference")?.clone();
            }
            "--transcript" => {
                i += 1;
                transcript = Some(
                    fs::read_to_string(args.get(i).ok_or("Missing transcript")?)
                        .map_err(|e| e.to_string())?,
                );
            }
            "--cloud-director" => cloud = true,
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
    if out_edl_abs.exists() {
        return Err("Choose a new project filename.".into());
    }
    if !matches!(
        stt_backend.as_str(),
        "auto" | "local" | "vad" | "xai" | "superwhisper"
    ) {
        return Err("Unknown transcription provider".into());
    }
    if transcript.is_some() && inputs.len() != 1 {
        return Err("Supply one source per imported transcript".into());
    }
    if !prompt.is_empty() && !cloud {
        return Err(
            "Use --brief for local editing or --cloud-director to send transcript text.".into(),
        );
    }
    story.validate()?;
    let (cache_dir, _lock) = storage::workspace(&out_edl_abs)?;
    let mut project = Project::default();
    project.story = story;
    project.prompt = prompt;
    project.music_path = music_path;
    project.dials.edit_mode = edit_mode;
    project.dials.motion = motion;
    if let Some(stem) = inputs[0].file_stem().and_then(|s| s.to_str()) {
        project.title = stem.to_string();
    }

    events::stage("Checking media support");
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

    for (index, raw_path) in inputs.iter().enumerate() {
        let abs = abs_path(raw_path);
        let name = abs
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("clip.mp4")
            .to_string();
        events::emit(
            "probe",
            &format!("Reading {} of {} · {name}", index + 1, inputs.len()),
            index,
            inputs.len(),
        );
        eprintln!("[ingest] Probing {}...", name);
        let info = media::probe(&abs)?;

        let clip_id = project.clips.len();
        let wav_path = cache_dir.join(format!("{}-a0.wav", storage::identity(&abs)?));

        let mut rms_db = -60.0;
        let mut waveform = vec![0.0; 160];
        let mut role = "main".to_string();
        let mut sync_of = -1i64;
        let mut sync_offset = 0.0f64;
        let mut sync_confidence = 0.0;

        if info.has_audio {
            events::stage("Preparing audio");
            eprintln!("[ingest] Decoding 48 kHz audio for {}...", name);
            media::decode_wav_48k(&abs, &wav_path)?;
            let buf = dsp::read_wav_f32(&wav_path)?;
            waveform = dsp::waveform_peaks(&buf, 160);
            let vad = dsp::detect_speech_segments(&buf);
            rms_db = vad.median_rms_db;

            project.story.silences.insert(clip_id, vad.silences.clone());
            if !vad.speech.is_empty() && main_clip_id.is_none() {
                sync_confidence = 1.;
                project.silences = vad.silences.clone();
                main_clip_id = Some(clip_id);
                main_wav_buf = Some(buf);
                main_vad = Some(vad);
            } else if let (Some(ref mbuf), Some(mid)) = (&main_wav_buf, main_clip_id) {
                events::stage("Checking camera sync");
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
                } else if vad.speech.is_empty() && project.story.mode != "cleanup" {
                    role = "broll".to_string();
                } else {
                    eprintln!(
                        "[ingest] Weak 2-cam sync for {} (confidence {:.2}) — staying single-camera.",
                        name, sync.confidence
                    );
                    // Unrelated takes stay sequential.
                }
            }
        } else {
            role = "main".into();
        }
        if !info.has_audio
            || project
                .story
                .silences
                .get(&clip_id)
                .is_some_and(|s| s.len() == 1 && s[0].1 - s[0].0 >= info.duration - 0.05)
        {
            project.story.silent.push(clip_id);
        }

        let sample_ts = info.duration * 0.25;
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
        let rms_db = -60.0;
        let waveform = vec![0.0; 160];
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

    if project.story.mode != "cleanup"
        && project
            .clips
            .iter()
            .any(|c| c.role == "main" && !project.story.silent.contains(&c.id))
    {
        for c in &mut project.clips {
            if project.story.silent.contains(&c.id) {
                c.role = "broll".into();
            }
        }
    }
    storage::check_sources(&mut project)?;
    // Automatically match secondary camera colors and track moving speaker eye points
    color::match_project_cameras(&mut project);
    for clip in project
        .clips
        .iter()
        .filter(|c| matches!(c.role.as_str(), "main" | "angle") && c.duration >= 4.0)
        .cloned()
        .collect::<Vec<_>>()
    {
        let track = media::detect_eye_track(Path::new(&clip.path), clip.duration, 24);
        if !track.is_empty() {
            project.story.eye_tracks.insert(clip.id, track);
        }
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
        if project.story.silent.contains(&mclip.id) && transcript.is_none() {
            story::silent_lines(&mut project, mclip);
            continue;
        }
        let Some(wav_path) = storage::audio(mclip, &cache_dir)? else {
            story::silent_lines(&mut project, mclip);
            continue;
        };
        let buf = if Some(mclip.id) == main_clip_id {
            main_wav_buf.take().unwrap()
        } else {
            dsp::read_wav_f32(&wav_path)?
        };
        let vad = if Some(mclip.id) == main_clip_id {
            main_vad.take().unwrap()
        } else {
            dsp::detect_speech_segments(&buf)
        };

        eprintln!(
            "[ingest] Transcribing {} via '{}' ({} VAD segments)...",
            mclip.name,
            stt_backend,
            vad.speech.len()
        );
        if transcript.is_some() {
            events::stage("Reading transcript")
        } else {
            events::stage(match stt_backend.as_str() {
                "superwhisper" => "Transcribing with Superwhisper",
                "vad" => "Detecting speech",
                "xai" => "Transcribing with xAI",
                _ => "Transcribing on this device",
            })
        }
        let (backend_used, segs) = if let Some(raw) = &transcript {
            project.story.silent.retain(|id| *id != mclip.id);
            (
                "import".to_string(),
                stt::parse_whisper_json(raw, &vad.speech)
                    .ok_or("Expected timed transcript JSON")?,
            )
        } else {
            stt::transcribe(&wav_path, &stt_backend, &vad.speech)
        };
        if stt_backend == "superwhisper" && backend_used == "vad" {
            return Err("Superwhisper did not return a transcript. Check its processing mode or choose Local Whisper.".into());
        }
        if segs.is_empty() {
            story::silent_lines(&mut project, mclip);
            continue;
        }
        if backend_used == "vad" {
            project.story.untimed.push(mclip.id);
        }
        used_backend = backend_used;

        for mut seg in segs {
            if seg.start < 0.
                || seg.end <= seg.start
                || seg.start >= mclip.duration
                || seg.end > mclip.duration + 0.5
            {
                return Err("Transcript does not fit this recording.".into());
            }
            seg.end = seg.end.min(mclip.duration);
            if used_backend == "vad" {
                seg.words.clear();
                seg.text = "Audio only".into();
            }
            let prosody =
                dsp::utterance_prosody(&buf, seg.start, seg.end, seg.words.len(), mclip.rms_db);
            let line_id = project.lines.len();
            if seg.measured
                && seg.words.iter().all(|w| {
                    w.start >= seg.start - 0.05 && w.end <= seg.end + 0.05 && w.end > w.start
                })
                && seg.words.windows(2).all(|w| w[0].end <= w[1].start)
            {
                project.story.aligned.push(line_id);
            } else {
                project.story.estimated.push(line_id);
            }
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

    story::index(&mut project)?;
    events::stage("Selecting moments");
    eprintln!("[ingest] Selecting moments…");
    if cloud {
        director::direct_with_provider(&mut project, true)?;
    } else {
        director::direct_project(&mut project)?;
    }
    story::finish(&mut project, &cache_dir)?;
    storage::check_sources(&mut project)?;
    events::publish("Saving first cut")?;
    storage::publish(
        &out_edl_abs,
        project.to_json().to_pretty_string().as_bytes(),
        false,
    )?;
    events::stored(&out_edl_abs)?;
    println!(
        "Ingested {} clip(s), {} line(s), {} timeline segment(s) -> {}",
        project.clips.len(),
        project.lines.len(),
        project.timeline.len(),
        out_edl_abs.display()
    );
    Ok(())
}

// The editor passes a digest of the last revision it actually displayed.
// Compare under the project lock, before accepting undo or any other snapshot.
fn verify_revision(path: &Path, expected: &str) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(fs::read(path).map_err(|e| e.to_string())?);
    if format!("{digest:x}") != expected {
        return Err("This project changed in another window. Reopen it before editing.".into());
    }
    Ok(())
}

fn cmd_direct(args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        return Err("direct requires <project.edl.json>".to_string());
    }
    let edl_path = abs_path(Path::new(&args[0]));
    let (cache_dir, _lock) = storage::workspace(&edl_path)?;
    use sha2::Digest;
    let base_hash = sha2::Sha256::digest(fs::read(&edl_path).map_err(|e| e.to_string())?);
    let mut project = Project::load(&edl_path)?;
    let offset = if args.get(1).is_some_and(|v| v == "--revision") {
        3
    } else {
        1
    };
    if args.get(offset).is_some_and(|v| v == "--ask") {
        if offset == 3 {
            verify_revision(&edl_path, &args[2])?
        }
        let [route, text] = &args[offset + 1..] else {
            return Err("Use --ask EDITOR INSTRUCTION".into());
        };
        storage::check_sources(&mut project)?;
        ask::apply(&mut project, route, text)?;
        story::finish(&mut project, &cache_dir)?;
        storage::check_sources(&mut project)?;
        verify_revision(&edl_path, &format!("{:x}", base_hash))?;
        events::publish(&format!("Saving V{}", project.cut_id))?;
        project.save(&edl_path)?;
        events::stored(&edl_path)?;
        println!("{}", project.story.summary);
        return Ok(());
    }
    let mut new_cut = false;
    let mut review = false;
    let mut visual = false;
    let mut picture_only = false;
    let mut switch = None;
    let mut revision_checked = false;
    let mut edited = false;
    let mut music_changed = false;
    let original = project.clone();
    let previous_waits = project.story.screen.waits;
    let previous_frame = project.story.screen.frame;
    let mut cloud = false;
    let mut recut = false;
    let mut note = false;

    let mut rebuild_only = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--revision" => {
                revision_checked = true;
                i += 1;
                verify_revision(&edl_path, args.get(i).ok_or("Missing revision")?)?;
            }
            "--headline" => {
                visual = true;
                i += 1;
                let h = args.get(i).ok_or("Missing headline")?;
                if h.chars().count() > 80 {
                    return Err("Headline must be 80 characters or fewer.".into());
                }
                project.story.headline = h.trim().to_string();
            }
            "--brand" => {
                visual = true;
                i += 1;
                let b = args.get(i).ok_or("Missing brand name")?;
                if b.chars().count() > 48 {
                    return Err("Brand name must be 48 characters or fewer.".into());
                }
                project.story.brand_name = b.trim().to_string();
            }
            "--accent" | "--terms" => {
                visual = true;
                let key = &args[i];
                i += 1;
                let v = args.get(i).ok_or("Expected a brand setting")?;
                match key.as_str() {
                    "--accent" if matches!(v.as_str(), "default" | "mint" | "sky" | "gold") => {
                        project.story.accent = v.clone()
                    }
                    "--terms"
                        if v.len() <= 300
                            && v.split_whitespace()
                                .all(|t| t.chars().all(|c| c.is_alphanumeric() || c == '-')) =>
                    {
                        project.story.terms = v.clone()
                    }
                    _ => return Err("Check the brand color and product spellings".into()),
                }
            }
            "--voice" | "--caption-style" => {
                visual = true;
                let key = &args[i];
                i += 1;
                let value = args.get(i).ok_or("Missing finish option")?.as_str();
                match (key.as_str(), value) {
                    ("--voice", "original" | "speech") => project.story.speech = value == "speech",
                    ("--caption-style", "classic" | "bold" | "words") => {
                        project.story.caption_style = value.into()
                    }
                    _ => return Err("Unknown voice or caption style".into()),
                }
            }
            "--picture-only" => {
                picture_only = true;
                new_cut = true;
            }
            "--pointer-track" => {
                i += 1;
                visual = true;
                screen::pointer(&mut project, args.get(i).ok_or("Missing pointer track")?)?;
            }
            "--screen" => {
                i += 1;
                visual = true;
                let options = args.get(i).ok_or("Missing screen options")?;
                let screen = &mut project.story.screen;
                screen.frame = false;
                screen.waits = false;
                screen.fade = false;
                screen.dissolve = false;
                screen.black = false;
                screen.redact = false;
                for opt in options.split(',') {
                    match opt {
                        "off" if options == "off" => {}
                        "studio" => screen.studio = true,
                        "frame" => screen.frame = true,
                        "waits" => screen.waits = true,
                        "redact" => screen.redact = true,
                        "fade" => screen.fade = true,
                        "dissolve" => screen.dissolve = true,
                        "black" => screen.black = true,
                        _ => return Err("Unknown screen option".into()),
                    }
                }
                if [screen.dissolve, screen.fade, screen.black]
                    .into_iter()
                    .filter(|x| *x)
                    .count()
                    > 1
                {
                    return Err("Choose one transition".into());
                }
                if screen.redact && screen.frame {
                    return Err("Disable auto frame when masking.".into());
                }
            }
            "--review-timing" => review = true,
            "--strategy" => {
                i += 1;
                project.story.strategy = args.get(i).ok_or("Missing strategy")?.clone();
                recut = true
            }
            "--new-cut" => {
                new_cut = true;
                recut = true;
            }
            "--switch-cut" => {
                i += 1;
                switch = Some(
                    args.get(i)
                        .ok_or("Missing cut number")?
                        .parse::<usize>()
                        .map_err(|_| "Invalid cut number")?,
                );
            }
            "--ranker" => {
                i += 1;
                project.story.ranker = args.get(i).ok_or("Missing ranker")?.clone();
                recut = true;
            }
            "--replace-shot" => {
                edited = true;
                i += 1;
                let index = args
                    .get(i)
                    .ok_or("Missing moment index")?
                    .parse()
                    .map_err(|_| "Invalid moment index")?;
                i += 1;
                let path = abs_path(Path::new(args.get(i).ok_or("Missing replacement video")?));
                story::replace_shot(&mut project, index, &path, &cache_dir)?;
            }
            "--music" => {
                music_changed = true;
                i += 1;
                let raw = args.get(i).ok_or("Missing music path")?;
                if raw.trim().is_empty() {
                    project.music_path.clear();
                    project.story.music_source.clear();
                    project.story.summary = "Removed background music.".into();
                } else {
                    let mp = abs_path(Path::new(raw));
                    let _ = media::probe_audio_duration(&mp)?;
                    project.music_path = mp.to_string_lossy().into_owned();
                    project.story.music_source = storage::identity(&mp)?;
                    let name = mp
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("music");
                    project.story.summary = format!("Added background music · {name}");
                }
            }
            "--broll" => {
                edited = true;
                i += 1;
                let raw = args.get(i).ok_or("Missing B-roll video path")?;
                let abs = abs_path(Path::new(raw));
                let info = media::probe(&abs)?;
                if info.width == 0 || info.height == 0 || info.duration < 1.0 {
                    return Err("Choose a video clip at least 1 second long for B-roll.".into());
                }
                let clip_id = project.clips.iter().map(|c| c.id + 1).max().unwrap_or(0);
                let name = abs
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("broll.mp4")
                    .to_string();
                let bclip = Clip {
                    id: clip_id,
                    path: abs.to_string_lossy().into_owned(),
                    name: name.clone(),
                    role: "broll".into(),
                    duration: info.duration,
                    width: info.width,
                    height: info.height,
                    fps: info.fps,
                    sync_of: -1,
                    sync_offset: 0.0,
                    sync_confidence: 0.0,
                    eye_x: 0.50,
                    eye_y: 0.34,
                    rms_db: -60.0,
                    waveform: vec![0.0; 160],
                };
                project
                    .story
                    .sources
                    .insert(clip_id, storage::identity(&abs)?);
                project.clips.push(bclip.clone());
                events::stage(&format!("Slicing B-roll beats for {name}"));
                let next_beat = project.broll_beats.iter().map(|b| b.id + 1).max().unwrap_or(0);
                let beats = media::slice_broll(&bclip, &cache_dir, next_beat)?;
                let added_beats = beats.len();
                project.broll_beats.extend(beats);
                let mut placed = vision_director::auto_lay_broll(&mut project);
                // On very short 2-line cuts where interior-only placement skips everything,
                // cover one non-opening, non-pinned line if a freshly added beat fits cleanly.
                if placed == 0 && added_beats > 0 {
                    let kept: Vec<usize> = project
                        .lines
                        .iter()
                        .enumerate()
                        .filter(|(_, l)| l.keep)
                        .map(|(idx, _)| idx)
                        .collect();
                    if kept.len() >= 2 {
                        for &idx in kept.iter().skip(1) {
                            let line = &project.lines[idx];
                            let dur = line.end - line.start;
                            if line.broll_beat_id >= 0
                                || project.story.pinned.contains(&line.id)
                                || dur < 1.2
                            {
                                continue;
                            }
                            if let Some(beat) = project
                                .broll_beats
                                .iter()
                                .find(|b| b.clip_id == clip_id && (b.end - b.start) >= dur)
                            {
                                project.lines[idx].broll_beat_id = beat.id as i64;
                                placed = 1;
                                break;
                            }
                        }
                    }
                }
                project.story.summary = if placed > 0 {
                    format!("Added B-roll ({name}) · placed across {placed} moment(s)")
                } else {
                    format!("Added B-roll ({name} · {added_beats} beats ready — use Replace on a moment to place)")
                };
            }
            "--edits" => {
                i += 1;
                let edit = Project::load(Path::new(args.get(i).ok_or("Missing edit snapshot")?))?;
                if edit
                    .clips
                    .iter()
                    .filter(|c| c.role != "broll")
                    .map(|c| &c.path)
                    .ne(project
                        .clips
                        .iter()
                        .filter(|c| c.role != "broll")
                        .map(|c| &c.path))
                {
                    return Err("This project changed. Reopen it before editing.".into());
                }
                if edit.cut_id != project.cut_id {
                    return Err("The active cut changed.".into());
                }
                edited = true;
                let saved = std::mem::take(&mut project.saved_cuts);
                project = edit;
                project.saved_cuts = saved;
            }
            "--cloud-director" => cloud = true,
            "--brief" => {
                i += 1;
                project.story.brief = args.get(i).ok_or("Missing brief")?.clone();
                recut = true;
            }
            "--reference" => {
                i += 1;
                project.story.reference = args.get(i).ok_or("Missing reference")?.clone();
                recut = true;
            }
            "--mode" => {
                i += 1;
                project.story.mode = args.get(i).ok_or("Missing mode")?.clone();
                recut = true;
            }
            "--seconds" => {
                i += 1;
                project.story.limit = args
                    .get(i)
                    .ok_or("Missing duration")?
                    .parse()
                    .map_err(|_| "Invalid duration")?;
                recut = true;
            }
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
                note = true;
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
                    _ => {
                        return Err(format!(
                            "Unsupported look '{}', expected clean|cinema|social",
                            look
                        ))
                    }
                }
            }
            flag => return Err(format!("Unknown direct option: {}", flag)),
        }
        i += 1;
    }

    if visual && !new_cut {
        return Err("Screen options require a new cut".into());
    }
    if picture_only && (!visual || recut || cloud || note || review || switch.is_some()) {
        return Err("Change the picture separately from the brief.".into());
    }
    if switch.is_some() {
        if recut || note || cloud || edited || args.len() != if revision_checked { 5 } else { 3 } {
            return Err("Switch cuts separately from editing.".into());
        }
        project = original;
        project.change_cut(switch)?;
    } else if new_cut {
        if edited || music_changed {
            return Err("Create a cut separately from manual edits.".into());
        }
        let mut archived = original;
        archived.change_cut(None)?;
        project.saved_cuts = archived.saved_cuts;
        project.cut_id = archived.cut_id;
        project.story.instruction.clear();
        project.story.summary.clear();
    }
    storage::check_sources(&mut project)?;
    if note && !cloud {
        return Err(
            "Director notes require --cloud-director. Your previous cut is unchanged.".into(),
        );
    }
    if rebuild_only && (recut || note || cloud) {
        return Err("Cannot rebuild and reselect at the same time".into());
    }
    let batch = project.story.strategy == "all";
    if batch {
        if !new_cut || cloud || project.story.mode == "cleanup" {
            return Err(
                "Alternatives require a new demo or update cut without the cloud director.".into(),
            );
        }
        project.story.strategy = "balanced".into();
    }
    if review && (!new_cut || project.story.mode == "cleanup") {
        return Err("Timing review requires a new demo or update cut.".into());
    }
    project.story.validate()?;
    if recut || cloud {
        project.director_cache_hash.clear();
        story::index(&mut project)?;
        events::stage("Selecting moments");
        if batch {
            alternatives::generate(&mut project, &cache_dir, review)?
        } else {
            director::direct_with_provider(&mut project, cloud)?;
        }
    } else if switch.is_none() {
        if picture_only {
            story::index(&mut project)?
        }
        if picture_only && previous_waits == project.story.screen.waits {
            if previous_frame && !project.story.screen.frame {
                for seg in &mut project.timeline {
                    seg.zoom = 1.;
                }
            }
            screen::frame(&mut project);
            story::compile(&mut project)?;
        } else if music_changed && !edited && !picture_only {
            story::compile(&mut project)?;
        } else {
            director::rebuild_timeline(&mut project)?
        }
    }
    if !batch {
        if switch.is_none() {
            project.story.review_notes.clear()
        }
        story::finish(&mut project, &cache_dir)?;
        if review {
            evidence::review(&mut project)?
        }
    }
    if new_cut && !batch {
        let current = project.to_json();
        if let Some(previous) = project.saved_cuts.last() {
            if !visual && current.get("timeline") == previous.get("timeline") {
                project.story.warnings.push(format!(
                    "Same footage as V{}. Try a different brief or change the pinned moments.",
                    previous.get_usize("cut_id").unwrap_or(1)
                ));
            }
        }
    }
    storage::check_sources(&mut project)?;
    verify_revision(&edl_path, &format!("{:x}", base_hash))?;
    events::publish(&format!("Saving V{}", project.cut_id))?;
    project.save(&edl_path)?;
    events::stored(&edl_path)?;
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
    let mut reviewed = false;
    let (cache_dir, _lock) = storage::workspace(&edl_path)?;
    let mut replace = false;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--out" | "-o" => {
                i += 1;
                out_mp4 = Some(PathBuf::from(args.get(i).ok_or("--out requires a path")?));
            }
            "--revision" => {
                i += 1;
                verify_revision(&edl_path, args.get(i).ok_or("Missing revision")?)?;
            }
            "--replace" => replace = true,
            "--reviewed-masks" => reviewed = true,
            "--captions" => {
                captions = true;
            }
            flag => return Err(format!("Unknown export option: {}", flag)),
        }
        i += 1;
    }

    let out_path = out_mp4.ok_or("export requires --out <movie.mp4>")?;
    let mut project = Project::load(&edl_path)?;
    if project.story.sources.is_empty() {
        return Err("Rebuild this legacy project with direct --rebuild-only before export.".into());
    }
    storage::check_sources(&mut project)?;
    if project.timeline.is_empty() {
        return Err("No moments selected".into());
    }
    story::compile(&mut project)?;
    if project.story.screen.redact && !reviewed {
        return Err(
            "Review the masked video, speech and subtitles first. Then pass --reviewed-masks."
                .into(),
        );
    }
    screen::verify(&project)?;
    let dest = abs_path(&out_path);
    if dest == edl_path
        || project
            .clips
            .iter()
            .any(|c| abs_path(Path::new(&c.path)) == dest)
        || (!project.music_path.is_empty() && abs_path(Path::new(&project.music_path)) == dest)
    {
        return Err("Choose an output separate from the source and project".into());
    }
    export::export_project(&project, &cache_dir, &dest, captions, replace)?;
    println!("Exported -> {}", out_path.display());
    Ok(())
}

fn cmd_play(args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        return Err("play requires <project.edl.json>".to_string());
    }
    let edl_path = abs_path(Path::new(&args[0]));
    let project = Project::load(&edl_path)?;
    if project.story.screen.redact {
        return Err("Use the BotCut studio to play masked cuts.".into());
    }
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

/// Spawn a quiet background VA-API seek proxy build for >1080p clips when not yet cached.
pub fn spawn_auto_proxy(src_path: PathBuf, duration: f64, source_key: String, cache: PathBuf) {
    use std::collections::HashSet;
    use std::sync::{Mutex, OnceLock};
    static IN_FLIGHT: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();

    if cache.join(format!("proxy-hd-{source_key}.mp4")).is_file() {
        return;
    }
    let set = IN_FLIGHT.get_or_init(|| Mutex::new(HashSet::new()));
    if !set
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(source_key.clone())
    {
        return;
    }
    std::thread::spawn(move || {
        struct Guard<'a>(&'a Mutex<HashSet<String>>, String);
        impl Drop for Guard<'_> {
            fn drop(&mut self) {
                self.0
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .remove(&self.1);
            }
        }
        let _guard = Guard(set, source_key.clone());
        let _ = preview::build_clip_proxy(&src_path, duration, &source_key, &cache);
    });
}

/// Verify a project file and its source media fingerprints in-process.
pub fn verify_project(path: &Path) -> Result<(), String> {
    let mut p = Project::load(path)?;
    if p.story.sources.is_empty() || !Path::new(&p.preview_audio).is_file() {
        return Err("This project needs a fresh preview. Recover a copy.".into());
    }
    storage::check_sources(&mut p)
}

/// Apply an inline manual edit snapshot (word cut/correction, line toggle, pin/unpin, undo/redo)
/// directly in-process under the project workspace lock without spawning a subprocess.
pub fn fast_inline_edit(
    edl_path: &Path,
    expected_rev: &str,
    edited_json: &str,
) -> Result<(Vec<u8>, String), String> {
    use sha2::{Digest, Sha256};
    let edl_path = abs_path(edl_path);
    let (cache_dir, _lock) = storage::workspace(&edl_path)?;
    let orig_bytes = fs::read(&edl_path).map_err(|e| e.to_string())?;
    let orig_rev = format!("{:x}", Sha256::digest(&orig_bytes));
    if orig_rev != expected_rev {
        return Err("This project changed in another window. Reopen it before editing.".into());
    }
    let mut project = Project::load(&edl_path)?;
    let parsed = json::parse(edited_json).map_err(|e| format!("Invalid edit snapshot: {e}"))?;
    let edit = Project::from_json(&parsed)?;
    if edit
        .clips
        .iter()
        .filter(|c| c.role != "broll")
        .map(|c| &c.path)
        .ne(project
            .clips
            .iter()
            .filter(|c| c.role != "broll")
            .map(|c| &c.path))
    {
        return Err("This project changed. Reopen it before editing.".into());
    }
    if edit.cut_id != project.cut_id {
        return Err("The active cut changed.".into());
    }
    let saved = std::mem::take(&mut project.saved_cuts);
    project = edit;
    project.saved_cuts = saved;
    storage::check_sources(&mut project)?;
    project.story.validate()?;
    director::rebuild_timeline(&mut project)?;
    project.story.review_notes.clear();
    story::finish(&mut project, &cache_dir)?;
    storage::verify_sources(&project)?;
    verify_revision(&edl_path, &orig_rev)?;
    let content = project.to_json().to_pretty_string();
    let bytes = content.into_bytes();
    storage::publish(&edl_path, &bytes, true)?;
    let new_rev = format!("{:x}", Sha256::digest(&bytes));
    Ok((bytes, new_rev))
}

/// Switch active cut version in-process under the project workspace lock.
pub fn fast_switch_cut(
    edl_path: &Path,
    expected_rev: &str,
    cut_id: usize,
) -> Result<(Vec<u8>, String), String> {
    use sha2::{Digest, Sha256};
    let edl_path = abs_path(edl_path);
    let (cache_dir, _lock) = storage::workspace(&edl_path)?;
    let orig_bytes = fs::read(&edl_path).map_err(|e| e.to_string())?;
    let orig_rev = format!("{:x}", Sha256::digest(&orig_bytes));
    if orig_rev != expected_rev {
        return Err("This project changed in another window. Reopen it before editing.".into());
    }
    let mut project = Project::load(&edl_path)?;
    project.change_cut(Some(cut_id))?;
    storage::check_sources(&mut project)?;
    project.story.validate()?;
    story::finish(&mut project, &cache_dir)?;
    storage::verify_sources(&project)?;
    verify_revision(&edl_path, &orig_rev)?;
    let content = project.to_json().to_pretty_string();
    let bytes = content.into_bytes();
    storage::publish(&edl_path, &bytes, true)?;
    let new_rev = format!("{:x}", Sha256::digest(&bytes));
    Ok((bytes, new_rev))
}

pub fn cli_main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        usage();
        return ExitCode::from(1);
    }

    let result = match args[1].as_str() {
        "verify" => args
            .get(2)
            .ok_or_else(|| "Expected project".to_string())
            .and_then(|p| verify_project(Path::new(p))),
        "optimize" => preview::prepare(&args[2..]),
        "recover" => preview::recover(&args[2..]),
        "ingest" => cmd_ingest(&args[2..]),
        "direct" => cmd_direct(&args[2..]),
        "campaign" => campaign::run(&args[2..]),
        "export" => cmd_export(&args[2..]),
        "play" => cmd_play(&args[2..]),
        "-h" | "--help" | "help" => {
            usage();
            Ok(())
        }
        other => Err(format!("Unknown subcommand '{}'", other)),
    };

    match result {
        Ok(()) => {
            events::emit("complete", "Complete", 0, 0);
            ExitCode::SUCCESS
        }
        Err(e) => {
            events::emit("failed", &e, 0, 0);
            eprintln!("error: {}", e);
            ExitCode::from(1)
        }
    }
}
