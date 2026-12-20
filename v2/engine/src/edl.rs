use crate::json::{self, JsonValue};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Dials {
    pub edit_mode: String, // "light" (default) | "tight"
    pub motion: String,    // "subtle" (default) | "off"
    pub pacing: f64,
    pub visual_energy: f64,
    pub audio_polish: f64,
    pub look: String,
}

impl Default for Dials {
    fn default() -> Self {
        Self {
            edit_mode: "light".to_string(),
            motion: "subtle".to_string(),
            pacing: 0.45,
            visual_energy: 0.45,
            audio_polish: 0.85,
            look: "clean".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct GpuInfo {
    pub vaapi_device: String,
    pub encoder: String,
}

impl Default for GpuInfo {
    fn default() -> Self {
        Self {
            vaapi_device: String::new(),
            encoder: "libx264".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Clip {
    pub id: usize,
    pub path: String,
    pub name: String,
    pub role: String,
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub sync_of: i64,
    pub sync_offset: f64,
    pub sync_confidence: f64,
    pub eye_x: f64,
    pub eye_y: f64,
    pub rms_db: f64,
    pub waveform: Vec<f64>,
}

#[derive(Debug, Clone)]
pub struct BrollBeat {
    pub id: usize,
    pub clip_id: usize,
    pub start: f64,
    pub end: f64,
    pub sharpness: f64,
    pub thumb: String,
}

#[derive(Debug, Clone)]
pub struct Word {
    pub text: String,
    pub start: f64,
    pub end: f64,
    pub cut: bool,
    pub cut_reason: String,
}

#[derive(Debug, Clone)]
pub struct Line {
    pub id: usize,
    pub beat: String,
    pub clip_id: usize,
    pub start: f64,
    pub end: f64,
    pub text: String,
    pub keep: bool,
    pub cut_reason: String,
    pub take_group: i64,
    pub take_index: i64,
    pub take_count: i64,
    pub energy_db: f64,
    pub wpm: f64,
    pub delivery: String,
    pub camera_clip_id: usize,
    pub broll_beat_id: i64,
    pub words: Vec<Word>,
}

#[derive(Debug, Clone)]
pub struct TimelineEntry {
    pub id: usize,
    pub line_id: usize,
    pub line_ids: Vec<usize>,
    pub source_clip_id: usize,
    pub audio_clip_id: usize,
    pub source_start: f64,
    pub source_end: f64,
    pub video_clip_id: usize,
    pub video_start: f64,
    pub video_end: f64,
    pub kind: String,
    pub join_kind: String, // "start" | "pause" | "word" | "retake"
    pub air_before: f64,
    pub lcut: f64,
    pub zoom: f64,
    pub eye_x: f64,
    pub eye_y: f64,
    pub timeline_start: f64,
    pub timeline_end: f64,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct DirectorNote {
    pub id: usize,
    pub kind: String,
    pub line_id: i64,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct Project {
    pub cut_id: usize,
    pub saved_cuts: Vec<JsonValue>,
    pub story: crate::story::Story,
    pub version: i64,
    pub title: String,
    pub prompt: String,
    pub dials: Dials,
    pub stt_backend: String,
    pub music_path: String,
    pub preview_audio: String,
    pub sync_warning: String,
    pub director_cache_hash: String,
    pub source_duration: f64,
    pub cut_count: usize,
    pub silences: Vec<(f64, f64)>,
    pub gpu: GpuInfo,
    pub clips: Vec<Clip>,
    pub broll_beats: Vec<BrollBeat>,
    pub lines: Vec<Line>,
    pub timeline: Vec<TimelineEntry>,
    pub notes: Vec<DirectorNote>,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            cut_id: 1,
            saved_cuts: vec![],
            story: Default::default(),
            version: 2,
            title: "Untitled Cut".to_string(),
            prompt: String::new(),
            dials: Dials::default(),
            stt_backend: "auto".to_string(),
            music_path: String::new(),
            preview_audio: String::new(),
            sync_warning: String::new(),
            director_cache_hash: String::new(),
            source_duration: 0.0,
            cut_count: 0,
            silences: Vec::new(),
            gpu: GpuInfo::default(),
            clips: Vec::new(),
            broll_beats: Vec::new(),
            lines: Vec::new(),
            timeline: Vec::new(),
            notes: Vec::new(),
        }
    }
}

fn round3(v: f64) -> f64 {
    if !v.is_finite() {
        0.0
    } else {
        (v * 1000.0).round() / 1000.0
    }
}

impl Project {
    // Only inactive versions are stored alongside the working edit. Detach the
    // list before taking a snapshot so repeated switches never nest history.
    // Strip heavy immutable per-source caches (silences, changes, activity,
    // clip waveforms) from archived snapshots and rehydrate them on switch.
    pub fn change_cut(&mut self, target: Option<usize>) -> Result<(), String> {
        let mut saved = std::mem::take(&mut self.saved_cuts);
        let active_sources = self.story.sources.clone();
        let active_silences = self.silences.clone();
        let active_story_silences = self.story.silences.clone();
        let active_changes = self.story.changes.clone();
        let active_activity = self.story.activity.clone();
        let active_waveforms: std::collections::BTreeMap<usize, Vec<f64>> = self
            .clips
            .iter()
            .filter(|c| !c.waveform.is_empty())
            .map(|c| (c.id, c.waveform.clone()))
            .collect();

        let mut compact = self.clone();
        compact.silences.clear();
        compact.story.silences.clear();
        for c in &mut compact.clips {
            c.waveform.clear();
        }
        // Keep at most one archived copy of changes/activity per source fingerprint
        // (for sibling reuse on pre-analysis branches) and strip older duplicates.
        for prev in &mut saved {
            if let JsonValue::Object(ref mut fields) = prev {
                if let Some((_, JsonValue::Object(ref mut story_fields))) =
                    fields.iter_mut().find(|(k, _)| k == "story")
                {
                    let same_sources = story_fields
                        .iter()
                        .find(|(k, _)| k == "sources")
                        .and_then(|(_, v)| match v {
                            JsonValue::Object(m) => Some(m),
                            _ => None,
                        })
                        .is_some_and(|m| {
                            active_sources.iter().all(|(id, fp)| {
                                m.iter().any(|(k, v)| {
                                    k == &id.to_string() && v.as_str() == Some(fp.as_str())
                                })
                            })
                        });
                    if same_sources {
                        for (k, v) in story_fields.iter_mut() {
                            if k == "changes" || k == "activity" {
                                *v = JsonValue::Object(vec![]);
                            }
                        }
                    }
                }
            }
        }
        let snapshot = compact.to_json();

        if let Some(id) = target {
            let pos = saved
                .iter()
                .position(|cut| cut.get_usize("cut_id") == Some(id))
                .ok_or("Unknown cut")?;
            let mut next = Self::from_json(&saved.swap_remove(pos))?;
            next.title = self.title.clone();
            // Rehydrate immutable per-source caches for matching source fingerprints.
            if next.silences.is_empty() && !active_silences.is_empty() {
                if next.story.sources.get(&0) == active_sources.get(&0) {
                    next.silences = active_silences;
                }
            }
            for (&cid, fp) in &next.story.sources {
                if active_sources.get(&cid) == Some(fp) {
                    if !next.story.silences.contains_key(&cid) {
                        if let Some(v) = active_story_silences.get(&cid) {
                            next.story.silences.insert(cid, v.clone());
                        }
                    }
                    if !next.story.changes.contains_key(&cid) {
                        if let Some(v) = active_changes.get(&cid) {
                            next.story.changes.insert(cid, v.clone());
                        }
                    }
                    if !next.story.activity.contains_key(&cid) {
                        if let Some(v) = active_activity.get(&cid) {
                            next.story.activity.insert(cid, v.clone());
                        }
                    }
                }
            }
            for c in &mut next.clips {
                if c.waveform.is_empty() && next.story.sources.get(&c.id) == active_sources.get(&c.id)
                {
                    if let Some(w) = active_waveforms.get(&c.id) {
                        c.waveform = w.clone();
                    }
                }
            }
            *self = next;
        } else {
            self.cut_id = saved
                .iter()
                .filter_map(|cut| cut.get_usize("cut_id"))
                .fold(self.cut_id, usize::max)
                .checked_add(1)
                .ok_or("Too many cuts")?;
        }
        saved.push(snapshot);
        self.saved_cuts = saved;
        Ok(())
    }
    pub fn load(path: &Path) -> Result<Self, String> {
        let data = fs::read_to_string(path)
            .map_err(|e| format!("Failed to read {}: {}", path.display(), e))?;
        let val =
            json::parse(&data).map_err(|e| format!("Failed to parse {}: {}", path.display(), e))?;
        Self::from_json(&val)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create dir {}: {}", parent.display(), e))?;
            }
        }
        let content = self.to_json().to_pretty_string();
        crate::storage::publish(path, content.as_bytes(), true)
    }

    pub fn silences_for(&self, id: usize) -> &[(f64, f64)] {
        self.story
            .silences
            .get(&id)
            .map(Vec::as_slice)
            .unwrap_or(if id == 0 { &self.silences } else { &[] })
    }

    pub fn clip_by_id(&self, id: usize) -> Option<&Clip> {
        self.clips.iter().find(|c| c.id == id)
    }

    pub fn to_json(&self) -> JsonValue {
        let dials = JsonValue::Object(vec![
            (
                "edit_mode".into(),
                JsonValue::String(self.dials.edit_mode.clone()),
            ),
            (
                "motion".into(),
                JsonValue::String(self.dials.motion.clone()),
            ),
            (
                "pacing".into(),
                JsonValue::Number(round3(self.dials.pacing)),
            ),
            (
                "visual_energy".into(),
                JsonValue::Number(round3(self.dials.visual_energy)),
            ),
            (
                "audio_polish".into(),
                JsonValue::Number(round3(self.dials.audio_polish)),
            ),
            ("look".into(), JsonValue::String(self.dials.look.clone())),
        ]);

        let gpu = JsonValue::Object(vec![
            (
                "vaapi_device".into(),
                JsonValue::String(self.gpu.vaapi_device.clone()),
            ),
            (
                "encoder".into(),
                JsonValue::String(self.gpu.encoder.clone()),
            ),
        ]);

        let clips = JsonValue::Array(
            self.clips
                .iter()
                .map(|c| {
                    JsonValue::Object(vec![
                        ("id".into(), JsonValue::Number(c.id as f64)),
                        ("path".into(), JsonValue::String(c.path.clone())),
                        ("name".into(), JsonValue::String(c.name.clone())),
                        ("role".into(), JsonValue::String(c.role.clone())),
                        ("duration".into(), JsonValue::Number(round3(c.duration))),
                        ("width".into(), JsonValue::Number(c.width as f64)),
                        ("height".into(), JsonValue::Number(c.height as f64)),
                        ("fps".into(), JsonValue::Number(round3(c.fps))),
                        ("sync_of".into(), JsonValue::Number(c.sync_of as f64)),
                        (
                            "sync_offset".into(),
                            JsonValue::Number(round3(c.sync_offset)),
                        ),
                        (
                            "sync_confidence".into(),
                            JsonValue::Number(round3(c.sync_confidence)),
                        ),
                        ("eye_x".into(), JsonValue::Number(round3(c.eye_x))),
                        ("eye_y".into(), JsonValue::Number(round3(c.eye_y))),
                        ("rms_db".into(), JsonValue::Number(round3(c.rms_db))),
                        (
                            "waveform".into(),
                            JsonValue::Array(
                                c.waveform
                                    .iter()
                                    .map(|&v| JsonValue::Number(round3(v)))
                                    .collect(),
                            ),
                        ),
                    ])
                })
                .collect(),
        );

        let broll_beats = JsonValue::Array(
            self.broll_beats
                .iter()
                .map(|b| {
                    JsonValue::Object(vec![
                        ("id".into(), JsonValue::Number(b.id as f64)),
                        ("clip_id".into(), JsonValue::Number(b.clip_id as f64)),
                        ("start".into(), JsonValue::Number(round3(b.start))),
                        ("end".into(), JsonValue::Number(round3(b.end))),
                        ("sharpness".into(), JsonValue::Number(round3(b.sharpness))),
                        ("thumb".into(), JsonValue::String(b.thumb.clone())),
                    ])
                })
                .collect(),
        );

        let lines = JsonValue::Array(
            self.lines
                .iter()
                .map(|l| {
                    let words = JsonValue::Array(
                        l.words
                            .iter()
                            .map(|w| {
                                JsonValue::Object(vec![
                                    ("text".into(), JsonValue::String(w.text.clone())),
                                    ("start".into(), JsonValue::Number(round3(w.start))),
                                    ("end".into(), JsonValue::Number(round3(w.end))),
                                    ("cut".into(), JsonValue::Bool(w.cut)),
                                    ("cut_reason".into(), JsonValue::String(w.cut_reason.clone())),
                                ])
                            })
                            .collect(),
                    );
                    JsonValue::Object(vec![
                        ("id".into(), JsonValue::Number(l.id as f64)),
                        ("beat".into(), JsonValue::String(l.beat.clone())),
                        ("clip_id".into(), JsonValue::Number(l.clip_id as f64)),
                        ("start".into(), JsonValue::Number(round3(l.start))),
                        ("end".into(), JsonValue::Number(round3(l.end))),
                        ("text".into(), JsonValue::String(l.text.clone())),
                        ("keep".into(), JsonValue::Bool(l.keep)),
                        ("cut_reason".into(), JsonValue::String(l.cut_reason.clone())),
                        ("take_group".into(), JsonValue::Number(l.take_group as f64)),
                        ("take_index".into(), JsonValue::Number(l.take_index as f64)),
                        ("take_count".into(), JsonValue::Number(l.take_count as f64)),
                        ("energy_db".into(), JsonValue::Number(round3(l.energy_db))),
                        ("wpm".into(), JsonValue::Number(round3(l.wpm))),
                        ("delivery".into(), JsonValue::String(l.delivery.clone())),
                        (
                            "camera_clip_id".into(),
                            JsonValue::Number(l.camera_clip_id as f64),
                        ),
                        (
                            "broll_beat_id".into(),
                            JsonValue::Number(l.broll_beat_id as f64),
                        ),
                        ("words".into(), words),
                    ])
                })
                .collect(),
        );

        let timeline = JsonValue::Array(
            self.timeline
                .iter()
                .map(|t| {
                    JsonValue::Object(vec![
                        ("id".into(), JsonValue::Number(t.id as f64)),
                        ("line_id".into(), JsonValue::Number(t.line_id as f64)),
                        (
                            "line_ids".into(),
                            JsonValue::Array(
                                t.line_ids
                                    .iter()
                                    .map(|&id| JsonValue::Number(id as f64))
                                    .collect(),
                            ),
                        ),
                        (
                            "source_clip_id".into(),
                            JsonValue::Number(t.source_clip_id as f64),
                        ),
                        (
                            "audio_clip_id".into(),
                            JsonValue::Number(t.audio_clip_id as f64),
                        ),
                        (
                            "source_start".into(),
                            JsonValue::Number(round3(t.source_start)),
                        ),
                        ("source_end".into(), JsonValue::Number(round3(t.source_end))),
                        (
                            "video_clip_id".into(),
                            JsonValue::Number(t.video_clip_id as f64),
                        ),
                        (
                            "video_start".into(),
                            JsonValue::Number(round3(t.video_start)),
                        ),
                        ("video_end".into(), JsonValue::Number(round3(t.video_end))),
                        ("kind".into(), JsonValue::String(t.kind.clone())),
                        ("join_kind".into(), JsonValue::String(t.join_kind.clone())),
                        ("air_before".into(), JsonValue::Number(round3(t.air_before))),
                        ("lcut".into(), JsonValue::Number(round3(t.lcut))),
                        ("zoom".into(), JsonValue::Number(round3(t.zoom))),
                        ("eye_x".into(), JsonValue::Number(round3(t.eye_x))),
                        ("eye_y".into(), JsonValue::Number(round3(t.eye_y))),
                        (
                            "timeline_start".into(),
                            JsonValue::Number(round3(t.timeline_start)),
                        ),
                        (
                            "timeline_end".into(),
                            JsonValue::Number(round3(t.timeline_end)),
                        ),
                        ("label".into(), JsonValue::String(t.label.clone())),
                    ])
                })
                .collect(),
        );

        let notes = JsonValue::Array(
            self.notes
                .iter()
                .map(|n| {
                    JsonValue::Object(vec![
                        ("id".into(), JsonValue::Number(n.id as f64)),
                        ("kind".into(), JsonValue::String(n.kind.clone())),
                        ("line_id".into(), JsonValue::Number(n.line_id as f64)),
                        ("text".into(), JsonValue::String(n.text.clone())),
                    ])
                })
                .collect(),
        );

        let silences = JsonValue::Array(
            self.silences
                .iter()
                .map(|&(s, e)| {
                    JsonValue::Array(vec![
                        JsonValue::Number(round3(s)),
                        JsonValue::Number(round3(e)),
                    ])
                })
                .collect(),
        );

        JsonValue::Object(vec![
            ("cut_id".into(), JsonValue::Number(self.cut_id as f64)),
            (
                "saved_cuts".into(),
                JsonValue::Array(self.saved_cuts.clone()),
            ),
            (
                "story".into(),
                json::parse(&serde_json::to_string(&self.story).expect("serialize story"))
                    .expect("story JSON"),
            ),
            ("version".into(), JsonValue::Number(self.version as f64)),
            ("title".into(), JsonValue::String(self.title.clone())),
            ("prompt".into(), JsonValue::String(self.prompt.clone())),
            ("dials".into(), dials),
            (
                "stt_backend".into(),
                JsonValue::String(self.stt_backend.clone()),
            ),
            (
                "music_path".into(),
                JsonValue::String(self.music_path.clone()),
            ),
            (
                "preview_audio".into(),
                JsonValue::String(self.preview_audio.clone()),
            ),
            (
                "sync_warning".into(),
                JsonValue::String(self.sync_warning.clone()),
            ),
            (
                "director_cache_hash".into(),
                JsonValue::String(self.director_cache_hash.clone()),
            ),
            (
                "source_duration".into(),
                JsonValue::Number(round3(self.source_duration)),
            ),
            ("cut_count".into(), JsonValue::Number(self.cut_count as f64)),
            ("silences".into(), silences),
            ("gpu".into(), gpu),
            ("clips".into(), clips),
            ("broll_beats".into(), broll_beats),
            ("lines".into(), lines),
            ("timeline".into(), timeline),
            ("notes".into(), notes),
        ])
    }

    pub fn from_json(val: &JsonValue) -> Result<Self, String> {
        let mut p = Project::default();
        p.cut_id = val.get_usize("cut_id").unwrap_or(1);
        p.saved_cuts = val.get_array("saved_cuts").unwrap_or_default().to_vec();
        if let Some(story) = val.get("story") {
            p.story = serde_json::from_str(&story.to_compact_string())
                .map_err(|e| format!("Invalid story: {e}"))?;
        }
        p.version = val.get_i64("version").unwrap_or(2);
        p.title = val.get_str("title").unwrap_or("Untitled Cut").to_string();
        p.prompt = val.get_str("prompt").unwrap_or("").to_string();
        p.stt_backend = val.get_str("stt_backend").unwrap_or("auto").to_string();
        p.music_path = val.get_str("music_path").unwrap_or("").to_string();
        p.preview_audio = val.get_str("preview_audio").unwrap_or("").to_string();
        p.sync_warning = val.get_str("sync_warning").unwrap_or("").to_string();
        p.director_cache_hash = val.get_str("director_cache_hash").unwrap_or("").to_string();
        p.source_duration = val.get_f64("source_duration").unwrap_or(0.0);
        p.cut_count = val.get_usize("cut_count").unwrap_or(0);

        if let Some(arr) = val.get_array("silences") {
            for item in arr {
                if let Some(pair) = item.as_array() {
                    if pair.len() >= 2 {
                        if let (Some(s), Some(e)) = (pair[0].as_f64(), pair[1].as_f64()) {
                            p.silences.push((s, e));
                        }
                    }
                }
            }
        }

        if let Some(d) = val.get("dials") {
            let pacing = d.get_f64("pacing").unwrap_or(0.45).clamp(0.0, 1.0);
            let visual_energy = d.get_f64("visual_energy").unwrap_or(0.45).clamp(0.0, 1.0);
            let edit_mode = d
                .get_str("edit_mode")
                .map(|s| s.to_string())
                .unwrap_or_else(|| if pacing >= 0.7 { "tight" } else { "light" }.to_string());
            let motion = d
                .get_str("motion")
                .map(|s| s.to_string())
                .unwrap_or_else(|| {
                    if visual_energy <= 0.05 {
                        "off"
                    } else {
                        "subtle"
                    }
                    .to_string()
                });
            p.dials = Dials {
                edit_mode,
                motion,
                pacing,
                visual_energy,
                audio_polish: d.get_f64("audio_polish").unwrap_or(0.85).clamp(0.0, 1.0),
                look: d.get_str("look").unwrap_or("clean").to_string(),
            };
        }

        if let Some(g) = val.get("gpu") {
            p.gpu = GpuInfo {
                vaapi_device: g.get_str("vaapi_device").unwrap_or("").to_string(),
                encoder: g.get_str("encoder").unwrap_or("libx264").to_string(),
            };
        }

        if let Some(arr) = val.get_array("clips") {
            for (idx, item) in arr.iter().enumerate() {
                let waveform = item
                    .get_array("waveform")
                    .map(|w| w.iter().filter_map(|v| v.as_f64()).collect())
                    .unwrap_or_default();
                p.clips.push(Clip {
                    id: item.get_usize("id").unwrap_or(idx),
                    path: item.get_str("path").unwrap_or("").to_string(),
                    name: item.get_str("name").unwrap_or("").to_string(),
                    role: item.get_str("role").unwrap_or("main").to_string(),
                    duration: item.get_f64("duration").unwrap_or(0.0),
                    width: item.get_usize("width").unwrap_or(1920) as u32,
                    height: item.get_usize("height").unwrap_or(1080) as u32,
                    fps: item.get_f64("fps").unwrap_or(30.0),
                    sync_of: item.get_i64("sync_of").unwrap_or(-1),
                    sync_offset: item.get_f64("sync_offset").unwrap_or(0.0),
                    sync_confidence: item.get_f64("sync_confidence").unwrap_or(0.0),
                    eye_x: item.get_f64("eye_x").unwrap_or(0.5),
                    eye_y: item.get_f64("eye_y").unwrap_or(0.34),
                    rms_db: item.get_f64("rms_db").unwrap_or(-20.0),
                    waveform,
                });
            }
        }

        if let Some(arr) = val.get_array("broll_beats") {
            for (idx, item) in arr.iter().enumerate() {
                p.broll_beats.push(BrollBeat {
                    id: item.get_usize("id").unwrap_or(idx),
                    clip_id: item.get_usize("clip_id").unwrap_or(0),
                    start: item.get_f64("start").unwrap_or(0.0),
                    end: item.get_f64("end").unwrap_or(0.0),
                    sharpness: item.get_f64("sharpness").unwrap_or(0.0),
                    thumb: item.get_str("thumb").unwrap_or("").to_string(),
                });
            }
        }

        if let Some(arr) = val.get_array("lines") {
            for (idx, item) in arr.iter().enumerate() {
                let words = item
                    .get_array("words")
                    .map(|wa| {
                        wa.iter()
                            .map(|w| Word {
                                text: w.get_str("text").unwrap_or("").to_string(),
                                start: w.get_f64("start").unwrap_or(0.0),
                                end: w.get_f64("end").unwrap_or(0.0),
                                cut: w.get_bool("cut").unwrap_or(false),
                                cut_reason: w.get_str("cut_reason").unwrap_or("").to_string(),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let clip_id = item.get_usize("clip_id").unwrap_or(0);
                p.lines.push(Line {
                    id: item.get_usize("id").unwrap_or(idx),
                    beat: item.get_str("beat").unwrap_or("").to_string(),
                    clip_id,
                    start: item.get_f64("start").unwrap_or(0.0),
                    end: item.get_f64("end").unwrap_or(0.0),
                    text: item.get_str("text").unwrap_or("").to_string(),
                    keep: item.get_bool("keep").unwrap_or(true),
                    cut_reason: item.get_str("cut_reason").unwrap_or("").to_string(),
                    take_group: item.get_i64("take_group").unwrap_or(0),
                    take_index: item.get_i64("take_index").unwrap_or(1),
                    take_count: item.get_i64("take_count").unwrap_or(1),
                    energy_db: item.get_f64("energy_db").unwrap_or(-20.0),
                    wpm: item.get_f64("wpm").unwrap_or(140.0),
                    delivery: item.get_str("delivery").unwrap_or("").to_string(),
                    camera_clip_id: item.get_usize("camera_clip_id").unwrap_or(clip_id),
                    broll_beat_id: item.get_i64("broll_beat_id").unwrap_or(-1),
                    words,
                });
            }
        }

        if let Some(arr) = val.get_array("timeline") {
            for (idx, item) in arr.iter().enumerate() {
                let source_clip_id = item.get_usize("source_clip_id").unwrap_or(0);
                let source_start = item.get_f64("source_start").unwrap_or(0.0);
                let source_end = item.get_f64("source_end").unwrap_or(0.0);
                let line_id = item.get_usize("line_id").unwrap_or(0);
                let line_ids = item
                    .get_array("line_ids")
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_f64().map(|n| n as usize))
                            .collect::<Vec<_>>()
                    })
                    .filter(|v: &Vec<usize>| !v.is_empty())
                    .unwrap_or_else(|| vec![line_id]);
                p.timeline.push(TimelineEntry {
                    id: item.get_usize("id").unwrap_or(idx),
                    line_id,
                    line_ids,
                    source_clip_id,
                    audio_clip_id: item.get_usize("audio_clip_id").unwrap_or(source_clip_id),
                    source_start,
                    source_end,
                    video_clip_id: item.get_usize("video_clip_id").unwrap_or(source_clip_id),
                    video_start: item.get_f64("video_start").unwrap_or(source_start),
                    video_end: item.get_f64("video_end").unwrap_or(source_end),
                    kind: item.get_str("kind").unwrap_or("main").to_string(),
                    join_kind: item.get_str("join_kind").unwrap_or("pause").to_string(),
                    air_before: item.get_f64("air_before").unwrap_or(0.0),
                    lcut: item.get_f64("lcut").unwrap_or(0.0),
                    zoom: item.get_f64("zoom").unwrap_or(1.0),
                    eye_x: item.get_f64("eye_x").unwrap_or(0.5),
                    eye_y: item.get_f64("eye_y").unwrap_or(0.34),
                    timeline_start: item.get_f64("timeline_start").unwrap_or(0.0),
                    timeline_end: item.get_f64("timeline_end").unwrap_or(0.0),
                    label: item.get_str("label").unwrap_or("").to_string(),
                });
            }
        }

        if let Some(arr) = val.get_array("notes") {
            for (idx, item) in arr.iter().enumerate() {
                p.notes.push(DirectorNote {
                    id: item.get_usize("id").unwrap_or(idx),
                    kind: item.get_str("kind").unwrap_or("note").to_string(),
                    line_id: item.get_i64("line_id").unwrap_or(-1),
                    text: item.get_str("text").unwrap_or("").to_string(),
                });
            }
        }

        Ok(p)
    }
}

/// Build an mpv `edl://` URI for zero-render hardware-accelerated playback.
/// Uses length-prefixed `%len%path` syntax so commas, spaces, and semicolons in paths are safe.
/// Returns `(edl_uri, has_separate_audio_stream)`.
pub fn build_mpv_edl(project: &Project) -> (String, bool) {
    if project.timeline.is_empty() {
        return ("edl://".to_string(), false);
    }

    let split_streams = project.timeline.iter().any(|t| {
        t.video_clip_id != t.audio_clip_id || (t.video_start - t.source_start).abs() > 0.02
    });

    let mut video_parts = Vec::with_capacity(project.timeline.len());
    let mut audio_parts = Vec::with_capacity(project.timeline.len());

    for seg in &project.timeline {
        let dur = (seg.source_end - seg.source_start).max(0.05);
        if let Some(vclip) = project.clip_by_id(seg.video_clip_id) {
            let vdur = (seg.video_end - seg.video_start).max(0.05).min(dur);
            video_parts.push(format!(
                "%{}%{},{:.3},{:.3}",
                vclip.path.len(),
                vclip.path,
                seg.video_start.max(0.0),
                vdur
            ));
        }
        if split_streams {
            if let Some(aclip) = project.clip_by_id(seg.audio_clip_id) {
                audio_parts.push(format!(
                    "%{}%{},{:.3},{:.3}",
                    aclip.path.len(),
                    aclip.path,
                    seg.source_start.max(0.0),
                    dur
                ));
            }
        }
    }

    if split_streams && !audio_parts.is_empty() {
        let uri = format!(
            "edl://{};!new_stream;{}",
            video_parts.join(";"),
            audio_parts.join(";")
        );
        (uri, true)
    } else {
        (format!("edl://{}", video_parts.join(";")), false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mpv_edl_single_and_split_streams() {
        let mut p = Project::default();
        p.clips.push(Clip {
            id: 0,
            path: "/tmp/cam a.mp4".into(),
            name: "cam a.mp4".into(),
            role: "main".into(),
            duration: 20.0,
            width: 1920,
            height: 1080,
            fps: 30.0,
            sync_of: -1,
            sync_offset: 0.0,
            sync_confidence: 1.0,
            eye_x: 0.5,
            eye_y: 0.34,
            rms_db: -18.0,
            waveform: vec![0.1, 0.5],
        });
        p.clips.push(Clip {
            id: 1,
            path: "/tmp/cam_b.mp4".into(),
            name: "cam_b.mp4".into(),
            role: "angle".into(),
            duration: 20.0,
            width: 1920,
            height: 1080,
            fps: 30.0,
            sync_of: 0,
            sync_offset: 1.5,
            sync_confidence: 0.9,
            eye_x: 0.5,
            eye_y: 0.34,
            rms_db: -19.0,
            waveform: vec![0.2, 0.6],
        });
        p.timeline.push(TimelineEntry {
            id: 0,
            line_id: 0,
            line_ids: vec![0],
            source_clip_id: 0,
            audio_clip_id: 0,
            source_start: 1.0,
            source_end: 4.0,
            video_clip_id: 0,
            video_start: 1.0,
            video_end: 4.0,
            kind: "main".into(),
            join_kind: "start".into(),
            air_before: 0.0,
            lcut: 0.0,
            zoom: 1.0,
            eye_x: 0.5,
            eye_y: 0.34,
            timeline_start: 0.0,
            timeline_end: 3.0,
            label: "Line 1".into(),
        });

        let (uri1, split1) = build_mpv_edl(&p);
        assert!(!split1);
        assert_eq!(uri1, "edl://%14%/tmp/cam a.mp4,1.000,3.000");

        // Add an angle cut using Cam B video with Cam A audio
        p.timeline.push(TimelineEntry {
            id: 1,
            line_id: 1,
            line_ids: vec![1],
            source_clip_id: 0,
            audio_clip_id: 0,
            source_start: 5.0,
            source_end: 9.0,
            video_clip_id: 1,
            video_start: 6.5,
            video_end: 10.5,
            kind: "angle".into(),
            join_kind: "pause".into(),
            air_before: 0.35,
            lcut: 0.22,
            zoom: 1.0,
            eye_x: 0.5,
            eye_y: 0.34,
            timeline_start: 3.0,
            timeline_end: 7.0,
            label: "Line 2".into(),
        });

        let (uri2, split2) = build_mpv_edl(&p);
        assert!(split2);
        assert!(uri2.contains(";!new_stream;"));
        assert!(uri2.contains("%14%/tmp/cam_b.mp4,6.500,4.000"));
        assert!(uri2.contains("%14%/tmp/cam a.mp4,5.000,4.000"));
    }

    #[test]
    fn project_json_round_trip() {
        let mut p = Project::default();
        p.title = "Demo Cut".into();
        p.prompt = "Crisp update".into();
        p.gpu = GpuInfo {
            vaapi_device: "/dev/dri/renderD128".into(),
            encoder: "h264_vaapi".into(),
        };
        let encoded = p.to_json().to_pretty_string();
        let parsed = json::parse(&encoded).unwrap();
        let p2 = Project::from_json(&parsed).unwrap();
        assert_eq!(p2.version, 2);
        assert_eq!(p2.title, "Demo Cut");
        assert_eq!(p2.gpu.encoder, "h264_vaapi");
    }
}
