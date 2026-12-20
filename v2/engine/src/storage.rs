//! Cache names are local to a project and tied to the actual input files.
use crate::{
    edl::{Clip, Project},
    media,
};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::Write,
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::{Path, PathBuf},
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
