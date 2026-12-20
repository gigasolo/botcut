// Explicit feedback only. No filenames, instructions, worker routes or
// transcript text in the learning data.
use super::{Panel, PathBuf, Studio, Value, jobs, json, list, version};
use crate::workflow::brief;
use anyhow::{Context, Result, ensure};
use std::{fs, io::Write};

const KEYS: &[&str] = &[
    "mode",
    "limit",
    "strategy",
    "frame",
    "waits",
    "black",
    "dissolve",
    "voice",
    "caption-style",
    "accent",
    "burn",
];
#[cfg(test)]
thread_local! {static TEST_DIR:tempfile::TempDir=tempfile::tempdir().unwrap();}
#[cfg(test)]
fn path() -> PathBuf {
    TEST_DIR.with(|d| d.path().join("preferences.json"))
}
#[cfg(not(test))]
fn path() -> PathBuf {
    let root = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")
        });
    root.join("botcut/preferences.json")
}
#[derive(Clone, Debug)]
pub struct DraftEntry {
    pub name: String,
    pub status: String,
    pub path: Option<PathBuf>,
    pub detail: String,
}

pub fn scan_drafts() -> Vec<DraftEntry> {
    let dir = PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
        .join("Videos/BotCut/Drafts");
    let Ok(entries) = fs::read_dir(&dir) else {
        return vec![];
    };
    let mut out = Vec::new();
    let mut seen_edls = std::collections::HashSet::new();
    for entry in entries.flatten() {
        let p = entry.path();
        let fname = entry.file_name().to_string_lossy().to_string();
        if fname.ends_with(".edl.json") {
            let label = fname.strip_suffix(".edl.json").unwrap_or(&fname).to_string();
            seen_edls.insert(label.clone());
            out.push(DraftEntry {
                name: label,
                status: "Ready".into(),
                path: Some(p),
                detail: "Click to review and export".into(),
            });
        } else if fname.ends_with(".error.log") {
            let detail = fs::read_to_string(&p)
                .unwrap_or_default()
                .lines()
                .next()
                .unwrap_or("Draft failed")
                .chars()
                .take(80)
                .collect();
            let stem = fname.strip_suffix(".error.log").unwrap_or(&fname).to_string();
            out.push(DraftEntry {
                name: stem.chars().take(12).collect(),
                status: "Failed".into(),
                path: None,
                detail,
            });
        }
    }
    out.sort_by(|a, b| a.status.cmp(&b.status).then_with(|| a.name.cmp(&b.name)));
    out.truncate(8);
    out
}

pub fn read() -> Value {
    fs::read(path())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({"votes":{},"templates":[]}))
}
fn save(data: &Value) -> Result<()> {
    let file = path();
    let parent = file.parent().unwrap();
    fs::create_dir_all(parent)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(&serde_json::to_vec(data)?)?;
    tmp.as_file().sync_all()?;
    tmp.persist(file)?;
    Ok(())
}
fn setup(p: &Value, burn: bool) -> Value {
    let b = brief(p);
    let mut out = json!({});
    for &k in KEYS {
        let allowed = match k {
            "mode" => matches!(b[k].as_str(), Some("demo" | "update" | "cleanup")),
            "limit" => b[k].as_u64().is_some_and(|v| (3..=300).contains(&v)),
            "strategy" => matches!(b[k].as_str(), Some("action" | "benefit" | "balanced")),
            "accent" => matches!(b[k].as_str(), Some("mint" | "gold" | "sky" | "default")),
            "caption-style" => matches!(b[k].as_str(), Some("classic" | "bold" | "words")),
            "voice" => matches!(b[k].as_str(), Some("original" | "speech")),
            _ => matches!(b[k].as_str(), Some("on" | "off")),
        };
        if allowed {
            out[k] = b[k].clone()
        }
    }
    out["burn"] = json!(burn);
    out
}
fn suggestion(data: &Value) -> Option<Value> {
    // Vote on coherent combinations, so incompatible choices cannot be mixed.
    let mut counts = std::collections::BTreeMap::new();
    for vote in data["votes"].as_object()?.values() {
        *counts.entry(vote["style"].to_string()).or_insert(0i32) +=
            if vote["accepted"] == true { 1 } else { -1 };
    }
    let (key, _) = counts
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .max_by_key(|(_, n)| *n)?;
    serde_json::from_str(&key).ok()
}
impl Studio {
    fn vote_key(&self) -> String {
        jobs::digest(format!("{}:{}", self.p["story"]["sources"], version(&self.p)).as_bytes())
    }
    pub fn current_vote(&self) -> Option<bool> {
        self.preferences["votes"][self.vote_key()]["accepted"].as_bool()
    }
    pub fn default_ranker(&self) -> &str {
        self.preferences["default_ranker"]
            .as_str()
            .filter(|s| matches!(*s, "local" | "auto" | "huey" | "duey" | "vision"))
            .unwrap_or("local")
    }
    pub fn set_default_ranker(&mut self, ranker: &str) -> Result<()> {
        let mut data = read();
        data["default_ranker"] = json!(ranker);
        save(&data)?;
        self.preferences = data;
        if !self.p.is_null() {
            self.draft["ranker"] = json!(ranker);
        }
        self.message = format!("Default AI director set to {ranker}");
        Ok(())
    }
    pub fn record_recent(&mut self, project: &std::path::Path) {
        let s = project.display().to_string();
        if s.is_empty() || s.starts_with("/tmp/") {
            return;
        }
        let mut recents: Vec<String> = list(&self.preferences["recents"])
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .filter(|p| p != &s && std::path::Path::new(p).is_file())
            .collect();
        recents.insert(0, s);
        recents.truncate(8);
        self.preferences["recents"] = json!(recents);
        let data = self.preferences.clone();
        std::thread::spawn(move || {
            let _ = save(&data);
        });
    }
    pub fn can_suggest(&self) -> bool {
        suggestion(&self.preferences).is_some()
    }
    pub fn feedback(&mut self, accept: bool) -> Result<()> {
        let mut data = read();
        let key = self.vote_key();
        data["votes"][key] = json!({"accepted":accept,"style":setup(&self.p,self.burn)});
        save(&data)?;
        self.preferences = data;
        self.message = format!(
            "V{} style {} · Stored locally",
            version(&self.p),
            if accept { "accepted" } else { "rejected" }
        );
        Ok(())
    }
    pub fn save_template(&mut self, name: &str) -> Result<()> {
        let name = name.trim();
        ensure!(
            !name.is_empty() && name.chars().count() <= 32,
            "Choose a name up to 32 characters"
        );
        let mut data = read();
        let mut templates = list(&data["templates"]).to_vec();
        ensure!(templates.len() < 30, "Remove a preset first");
        ensure!(
            !templates.iter().any(|v| v["name"] == name),
            "Choose a unique preset name"
        );
        let mut style = setup(&self.p, self.burn);
        style["terms"] = brief(&self.p)["terms"].clone();
        templates.push(json!({"name":name,"style":style}));
        data["templates"] = json!(templates);
        save(&data)?;
        self.preferences = data;
        self.message = "Preset saved on this device".into();
        Ok(())
    }
    pub fn forget(&mut self, index: Option<usize>) -> Result<()> {
        let mut data = read();
        if let Some(i) = index {
            let rows = data["templates"]
                .as_array_mut()
                .context("Missing presets")?;
            ensure!(
                rows.get(i) == Some(&self.preferences["templates"][i]),
                "Reopen updated presets"
            );
            rows.remove(i);
        } else {
            data["votes"] = json!({});
        }
        save(&data)?;
        self.preferences = data;
        self.message = "Preferences updated".into();
        Ok(())
    }
    pub fn apply_style(&mut self, index: Option<usize>) -> Result<()> {
        let style = if let Some(i) = index {
            self.preferences["templates"][i]["style"].clone()
        } else {
            suggestion(&self.preferences)
                .context("Accept a style first or choose another preset.")?
        };
        for &k in KEYS {
            if k != "burn" && !style[k].is_null() {
                self.draft[k] = style[k].clone()
            }
        }
        if let Some(terms) = style["terms"].as_str() {
            self.draft["terms"] = json!(terms)
        }
        if self.draft["redact"] == "on" {
            self.draft["frame"] = json!("off")
        }
        self.draft["fade"] = json!("off");
        self.draft["review"] = json!("off");
        self.draft["ranker"] = json!("local");
        self.burn = style["burn"] == true;
        self.custom = !matches!(self.draft["limit"].as_u64(), Some(15 | 30 | 60 | 90));
        self.reset_fields();
        self.asking = false;
        self.advanced = false;
        self.finishing = false;
        self.panel = Panel::Brief;
        self.message = "Preset applied to draft · Check the brief".into();
        Ok(())
    }
}
#[test]
fn votes_are_replaceable_and_do_not_store_text() {
    let p = json!({"story":{"brief":"PRIVATE","terms":"PRIVATE","ranker":"huey","instruction":"PRIVATE","mode":"demo","limit":30}});
    let s = setup(&p, true);
    assert!(!s.to_string().contains("PRIVATE") && !s.to_string().contains("huey"));
    let mut data = json!({"votes":{"1":{"accepted":true,"style":s}}});
    assert_eq!(suggestion(&data), Some(s));
    data["votes"]["1"]["accepted"] = json!(false);
    assert!(suggestion(&data).is_none());
}

#[test]
fn round_trip_preset_and_replace_feedback() {
    let mut s = Studio::new(None, true);
    s.p = json!({"cut_id":2,"story":{"sources":{"1":"id"},"mode":"demo","limit":30,"brief":"PRIVATE","terms":"BotCut","ranker":"huey","accent":"sky"}});
    s.draft = brief(&s.p);
    s.burn = true;
    s.feedback(true).unwrap();
    s.feedback(false).unwrap();
    assert_eq!(read()["votes"].as_object().unwrap().len(), 1);
    assert!(suggestion(&read()).is_none());
    s.save_template("Launch").unwrap();
    let mut other = Studio::new(None, true);
    other.draft = json!({"brief":"Current brief","redact":"on"});
    other.apply_style(Some(0)).unwrap();
    assert_eq!(other.draft["brief"], "Current brief");
    assert_eq!(other.draft["terms"], "BotCut");
    assert_eq!(other.draft["ranker"], "local");
    assert_eq!(other.draft["frame"], "off");
    assert!(other.burn);
    assert!(!read().to_string().contains("PRIVATE"));
    other.forget(None).unwrap();
    other.forget(Some(0)).unwrap();
    assert_eq!(read(), json!({"votes":{},"templates":[]}));
}
