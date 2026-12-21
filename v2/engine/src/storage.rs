//! Cache names are local to a project and tied to the actual input files.
use crate::{
    edl::{Clip, Project},
    media,
};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::Write,
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

pub fn identity(path: &Path) -> Result<String, String> {
    let m = path
        .metadata()
        .map_err(|e| format!("Cannot open {}: {e}", path.display()))?;
    if !m.is_file() {
        return Err("Choose a regular media file".into());
    }
    let mut h = Sha256::new();
    h.update(path.as_os_str().as_encoded_bytes());
    h.update(format!(
        ":{}:{}:{}:{}:{}:{}:{}",
        m.dev(),
        m.ino(),
        m.len(),
        m.mtime(),
        m.mtime_nsec(),
        m.ctime(),
        m.ctime_nsec()
    ));
    Ok(format!("{:x}", h.finalize()))
}

pub fn publish(dest: &Path, data: &[u8], replace: bool) -> Result<(), String> {
    let mut tmp = tempfile::NamedTempFile::new_in(dest.parent().unwrap_or(Path::new(".")))
        .map_err(|e| e.to_string())?;
    tmp.write_all(data)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    if replace {
        tmp.persist(dest)
    } else {
        tmp.persist_noclobber(dest)
    }
    .map_err(|e| format!("Cannot save {}: {e}", dest.display()))?;
    Ok(())
}

pub fn workspace(edl: &Path) -> Result<(PathBuf, File), String> {
    let dir = edl.with_added_extension("cache");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .map_err(|e| e.to_string())?;
    let lock = File::create(dir.join(".lock")).map_err(|e| e.to_string())?;
    lock.try_lock()
        .map_err(|_| "This project is busy. Try again shortly.")?;
    Ok((dir, lock))
}

pub fn verify_sources(p: &Project) -> Result<(), String> {
    if !p.music_path.is_empty() {
        let key = identity(Path::new(&p.music_path))?;
        if !p.story.music_source.is_empty() && key != p.story.music_source {
            return Err("The music changed. Reimport it before continuing.".into());
        }
    }
    for c in &p.clips {
        let key = identity(Path::new(&c.path))?;
        if let Some(previous) = p.story.sources.get(&c.id) {
            if *previous != key {
                return Err(format!(
                    "{} changed. Import the new recording before continuing.",
                    c.name
                ));
            }
        } else {
            return Err(format!("Missing source fingerprint for {}.", c.name));
        }
    }
    Ok(())
}

pub fn check_sources(p: &mut Project) -> Result<(), String> {
    if !p.music_path.is_empty() {
        let key = identity(Path::new(&p.music_path))?;
        if !p.story.music_source.is_empty() && key != p.story.music_source {
            return Err("The music changed. Reimport it before continuing.".into());
        }
        p.story.music_source = key;
    }
    for c in &mut p.clips {
        let path = Path::new(&c.path);
        let key = identity(path)?;
        if let Some(previous) = p.story.sources.get(&c.id) {
            if *previous != key {
                return Err(format!(
                    "{} changed. Import the new recording before continuing.",
                    c.name
                ));
            }
        } else {
            // Legacy projects may have taken geometry from an embedded thumbnail.
            let probe = media::probe(path)?;
            c.width = probe.width;
            c.height = probe.height;
            c.fps = probe.fps;
            c.duration = probe.duration;
            p.story.sources.insert(c.id, key);
        }
    }
    Ok(())
}

pub fn audio(c: &Clip, cache: &Path) -> Result<Option<PathBuf>, String> {
    let path = Path::new(&c.path);
    let dest = cache.join(format!("{}-a0.wav", identity(path)?));
    if !dest.is_file() {
        if !media::probe(path)?.has_audio {
            return Ok(None);
        }
        let tmp = tempfile::Builder::new()
            .suffix(".wav")
            .tempfile_in(cache)
            .map_err(|e| e.to_string())?;
        media::decode_wav_48k(path, tmp.path())?;
        tmp.persist(&dest).map_err(|e| e.to_string())?;
    }
    Ok(Some(dest))
}

fn is_evictable_cache_file(path: &Path, in_render: bool) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    if in_render {
        return name.starts_with("span_")
            && (name.ends_with(".mp4") || name.ends_with(".ass"));
    }
    name == "mix.wav"
        || (name.starts_with("preview-") && name.ends_with(".wav"))
        || (name.starts_with("join-") && (name.ends_with(".jpg") || name.ends_with("-live.mp4")))
        || (name.starts_with("shot-") && name.ends_with(".jpg"))
        || (name.starts_with("opening-") && name.ends_with(".jpg"))
        || (name.starts_with("music-") && name.ends_with(".wav"))
}

fn collect_protected(p: &Project, cache: &Path) -> HashSet<PathBuf> {
    let mut keep = HashSet::new();
    let mut protect = |path: PathBuf| {
        if !path.as_os_str().is_empty() {
            keep.insert(path);
        }
    };
    if !p.preview_audio.is_empty() {
        protect(PathBuf::from(&p.preview_audio));
    }
    if !p.story.poster.is_empty() {
        protect(PathBuf::from(&p.story.poster));
    }
    for t in p.story.thumbs.values() {
        protect(PathBuf::from(t));
    }
    for name in p.story.screen.holds.values() {
        protect(cache.join(name));
        protect(cache.join(crate::joins::live_clip_name(name)));
    }
    for fp in p.story.sources.values() {
        protect(cache.join(format!("{fp}-a0.wav")));
        protect(cache.join(format!("proxy-{fp}.mp4")));
        protect(cache.join(format!("proxy-hd-{fp}.mp4")));
    }
    if !p.story.music_source.is_empty() {
        protect(cache.join(format!("music-{}.wav", p.story.music_source)));
    }
    for b in &p.broll_beats {
        if !b.thumb.is_empty() {
            protect(PathBuf::from(&b.thumb));
        }
    }
    // Keep assets referenced by saved cuts so switching versions stays instant.
    for cut in &p.saved_cuts {
        if let Some(pa) = cut.get_str("preview_audio").filter(|s| !s.is_empty()) {
            protect(PathBuf::from(pa));
        }
        if let Some(story) = cut.get("story") {
            if let Some(poster) = story.get_str("poster").filter(|s| !s.is_empty()) {
                protect(PathBuf::from(poster));
            }
            if let Some(ms) = story.get_str("music_source").filter(|s| !s.is_empty()) {
                protect(cache.join(format!("music-{ms}.wav")));
            }
            if let Some(crate::json::JsonValue::Object(thumbs)) = story.get("thumbs") {
                for (_, v) in thumbs {
                    if let Some(s) = v.as_str() {
                        protect(PathBuf::from(s));
                    }
                }
            }
            if let Some(crate::json::JsonValue::Object(holds)) =
                story.get("screen").and_then(|sc| sc.get("holds"))
            {
                for (_, v) in holds {
                    if let Some(name) = v.as_str() {
                        protect(cache.join(name));
                        protect(cache.join(crate::joins::live_clip_name(name)));
                    }
                }
            }
        }
    }
    keep
}

/// Automatically prune stale or oversized generated cache artifacts while strictly
/// preserving active sources, proxies, current cut assets, and saved-cut previews.
pub fn prune_cache(p: &Project, cache: &Path, max_bytes: u64, max_age_secs: u64) -> usize {
    let protected = collect_protected(p, cache);
    let now = SystemTime::now();
    let max_age = Duration::from_secs(max_age_secs);
    let mut total_bytes: u64 = 0;
    let mut evictable: Vec<(PathBuf, u64, SystemTime)> = Vec::new();

    for (dir, in_render) in [(cache.to_path_buf(), false), (cache.join("render"), true)] {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            let len = meta.len();
            total_bytes = total_bytes.saturating_add(len);
            if protected.contains(&path) || !is_evictable_cache_file(&path, in_render) {
                continue;
            }
            let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            evictable.push((path, len, modified));
        }
    }

    let mut removed = 0usize;
    let mut remaining = Vec::with_capacity(evictable.len());
    for (path, len, modified) in evictable {
        let too_old = max_age_secs > 0
            && now
                .duration_since(modified)
                .is_ok_and(|age| age > max_age);
        if too_old {
            if fs::remove_file(&path).is_ok() {
                total_bytes = total_bytes.saturating_sub(len);
                removed += 1;
            }
        } else {
            remaining.push((path, len, modified));
        }
    }

    if total_bytes > max_bytes {
        // Evict oldest-modified generated artifacts first until under budget.
        remaining.sort_by_key(|(_, _, modified)| *modified);
        for (path, len, _) in remaining {
            if total_bytes <= max_bytes {
                break;
            }
            if fs::remove_file(&path).is_ok() {
                total_bytes = total_bytes.saturating_sub(len);
                removed += 1;
            }
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prune_cache_preserves_active_and_evicts_oldest() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = tmp.path();
        let render = cache.join("render");
        fs::create_dir_all(&render).unwrap();

        let active_preview = cache.join("preview-active.wav");
        let stale_preview = cache.join("preview-stale.wav");
        let proxy = cache.join("proxy-fp1.mp4");
        let old_span = render.join("span_0000_old.mp4");
        let newer_span = render.join("span_0001_new.mp4");
        let hold_jpg = cache.join("join-active.jpg");
        let hold_live = cache.join("join-active-live.mp4");
        let stale_join = cache.join("join-stale.jpg");

        fs::write(&active_preview, vec![0u8; 400]).unwrap();
        fs::write(&proxy, vec![0u8; 400]).unwrap();
        fs::write(&hold_jpg, vec![0u8; 200]).unwrap();
        fs::write(&hold_live, vec![0u8; 200]).unwrap();
        fs::write(&old_span, vec![0u8; 600]).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        fs::write(&stale_preview, vec![0u8; 600]).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        fs::write(&stale_join, vec![0u8; 600]).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        fs::write(&newer_span, vec![0u8; 600]).unwrap();

        let mut p = Project::default();
        p.preview_audio = active_preview.to_string_lossy().into_owned();
        p.story.sources.insert(0, "fp1".into());
        p.story.screen.holds.insert(0, "join-active.jpg".into());

        // Total is 3600 bytes; protected is 1200 bytes. Budget of 2000 should evict 3 oldest evictable files.
        let removed = prune_cache(&p, cache, 2000, 7 * 86400);
        assert_eq!(removed, 3);
        assert!(active_preview.is_file(), "active preview must be kept");
        assert!(proxy.is_file(), "active proxy must be kept");
        assert!(hold_jpg.is_file(), "active dissolve hold must be kept");
        assert!(hold_live.is_file(), "active live dissolve clip must be kept");
        assert!(!old_span.exists(), "oldest span should be evicted");
        assert!(!stale_preview.exists(), "stale preview should be evicted");
        assert!(!stale_join.exists(), "stale join should be evicted");
        assert!(newer_span.is_file(), "newest span fits within budget");
    }

    #[test]
    fn prune_cache_preserves_hd_proxy() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = tmp.path();
        let hd_proxy = cache.join("proxy-hd-fp1.mp4");
        fs::write(&hd_proxy, vec![0u8; 400]).unwrap();
        let mut p = Project::default();
        p.story.sources.insert(0, "fp1".into());
        let removed = prune_cache(&p, cache, 0, 0);
        assert_eq!(removed, 0);
        assert!(hd_proxy.is_file(), "active HD proxy must be kept");
    }
}
