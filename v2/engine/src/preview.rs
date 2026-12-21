//! Optional video-only seek cache. The original source always drives export.
use crate::{edl::Project, events, media, storage, story};
use std::{fs, path::Path, process::Command};

/// Build a 1080p HD (up to 1920px) VA-API (or CPU fallback) seek proxy atomically into `cache`
/// for a single clip without taking a project lock, safe to run in the background right after
/// project load/ingest.
pub fn build_clip_proxy(src_path: &Path, duration: f64, source_key: &str, cache: &Path) -> bool {
    if source_key.len() != 64 || !src_path.is_file() || fs::create_dir_all(cache).is_err() {
        return false;
    }
    let dest = cache.join(format!("proxy-hd-{source_key}.mp4"));
    if dest.is_file() {
        return true;
    }
    let Ok(temp) = tempfile::Builder::new().suffix(".mp4").tempfile_in(cache) else {
        return false;
    };
    let vaapi_ok = if Path::new("/dev/dri/renderD128").exists() {
        Command::new("ffmpeg")
            .args([
                "-nostdin",
                "-v",
                "error",
                "-y",
                "-vaapi_device",
                "/dev/dri/renderD128",
                "-hwaccel",
                "vaapi",
                "-hwaccel_output_format",
                "vaapi",
                "-i",
            ])
            .arg(src_path)
            .args([
                "-map",
                "0:V:0",
                "-an",
                "-vf",
                "scale_vaapi=w='min(1920,iw)':h=-2:format=nv12",
                "-fps_mode",
                "passthrough",
                "-c:v",
                "h264_vaapi",
                "-qp",
                "18",
                "-g",
                "12",
                "-bf",
                "0",
            ])
            .arg(temp.path())
            .status()
            .is_ok_and(|s| s.success())
    } else {
        false
    };
    let ok = vaapi_ok
        || Command::new("ffmpeg")
            .args([
                "-nostdin",
                "-v",
                "error",
                "-y",
                "-threads",
                "2",
                "-i",
            ])
            .arg(src_path)
            .args([
                "-map",
                "0:V:0",
                "-an",
                "-vf",
                "scale='min(1920,iw)':-2:flags=lanczos,setsar=1",
                "-fps_mode",
                "passthrough",
                "-c:v",
                "libx264",
                "-threads",
                "2",
                "-preset",
                "veryfast",
                "-crf",
                "18",
                "-g",
                "12",
                "-bf",
                "0",
                "-pix_fmt",
                "yuv420p",
            ])
            .arg(temp.path())
            .status()
            .is_ok_and(|s| s.success());
    if !ok {
        return false;
    }
    if media::probe(temp.path())
        .map(|p| (p.duration - duration).abs() <= 0.15)
        .unwrap_or(false)
    {
        let _ = temp.persist_noclobber(&dest);
        return dest.is_file();
    }
    false
}

pub fn prepare(args: &[String]) -> Result<(), String> {
    let path = super::abs_path(Path::new(args.first().ok_or("Expected project")?));
    let (cache, _lock) = storage::workspace(&path)?;
    if args.get(1).map(String::as_str) != Some("--revision") {
        return Err("Expected revision".into());
    }
    super::verify_revision(&path, args.get(2).ok_or("Missing revision")?)?;
    let mut p = Project::load(&path)?;
    storage::check_sources(&mut p)?;
    let mut staged = vec![];
    let mut seen = std::collections::HashSet::new();
    for c in p
        .clips
        .iter()
        .filter(|c| p.timeline.iter().any(|s| s.video_clip_id == c.id))
    {
        let key = &p.story.sources[&c.id];
        let dest = cache.join(format!("proxy-hd-{key}.mp4"));
        if dest.exists() || !seen.insert(key.clone()) {
            continue;
        }
        events::stage(&format!("Optimizing {} for seeking", c.name));
        let temp = tempfile::Builder::new()
            .suffix(".mp4")
            .tempfile_in(&cache)
            .map_err(|e| e.to_string())?;
        let vaapi_ok = if std::path::Path::new("/dev/dri/renderD128").exists() {
            Command::new("ffmpeg")
                .args([
                    "-nostdin",
                    "-v",
                    "error",
                    "-y",
                    "-vaapi_device",
                    "/dev/dri/renderD128",
                    "-hwaccel",
                    "vaapi",
                    "-hwaccel_output_format",
                    "vaapi",
                    "-i",
                    &c.path,
                    "-map",
                    "0:V:0",
                    "-an",
                    "-vf",
                    "scale_vaapi=w='min(1920,iw)':h=-2:format=nv12",
                    "-fps_mode",
                    "passthrough",
                    "-c:v",
                    "h264_vaapi",
                    "-qp",
                    "18",
                    "-g",
                    "12",
                    "-bf",
                    "0",
                ])
                .arg(temp.path())
                .status()
                .is_ok_and(|s| s.success())
        } else {
            false
        };
        let status_ok = if vaapi_ok {
            true
        } else {
            Command::new("ffmpeg")
                .args([
                    "-nostdin",
                    "-v",
                    "error",
                    "-y",
                    "-threads",
                    "4",
                    "-i",
                    &c.path,
                    "-map",
                    "0:V:0",
                    "-an",
                    "-vf",
                    "scale='min(1920,iw)':-2:flags=lanczos,setsar=1",
                    "-fps_mode",
                    "passthrough",
                    "-c:v",
                    "libx264",
                    "-threads",
                    "4",
                    "-preset",
                    "veryfast",
                    "-crf",
                    "18",
                    "-g",
                    "12",
                    "-bf",
                    "0",
                    "-pix_fmt",
                    "yuv420p",
                ])
                .arg(temp.path())
                .status()
                .map_err(|e| e.to_string())?
                .success()
        };
        if !status_ok || (media::probe(temp.path())?.duration - c.duration).abs() > 0.1 {
            return Err("Could not verify seek cache".into());
        }
        staged.push((temp, dest));
    }
    storage::check_sources(&mut p)?;
    events::publish("Saving optimized preview")?;
    for (file, dest) in staged {
        file.persist_noclobber(dest).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn recover(args: &[String]) -> Result<(), String> {
    let path = super::abs_path(Path::new(args.first().ok_or("Expected project")?));
    let dest = super::abs_path(Path::new(args.get(1).ok_or("Choose a new project path")?));
    if dest.exists() {
        return Err("Choose a new project path".into());
    }
    let (old, _a) = storage::workspace(&path)?;
    let (cache, _b) = storage::workspace(&dest)?;
    let mut p = Project::load(&path)?;
    let mut checked = std::collections::HashSet::new();
    let mut verify = |cut: &mut Project| -> Result<(), String> {
        for c in &cut.clips {
            let source = Path::new(&c.path);
            let key = storage::identity(source)?;
            if let Some(previous) = cut.story.sources.get(&c.id) {
                if previous == &key {
                    continue;
                }
                if !checked.insert((previous.clone(), key.clone())) {
                    continue;
                }
                events::stage("Checking recording against cached audio");
                let info = media::probe(source)?;
                if previous.len() != 64
                    || !previous.bytes().all(|v| v.is_ascii_hexdigit())
                    || info.width != c.width
                    || info.height != c.height
                    || (info.duration - c.duration).abs() > 0.01
                {
                    return Err("Source geometry or length changed. Import a new project.".into());
                }
                let wav =
                    storage::audio(c, &cache)?.ok_or("No audio to verify. Reimport the source.")?;
                fn hash(path: &Path) -> Result<Vec<u8>, String> {
                    use sha2::{Digest, Sha256};
                    let mut h = Sha256::new();
                    std::io::copy(
                        &mut fs::File::open(path).map_err(|e| e.to_string())?,
                        &mut h,
                    )
                    .map_err(|e| e.to_string())?;
                    Ok(h.finalize().to_vec())
                }
                if hash(&wav)? != hash(&old.join(format!("{previous}-a0.wav")))? {
                    return Err("Recording differs from cached audio. Import a new project.".into());
                }
            }
        }
        cut.story.sources.clear();
        storage::check_sources(cut)
    };
    verify(&mut p)?;
    for snapshot in &mut p.saved_cuts {
        let mut cut = Project::from_json(snapshot)?;
        verify(&mut cut)?;
        *snapshot = cut.to_json();
    }
    crate::director::rebuild_timeline(&mut p)?;
    story::finish(&mut p, &cache)?;
    events::publish("Saving recovered copy")?;
    storage::publish(&dest, p.to_json().to_pretty_string().as_bytes(), false)?;
    events::stored(&dest)
}
