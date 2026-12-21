use super::*;
use Intent as A;
use workflow::{Confirm, brief};
fn path(p: &Path) -> String {
    p.display().to_string()
}
fn unique(src: &Path, kind: &str) -> Result<PathBuf> {
    let id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_millis();
    Ok(src.with_file_name(format!(
        "{}-{kind}-{id}.edl.json",
        src.file_stem().unwrap_or_default().to_string_lossy()
    )))
}
fn snapshot(p: &Value) -> Value {
    let mut v = p.clone();
    v["saved_cuts"] = json!([]);
    v
}
fn pin(p: &mut Value, id: &Value, on: bool) {
    let mut pins = list(&p["story"]["pinned"]).to_vec();
    pins.retain(|v| v != id);
    if on {
        pins.push(id.clone())
    }
    p["story"]["pinned"] = pins.into();
}
fn difference(old: &Value, new: &Value) -> String {
    let v = version(old);
    let ranges = |p: &Value| {
        list(&p["timeline"])
            .iter()
            .map(|s| {
                let clip = list(&p["clips"])
                    .iter()
                    .find(|c| c["id"] == s["video_clip_id"]);
                json!([
                    s["source_clip_id"],
                    s["source_start"],
                    s["source_end"],
                    s["timeline_start"],
                    s["timeline_end"],
                    s["video_clip_id"],
                    clip.map(|c| &c["path"]),
                    s["video_start"],
                    s["video_end"],
                    s["zoom"],
                    s["eye_x"],
                    s["eye_y"]
                ])
            })
            .collect::<Vec<_>>()
    };
    if ranges(old) == ranges(new) {
        if ["redact", "black", "dissolve", "fade"]
            .iter()
            .any(|&k| (old["story"]["screen"][k] == true) != (new["story"]["screen"][k] == true))
        {
            return format!("Screen effects changed · Same length as V{v}");
        }
        if brief(old)["terms"] != brief(new)["terms"]
            || brief(old)["accent"] != brief(new)["accent"]
        {
            return format!("Brand settings changed · Same footage as V{v}");
        }
        if brief(old)["voice"] != brief(new)["voice"]
            || brief(old)["caption-style"] != brief(new)["caption-style"]
        {
            return format!("Audio or caption settings changed · Same footage as V{v}");
        }
        if old["story"]["cues"] == new["story"]["cues"] {
            return format!("Same footage as V{v}");
        }
        return format!("Captions changed · Same footage as V{v}");
    }
    let delta = duration(new) - duration(old);
    if delta.abs() < 0.05 {
        return format!("Different footage · Same length as V{v}");
    }
    format!(
        "{:.1}s {} than V{v}",
        delta.abs(),
        if delta > 0. { "longer" } else { "shorter" }
    )
}
impl Studio {
    pub(super) fn open(&mut self, files: Vec<PathBuf>) -> Result<()> {
        ensure!(
            !self.busy() && self.dialog.is_none() && self.confirm.is_none(),
            "Finish the current operation first"
        );
        if self.risk() || !self.drafts.is_empty() {
            self.confirm = Some(Confirm::Open(files));
            self.mode = 0;
            return Ok(());
        }
        self.open_checked(files, false)
    }
    pub(super) fn open_checked(&mut self, files: Vec<PathBuf>, consent: bool) -> Result<()> {
        ensure!(
            !self.busy() && self.dialog.is_none(),
            "Finish the current operation first"
        );
        let files = files
            .into_iter()
            .map(|f| f.canonicalize())
            .collect::<std::io::Result<Vec<_>>>()?;
        let src = files.first().context("Choose a recording")?;
        self.repair = None;
        self.retry = None;
        self.output = None;
        self.output_is_dir = false;
        if files
            .iter()
            .any(|p| p.extension().is_some_and(|s| s == "json"))
        {
            ensure!(files.len() == 1, "Open one project at a time");
            let pending = jobs::recover(src)?;
            if let Err(err) = botcut_engine::verify_project(src) {
                self.repair = Some(src.clone());
                anyhow::bail!("{err}")
            }
            self.load(src.clone(), true)?;
            if let Some(message) = pending {
                self.message = message;
                self.failed = true
            }
            return Ok(());
        }
        if self.superwhisper && !consent {
            self.check_route();
            self.confirm = Some(Confirm::Transcribe(files));
            self.mode = 0;
            return Ok(());
        }
        let project = unique(src, "botcut")?;
        let default_ranker = self.default_ranker().to_owned();
        let mut args = vec!["ingest".to_owned()];
        args.extend(files.iter().map(|p| path(p)));
        args.extend([
            "--mode".into(),
            "demo".into(),
            "--stt".into(),
            if self.superwhisper {
                "superwhisper"
            } else {
                "auto"
            }
            .into(),
        ]);
        if default_ranker != "local" {
            args.extend(["--ranker".into(), default_ranker]);
        }
        args.extend(["--out".into(), path(&project)]);
        self.start(Request {
            args,
            project,
            title: "Creating V1".into(),
            edit: None,
            output: None,
        })
    }
    fn refresh_thumbs(&mut self) {
        self.valid_thumbs.clear();
        if let Some(map) = self.p["story"]["thumbs"].as_object() {
            for (k, v) in map {
                if let Some(s) = v.as_str().filter(|s| !s.is_empty()) {
                    let pb = PathBuf::from(s);
                    if pb.is_file() {
                        self.valid_thumbs.insert(k.clone(), pb);
                    }
                }
            }
        }
    }
    fn load(&mut self, file: PathBuf, reset: bool) -> Result<()> {
        let bytes = std::fs::read(&file)?;
        let rev = jobs::digest(&bytes);
        self.load_bytes(file, bytes, rev, reset)
    }
    fn load_bytes(&mut self, file: PathBuf, bytes: Vec<u8>, rev: String, reset: bool) -> Result<()> {
        let p: Value = serde_json::from_slice(&bytes)?;
        let switch = !reset && version(&p) != version(&self.p);
        self.message = format!("V{} ready · {}", version(&p), clock(duration(&p)));
        if p["story"]["mode"] != "cleanup" {
            self.message += &format!(" · {}s target", p["story"]["limit"])
        }
        if switch {
            if self.dirty() {
                self.drafts.insert(version(&self.p), self.draft.clone());
            } else {
                self.drafts.remove(&version(&self.p));
            }
            self.message += &format!(" · {}", difference(&self.p, &p));
            self.compare = Some(version(&self.p))
        }
        if reset {
            self.drafts.clear();
            self.returning = false;
            self.compare = None
        }
        if reset || switch {
            self.panel = Panel::Moments;
            self.line = None;
            self.undo.clear();
            self.redo.clear();
            self.draft = self
                .drafts
                .remove(&version(&p))
                .unwrap_or_else(|| brief(&p));
            self.reset_fields();
            self.advanced = false;
            self.asking = false;
            self.finishing = false;
            self.custom = !matches!(self.draft["limit"].as_u64(), Some(15 | 30 | 60 | 90));
        }
        self.reopen = false;
        self.seek_at = None;
        self.reviewed = false;
        self.rev = rev;
        self.file = file;
        self.failed = false;
        self.repair = None;
        self.selected = None;
        // Skip full GStreamer teardown when the mastered audio and video timeline spans are unchanged
        // (e.g. pinning a moment or correcting caption spelling).
        let same_media = !reset
            && !switch
            && self.player.is_some()
            && self.prepared.is_none()
            && p["preview_audio"] == self.p["preview_audio"]
            && p["timeline"] == self.p["timeline"]
            && p["story"]["screen"] == self.p["story"]["screen"];
        if !same_media {
            self.playing = false;
            self.time = 0.;
            self.expired = self.frame.take();
            self.player = Some(
                self.prepared
                    .take()
                    .unwrap_or_else(|| Timeline::start(snapshot(&p), self.silent)),
            );
            self.send(Control::Mute(self.muted));
        }
        self.p = p;
        self.refresh_thumbs();
        self.record_recent(&self.file.clone());
        // Quietly build VA-API 1080p HD seek proxies in the background for >1080p clips when uncached
        if let Some(cache_dir) = self.p["preview_audio"]
            .as_str()
            .and_then(|s| Path::new(s).parent())
            .map(Path::to_path_buf)
        {
            for c in list(&self.p["clips"]) {
                if num(&c["width"]) > 1920. {
                    let id_key = c["id"].to_string();
                    if let Some(fp) = self.p["story"]["sources"][&id_key].as_str() {
                        botcut_engine::spawn_auto_proxy(
                            PathBuf::from(txt(&c["path"])),
                            num(&c["duration"]),
                            fp.to_string(),
                            cache_dir.clone(),
                        );
                    }
                }
            }
        }
        Ok(())
    }
    pub(super) fn finish_fast_edit(
        &mut self,
        title: String,
        is_switch: bool,
        res: Result<(Vec<u8>, String)>,
    ) -> Result<()> {
        let (bytes, rev) = match res {
            Ok(v) => v,
            Err(e) => {
                if e.to_string().to_lowercase().contains("changed") {
                    self.reopen = !self.file.as_os_str().is_empty();
                }
                return Err(e);
            }
        };
        let old = snapshot(&self.p);
        let t = self.time;
        let same_media = !is_switch
            && serde_json::from_slice::<Value>(&bytes).ok().is_some_and(|np| {
                np["preview_audio"] == self.p["preview_audio"]
                    && np["timeline"] == self.p["timeline"]
                    && np["story"]["screen"] == self.p["story"]["screen"]
            });
        self.load_bytes(self.file.clone(), bytes, rev, false)?;
        if version(&old) != version(&self.p) {
            self.returning = is_switch;
        }
        if version(&old) == version(&self.p) {
            match title.as_str() {
                "Undo" => {
                    self.undo.pop();
                    self.redo.push(old)
                }
                "Redo" => {
                    self.redo.pop();
                    self.undo.push(old)
                }
                _ => {
                    self.redo.clear();
                    self.undo.push(old);
                    if self.undo.len() > 30 {
                        self.undo.remove(0);
                    }
                }
            }
            if !same_media {
                self.seek(t);
            }
        }
        Ok(())
    }
    pub(super) fn request(&self, op: &str, title: String) -> Request {
        Request {
            args: vec![
                op.into(),
                path(&self.file),
                "--revision".into(),
                self.rev.clone(),
            ],
            project: self.file.clone(),
            title,
            edit: None,
            output: None,
        }
    }
    pub(super) fn start(&mut self, r: Request) -> Result<()> {
        ensure!(!self.busy(), "Already working");
        self.reopen = false;
        self.repair = None;
        self.job = Some(if self.superwhisper {
            r.start_for(&self.sw_mode)?
        } else {
            r.start()?
        });
        self.message = r.title;
        self.failed = false;
        self.output = None;
        self.output_is_dir = false;
        self.retry = None;
        Ok(())
    }
    pub(super) fn finish(&mut self, r: Request) -> Result<()> {
        if let Some(out) = r.output {
            if r.args[0] == "campaign" {
                self.output_is_dir = out.is_dir();
                self.output = Some(out);
                self.panel = Panel::Moments;
                self.message = format!(
                    "Campaign ready · {} videos",
                    if r.args.iter().any(|v| v == "--pack") {
                        15
                    } else {
                        3
                    }
                );
                return Ok(());
            }
            self.output_is_dir = out.is_dir();
            self.output = Some(out);
            self.panel = Panel::Moments;
            self.message = format!(
                "V{} exported · {} · {}",
                version(&self.p),
                self.dimensions(),
                clock(duration(&self.p))
            );
            return Ok(());
        }
        let reset = matches!(r.args[0].as_str(), "ingest" | "recover");
        let old = snapshot(&self.p);
        let t = self.time;
        self.load(r.project, reset)?;
        if version(&old) != version(&self.p) {
            self.returning = r.args.iter().any(|a| a == "--switch-cut");
        }
        if !reset && version(&old) == version(&self.p) {
            if r.args[0] == "direct" {
                match r.title.as_str() {
                    "Undo" => {
                        self.undo.pop();
                        self.redo.push(old)
                    }
                    "Redo" => {
                        self.redo.pop();
                        self.undo.push(old)
                    }
                    _ => {
                        self.redo.clear();
                        self.undo.push(old);
                        if self.undo.len() > 30 {
                            self.undo.remove(0);
                        }
                    }
                }
            } else {
                self.message = "Optimized preview ready".into()
            }
            self.seek(t)
        }
        Ok(())
    }
    fn save(&mut self, p: Value, action: &str) -> Result<()> {
        ensure!(!self.busy(), "Already working");
        let file = self.file.clone();
        let rev = self.rev.clone();
        let json_str = serde_json::to_string(&p)?;
        let title = action.to_string();
        self.reopen = false;
        self.repair = None;
        self.failed = false;
        self.output = None;
        self.output_is_dir = false;
        self.retry = None;
        self.message = title.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let res = botcut_engine::fast_inline_edit(&file, &rev, &json_str)
                .map_err(|e| anyhow::anyhow!(e));
            let _ = tx.send(res);
        });
        self.fast_edit = Some((title, false, rx));
        Ok(())
    }
    fn edit(&mut self, op: &str, i: usize) -> Result<()> {
        let mut p = snapshot(&self.p);
        if op == "line" || op == "take" {
            let target = p["lines"][i].clone();
            let mut ids = vec![];
            for l in p["lines"].as_array_mut().context("Missing lines")? {
                if l["id"] == target["id"]
                    || (op == "take" && l["take_group"] == target["take_group"])
                {
                    let keep = if op == "take" {
                        l["id"] == target["id"]
                    } else {
                        l["keep"] != true
                    };
                    l["keep"] = json!(keep);
                    l["cut_reason"] = json!(if keep { "" } else { "removed" });
                    ids.push(l["id"].clone())
                }
            }
            for id in ids {
                pin(&mut p, &id, true)
            }
        } else {
            for id in list(&self.p["timeline"][i]["line_ids"]) {
                pin(&mut p, id, op != "unpin");
                for l in p["lines"]
                    .as_array_mut()
                    .context("Missing transcript")?
                    .iter_mut()
                    .filter(|l| l["id"] == *id)
                {
                    if op == "cut" {
                        l["keep"] = json!(false);
                        l["cut_reason"] = json!("removed")
                    }
                    if op == "original" {
                        l["broll_beat_id"] = json!(-1)
                    }
                }
            }
        }
        self.save(p, "Updating cut")
    }
    fn word(&mut self, i: usize, j: usize, text: Option<String>) -> Result<()> {
        let mut p = snapshot(&self.p);
        let l = &mut p["lines"][i];
        let id = l["id"].clone();
        let w = &mut l["words"][j];
        if let Some(text) = text {
            ensure!(!text.trim().is_empty(), "Enter a correction");
            w["text"] = json!(text.trim());
            l["text"] = json!(
                list(&l["words"])
                    .iter()
                    .map(|w| txt(&w["text"]))
                    .collect::<Vec<_>>()
                    .join(" ")
            );
        } else {
            let cut = w["cut"] != true;
            w["cut"] = json!(cut);
            w["cut_reason"] = json!(if cut { "removed" } else { "" })
        }
        pin(&mut p, &id, true);
        self.save(p, "Updating transcript")
    }
    fn trim_edge(&mut self, shot_idx: usize, is_start: bool, delta_ms: i32) -> Result<()> {
        let mut p = snapshot(&self.p);
        let seg = self
            .p["timeline"]
            .get(shot_idx)
            .context("Select an existing moment")?;
        let line_ids = list(&seg["line_ids"]);
        let target_id = if is_start {
            line_ids.first()
        } else {
            line_ids.last()
        }
        .context("Missing line")?;
        let delta = delta_ms as f64 / 1000.0;
        let clip_id = seg["source_clip_id"].as_u64().unwrap_or(0);
        let clip_dur = list(&p["clips"])
            .iter()
            .find(|c| c["id"].as_u64() == Some(clip_id))
            .map(|c| num(&c["duration"]))
            .unwrap_or(9999.0);
        let l = p["lines"]
            .as_array_mut()
            .context("Missing lines")?
            .iter_mut()
            .find(|l| &l["id"] == target_id)
            .context("Missing target line")?;
        let start = num(&l["start"]);
        let end = num(&l["end"]);
        if is_start {
            let next_start = (start + delta).clamp(0.0, (end - 0.25).max(0.0));
            l["start"] = json!(next_start);
            if let Some(words) = l["words"].as_array_mut() {
                if let Some(w) = words.iter_mut().find(|w| w["cut"] != true) {
                    w["start"] = json!(next_start.min(num(&w["end"]) - 0.05));
                }
            }
        } else {
            let next_end = (end + delta).clamp(start + 0.25, clip_dur);
            l["end"] = json!(next_end);
            if let Some(words) = l["words"].as_array_mut() {
                if let Some(w) = words.iter_mut().rev().find(|w| w["cut"] != true) {
                    w["end"] = json!(next_end.max(num(&w["start"]) + 0.05));
                }
            }
        }
        pin(&mut p, target_id, true);
        self.save(p, "Trimming shot handle")
    }
    pub(super) fn add_canvas_mask(&mut self, rect: [u32; 4]) -> Result<()> {
        ensure!(rect[0] < rect[2] && rect[1] < rect[3], "Draw a larger mask box");
        let mut p = snapshot(&self.p);
        let shot_idx = self
            .selected
            .or_else(|| {
                list(&p["timeline"]).iter().position(|s| {
                    self.time >= num(&s["timeline_start"]) && self.time < num(&s["timeline_end"])
                })
            })
            .unwrap_or(0);
        let seg = p["timeline"]
            .get(shot_idx)
            .context("No active shot to mask")?
            .clone();
        let shot_id = seg["id"].to_string();
        let clip_key = seg["video_clip_id"].to_string();
        let source = txt(&p["story"]["sources"][&clip_key]).to_string();
        let start_ms = (num(&seg["video_start"]) * 1000.0).round() as i64;
        let end_ms = (num(&seg["video_end"]) * 1000.0).round() as i64;
        let samples = (((end_ms - start_ms).max(1) as f64) / 2000.0)
            .ceil()
            .clamp(1.0, 30.0) as usize;
        p["story"]["screen"]["redact"] = json!(true);
        p["story"]["screen"]["frame"] = json!(false);
        // Ensure every shot has a valid scan entry so screen::verify succeeds immediately
        for s in list(&self.p["timeline"]) {
            let sid = s["id"].to_string();
            let ck = s["video_clip_id"].to_string();
            let src = txt(&p["story"]["sources"][&ck]).to_string();
            let sm = (num(&s["video_start"]) * 1000.0).round() as i64;
            let em = (num(&s["video_end"]) * 1000.0).round() as i64;
            let smp = (((em - sm).max(1) as f64) / 2000.0).ceil().clamp(1.0, 30.0) as usize;
            if !p["story"]["screen"]["scans"][&sid].is_object() {
                p["story"]["screen"]["scans"][&sid] = json!({
                    "source": src,
                    "start": sm,
                    "end": em,
                    "samples": smp,
                    "boxes": []
                });
            }
        }
        let entry = &mut p["story"]["screen"]["scans"][&shot_id];
        entry["source"] = json!(source);
        entry["start"] = json!(start_ms);
        entry["end"] = json!(end_ms);
        entry["samples"] = json!(samples);
        let mut boxes = list(&entry["boxes"]).to_vec();
        boxes.push(json!(rect));
        entry["boxes"] = json!(boxes);
        self.mask_draw = false;
        self.mask_drag = None;
        self.save(p, "Adding privacy mask")
    }
    fn clear_shot_masks(&mut self, shot_idx: usize) -> Result<()> {
        let mut p = snapshot(&self.p);
        let shot_id = p["timeline"]
            .get(shot_idx)
            .context("Select a moment")?["id"]
            .to_string();
        if let Some(scan) = p["story"]["screen"]["scans"].get_mut(&shot_id) {
            scan["boxes"] = json!([]);
        }
        let any_left = p["story"]["screen"]["scans"]
            .as_object()
            .is_some_and(|m| m.values().any(|v| !list(&v["boxes"]).is_empty()));
        if !any_left {
            p["story"]["screen"]["redact"] = json!(false);
        }
        self.save(p, "Clearing masks")
    }
    fn prompt(&mut self, kind: Prompt) {
        // Use clean native inline GPUI inputs for all text prompts (zero zenity popups for text!)
        match kind {
            Prompt::Terms => {
                self.fields[6] = input::Field::new(txt(&self.draft["terms"]));
                self.inline_prompt = Some(InlinePrompt::Terms);
                self.field = Some(6);
                return;
            }
            Prompt::Preset => {
                self.fields[6] = input::Field::new("");
                self.inline_prompt = Some(InlinePrompt::Preset);
                self.field = Some(6);
                return;
            }
            Prompt::Correct(i, j) => {
                self.fields[6] = input::Field::new(txt(&self.p["lines"][i]["words"][j]["text"]));
                self.inline_prompt = Some(InlinePrompt::Correct(i, j));
                self.field = Some(6);
                return;
            }
            _ => {}
        }
        let mut cmd = Command::new("zenity");
        match kind {
            Prompt::Terms | Prompt::Preset | Prompt::Correct(_, _) => unreachable!(),
            Prompt::Open => {
                cmd.args([
                    "--file-selection",
                    "--multiple",
                    "--separator=\n",
                    "--title=Open recordings or a BotCut project",
                ]);
            }
            Prompt::Project => {
                cmd.args([
                    "--file-selection",
                    "--title=Open BotCut project",
                    "--file-filter=BotCut projects | *.edl.json",
                ]);
            }
            Prompt::Campaign(_) => {
                cmd.args([
                    "--file-selection",
                    "--directory",
                    "--title=Choose a parent folder for the campaign",
                ]);
            }
            Prompt::Save => {
                cmd.args([
                    "--file-selection",
                    "--save",
                    "--title=Export MP4",
                    &format!("--filename={}", path(&self.suggested())),
                ]);
            }
            Prompt::Replace(_) => {
                cmd.args(["--file-selection", "--title=Choose replacement video"]);
            }
            Prompt::Music => {
                cmd.args([
                    "--file-selection",
                    "--title=Choose background music",
                    "--file-filter=Audio & video | *.mp3 *.wav *.m4a *.aac *.flac *.ogg *.opus *.mp4 *.mkv",
                ]);
            }
            Prompt::Broll => {
                cmd.args([
                    "--file-selection",
                    "--title=Choose B-roll video clip",
                    "--file-filter=Video files | *.mp4 *.mov *.mkv *.webm",
                ]);
            }
        }
        let (tx, rx) = mpsc::channel();
        self.dialog = Some(rx);
        std::thread::spawn(move || {
            let r = cmd
                .output()
                .context("Open dialog · Install zenity")
                .and_then(|o| {
                    if o.status.code() == Some(1) {
                        return Ok(String::from("\0"));
                    }
                    ensure!(
                        o.status.success(),
                        "Dialog failed · {}",
                        String::from_utf8_lossy(&o.stderr)
                    );
                    Ok(String::from_utf8(o.stdout)?
                        .trim_end_matches('\n')
                        .to_owned())
                });
            let _ = tx.send((kind, r));
        });
    }
    pub(super) fn answer(&mut self, kind: Prompt, s: String) -> Result<()> {
        if s == "\0" {
            return Ok(());
        }
        match kind {
            Prompt::Preset => self.save_template(&s),
            Prompt::Terms => {
                ensure!(
                    s.len() <= 300
                        && s.split_whitespace()
                            .all(|w| w.chars().all(|c| c.is_alphanumeric() || c == '-')),
                    "Use letters, digits, hyphens and spaces"
                );
                self.draft["terms"] = json!(s);
                Ok(())
            }
            Prompt::Open | Prompt::Project => self.open(s.lines().map(PathBuf::from).collect()),
            Prompt::Campaign(pack) => {
                let mut r = self.request("campaign", "Building campaign".into());
                let folder = PathBuf::from(s).join(format!(
                    "BotCut V{} {}",
                    version(&self.p),
                    if pack { "campaign" } else { "formats" }
                ));
                ensure!(
                    !folder.exists(),
                    "Campaign folder exists. Choose a different parent folder."
                );
                r.args.extend(["--out".into(), path(&folder)]);
                r.output = Some(folder);
                if pack {
                    r.args.push("--pack".into())
                }
                if self.p["story"]["screen"]["redact"] == true {
                    ensure!(self.reviewed && !pack, "Review this masked cut first.");
                    r.args.push("--reviewed-masks".into())
                }
                if self.burn {
                    r.args.push("--captions".into())
                }
                self.start(r)
            }
            Prompt::Save => {
                let out = if s.ends_with(".mp4") {
                    s
                } else {
                    format!("{s}.mp4")
                };
                ensure!(!Path::new(&out).exists(), "Choose a new file name");
                let mut r = self.request("export", format!("Exporting V{}", version(&self.p)));
                r.output = Some(PathBuf::from(&out));
                r.args.extend(["--out".into(), out]);
                if self.p["story"]["screen"]["redact"] == true {
                    ensure!(self.reviewed, "Review the masks, audio and captions first.");
                    r.args.push("--reviewed-masks".into());
                }
                if self.burn && !list(&self.p["story"]["cues"]).is_empty() {
                    r.args.push("--captions".into())
                }
                self.start(r)
            }
            Prompt::Replace(i) => {
                let mut r = self.request("direct", "Replacing picture".into());
                r.args.extend(["--replace-shot".into(), i.to_string(), s]);
                self.start(r)
            }
            Prompt::Music => {
                let mut r = self.request("direct", "Adding background music".into());
                r.args.extend(["--music".into(), s]);
                self.start(r)
            }
            Prompt::Broll => {
                let mut r = self.request("direct", "Adding B-roll".into());
                r.args.extend(["--broll".into(), s]);
                self.start(r)
            }
            Prompt::Correct(i, j) => self.word(i, j, Some(s)),
        }
    }
    pub(super) fn handle(&mut self, a: Intent) -> Result<()> {
        if self.dialog.is_some() {
            return Ok(());
        }
        if self.confirm.is_some() {
            return match a {
                A::Confirm => self.confirm_action(false),
                A::LocalOnly => self.confirm_action(true),
                A::Back => {
                    self.confirm = None;
                    Ok(())
                }
                _ => Ok(()),
            };
        }
        match a {
            A::Close => {
                self.drawer = false;
                self.panel = Panel::Moments
            }
            A::Play => self.send(Control::Play(!self.playing)),
            A::Mute => {
                self.muted = !self.muted;
                self.send(Control::Mute(self.muted))
            }
            A::Caption => self.caption = !self.caption,
            A::Guides => self.guides = (self.guides + 1) % 4,
            A::Focus => {
                if !self.p.is_null() {
                    self.mode = (self.mode + 1) % 3
                }
            }
            A::LoopOff => {
                self.selected = None;
                self.drawer = false;
                self.send(Control::Loop(None))
            }
            A::Panel(p) => {
                if self.p.is_null()
                    && matches!(
                        p,
                        Panel::Export | Panel::Versions | Panel::Transcript | Panel::Brief
                    )
                {
                    return Ok(());
                }
                self.mode = 0;
                self.drawer = true;
                self.panel = p
            }
            A::Moment(i) => {
                let s = &self.p["timeline"][i];
                let t = num(&s["timeline_start"]);
                self.selected = Some(i);
                self.send(Control::Loop(Some((t, num(&s["timeline_end"])))));
                self.send(Control::Seek(t));
                self.send(Control::Play(true))
            }
            A::Line(i) => {
                self.line = Some(i);
                let id = &self.p["lines"][i]["id"];
                if let Some(s) = list(&self.p["timeline"])
                    .iter()
                    .find(|s| list(&s["line_ids"]).contains(id))
                {
                    self.seek(num(&s["timeline_start"]))
                }
            }
            A::Cancel => {
                if let Some(j) = &mut self.job {
                    j.stop()
                }
            }
            _ if self.busy() => return Ok(()),
            A::Confirm | A::Back | A::LocalOnly => {}
            A::Feedback(accept) => return self.feedback(accept),
            A::ApplyStyle(i) => return self.apply_style(i),
            A::Forget(i) => return self.forget(i),
            A::Custom => self.custom = true,
            A::Ask => {
                self.asking = !self.asking;
                self.advanced = false;
                self.finishing = false;
            }
            A::Advanced => {
                self.advanced = !self.advanced;
                self.finishing = false;
            }
            A::FinishOptions => {
                self.finishing = !self.finishing;
                self.advanced = false;
            }
            A::Reopen => return self.open(vec![self.file.clone()]),
            A::Reimport => self.prompt(Prompt::Open),
            A::ChangeWorker => {
                self.panel = Panel::Brief;
                self.mode = 0;
                self.advanced = true;
                self.retry = None;
                self.failed = false;
                self.message = "Choose an opening selector and create a new cut".into()
            }
            A::Dismiss => {
                self.failed = false;
                self.reopen = false;
                self.retry = None;
                self.repair = None;
                self.message = "Ready".into()
            }
            A::Retry => {
                if let Some(r) = self.retry.clone() {
                    return self.start(r);
                }
            }
            A::Recover => {
                if let Some(src) = &self.repair {
                    let project = unique(src, "recovered")?;
                    return self.start(Request {
                        args: vec!["recover".into(), path(src), path(&project)],
                        project,
                        title: "Checking sources".into(),
                        output: None,
                        edit: None,
                    });
                }
            }
            A::Show(play) => {
                if let Some(out) = &self.output {
                    let f = if play || out.is_dir() {
                        out.as_path()
                    } else {
                        out.parent().context("Missing export folder")?
                    };
                    std::thread::spawn({
                        let f = f.to_owned();
                        move || {
                            let _ = Command::new("xdg-open").arg(f).status();
                        }
                    });
                }
            }
            A::Optimize => {
                return self.start(self.request("optimize", "Optimizing preview".into()));
            }
            A::Burn => self.burn = !self.burn,
            A::Reviewed => self.reviewed = !self.reviewed,
            A::Stt(s) => {
                self.superwhisper = s;
                if s {
                    self.check_route()
                }
            }
            A::Prompt(k) => self.prompt(k),
            A::ClearMusic => {
                let mut r = self.request("direct", "Removing background music".into());
                r.args.extend(["--music".into(), String::new()]);
                return self.start(r);
            }
            A::InlineCancel => {
                self.inline_prompt = None;
                self.field = None;
            }
            A::InlineSubmit => {
                let text = self.fields[6].text.clone();
                if let Some(kind) = self.inline_prompt.take() {
                    self.field = None;
                    let prompt = match kind {
                        InlinePrompt::Correct(i, j) => Prompt::Correct(i, j),
                        InlinePrompt::Terms => Prompt::Terms,
                        InlinePrompt::Preset => Prompt::Preset,
                    };
                    return self.answer(prompt, text);
                }
            }
            A::TrimEdge(i, is_start, delta_ms) => return self.trim_edge(i, is_start, delta_ms),
            A::MaskMode => {
                if !self.p.is_null() {
                    self.mask_draw = !self.mask_draw;
                    self.mask_drag = None;
                    self.message = if self.mask_draw {
                        "Mask mode · Drag across the video to redact private info (Esc/X to exit)"
                            .into()
                    } else {
                        "Mask mode off".into()
                    };
                }
            }
            A::ClearMasks(i) => return self.clear_shot_masks(i),
            A::DefaultRanker(r) => return self.set_default_ranker(r),
            A::OpenRecent(i) => {
                if let Some(p) = list(&self.preferences["recents"])
                    .get(i)
                    .and_then(|v| v.as_str())
                    .map(PathBuf::from)
                {
                    return self.open(vec![p]);
                }
            }
            A::OpenDraft(i) => {
                if let Some(p) = self.draft_items.get(i).and_then(|d| d.path.clone()) {
                    return self.open(vec![p]);
                }
            }
            A::RefreshDrafts => {
                self.draft_items = preferences::scan_drafts();
            }
            A::Select("transition", choice) => {
                for key in ["fade", "black", "dissolve"] {
                    self.draft[key] = json!(if choice == key { "on" } else { "off" })
                }
            }
            A::Select(k, o) => {
                if k == "redact" && o == "on" {
                    self.draft["frame"] = json!("off")
                }
                self.draft[k] = if k == "limit" {
                    json!(o.parse::<u32>()?)
                } else {
                    json!(o)
                };
                if k == "limit" {
                    self.custom = false;
                    self.fields[1] = input::Field::new(o)
                }
            }
            A::Switch(id) => {
                if self.risk() {
                    self.confirm = Some(Confirm::Switch(id));
                    self.mode = 0;
                    return Ok(());
                }
                return self.switch(id);
            }
            A::Create => {
                ensure!(self.valid_limit(), "Choose 3 to 300 seconds");
                let n = list(&self.p["saved_cuts"])
                    .iter()
                    .map(version)
                    .fold(version(&self.p), u64::max)
                    + 1;
                let mut r = self.request("direct", format!("Creating V{n}"));
                if self.asking {
                    r.args.extend([
                        "--ask".into(),
                        txt(&self.draft["editor"]).into(),
                        txt(&self.draft["ask"]).trim().into(),
                    ]);
                    return self.start(r);
                }
                let mut base = brief(&self.p);
                for k in ["ask", "editor"] {
                    base[k] = self.draft[k].clone();
                }
                let mut options = vec![];
                let mut changed = false;
                for key in ["frame", "waits", "black", "dissolve", "fade", "redact"] {
                    if self.draft[key] == "on" {
                        options.push(key)
                    }
                    changed |= base[key] != self.draft[key];
                    base[key] = self.draft[key].clone();
                }
                if changed {
                    r.args.extend([
                        "--screen".into(),
                        if options.is_empty() {
                            "off".into()
                        } else {
                            options.join(",")
                        },
                    ]);
                }
                for (k, flag) in [
                    ("voice", "--voice"),
                    ("caption-style", "--caption-style"),
                    ("terms", "--terms"),
                    ("accent", "--accent"),
                    ("headline", "--headline"),
                    ("brand_name", "--brand"),
                ] {
                    if base[k] != self.draft[k] {
                        r.args.extend([flag.into(), txt(&self.draft[k]).into()]);
                        base[k] = self.draft[k].clone();
                        changed = true;
                    }
                }
                if changed {
                    if base == self.draft {
                        r.args.push("--picture-only".into());
                        return self.start(r);
                    }
                }
                r.args.push("--new-cut".into());
                for k in ["mode", "brief", "reference", "ranker"] {
                    r.args
                        .extend([format!("--{k}"), txt(&self.draft[k]).into()])
                }
                if self.draft["mode"] != "cleanup" {
                    r.args
                        .extend(["--strategy".into(), txt(&self.draft["strategy"]).into()]);
                    if self.draft["review"] == "on" {
                        r.args.push("--review-timing".into())
                    }
                } else {
                    r.args.extend(["--strategy".into(), "balanced".into()]);
                }
                let limit = if self.draft["mode"] == "cleanup" {
                    self.p["story"]["limit"].to_string()
                } else {
                    self.draft["limit"].to_string()
                };
                r.args.extend(["--seconds".into(), limit]);
                return self.start(r);
            }
            A::Edit(op, i) => return self.edit(op, i),
            A::Word(i, j) => return self.word(i, j, None),
            A::Undo(redo) => {
                if let Some(v) = if redo {
                    self.redo.last()
                } else {
                    self.undo.last()
                } {
                    return self.save(v.clone(), if redo { "Redo" } else { "Undo" });
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        A, Command, Duration, Instant, Prompt, Result, Studio, duration, ensure, jobs, list, path,
        version,
    };
    use anyhow::Context as _;
    fn wait(s: &mut Studio) -> Result<()> {
        let deadline = Instant::now() + Duration::from_secs(100);
        if let Some((title, is_switch, rx)) = s.fast_edit.take() {
            let res = rx
                .recv_timeout(Duration::from_secs(100))
                .context("Fast edit timed out")?;
            return s.finish_fast_edit(title, is_switch, res);
        }
        let mut job = s.job.take().context("No job started")?;
        loop {
            if let Some(r) = job.poll() {
                r?;
                return s.finish(job.request.clone());
            }
            ensure!(Instant::now() < deadline, "Timed out");
            std::thread::sleep(Duration::from_millis(15))
        }
    }
    #[test]
    fn invalid_custom_limit_and_project_risk() {
        let mut s = Studio::new(None, true);
        s.p = serde_json::json!({"story":{"mode":"demo","limit":30,"ranker":"local"}});
        s.draft = crate::workflow::brief(&s.p);
        assert!(!s.dirty());
        s.draft["limit"] = serde_json::json!("oops");
        assert!(s.handle(A::Create).is_err());
        assert!(s.job.is_none());
        s.handle(A::Switch(2)).unwrap();
        assert!(s.confirm.is_some() && s.job.is_none());
        s.handle(A::Back).unwrap();
        assert!(s.dirty());
        s.handle(A::Select("mode", "cleanup")).unwrap();
        assert!(s.valid_limit());
    }
    #[test]
    fn caption_only_and_picture_differences() {
        let mut p = serde_json::json!({"cut_id":2,"timeline":[{"video_start":1.0,"timeline_end":4.0}],"story":{"cues":[]}});
        let old = p.clone();
        assert_eq!(super::difference(&old, &p), "Same footage as V2");
        p["story"]["cues"] = serde_json::json!([{"text":"One click"}]);
        assert!(super::difference(&old, &p).starts_with("Captions changed"));
        p["timeline"][0]["video_start"] = serde_json::json!(3.);
        assert!(super::difference(&old, &p).starts_with("Different footage"));
    }
    #[test]
    #[ignore = "uses a temporary copy of BOTCUT_TEST_PROJECT and the release engine"]
    fn recut_and_restore() -> Result<()> {
        gstreamer::init()?;
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("trial.edl.json");
        let src = std::env::var("BOTCUT_TEST_PROJECT")?;
        ensure!(
            Command::new(jobs::engine())
                .args(["recover", &src, &path(&file)])
                .status()?
                .success(),
            "Recovery failed"
        );
        let mut s = Studio::new(None, true);
        s.open(vec![file.clone()])?;
        let first = version(&s.p);
        s.handle(A::Select("limit", "30"))?;
        s.handle(A::Select("ranker", "local"))?;
        s.handle(A::Create)?;
        wait(&mut s)?;
        let short = version(&s.p);
        assert!(short > first);
        let len = duration(&s.p);
        let short_cut = s.p.clone();
        s.handle(A::Select("limit", "90"))?;
        s.handle(A::Create)?;
        s.handle(A::Create)?;
        assert_eq!(version(&s.p), short);
        s.handle(A::Play)?;
        wait(&mut s)?;
        let long = version(&s.p);
        assert_eq!(long, short + 1);
        assert_eq!(s.p["story"]["limit"], 90);
        eprintln!("30s cut {len:.2} → {}", s.message);
        if std::env::var_os("BOTCUT_EXPECT_LONGER").is_some() {
            assert!(duration(&s.p) > len + 30.)
        }
        s.handle(A::Switch(short))?;
        wait(&mut s)?;
        assert!((duration(&s.p) - len).abs() < 0.01);
        assert_eq!(short_cut["timeline"], s.p["timeline"]);
        for key in ["brief", "pinned", "cues"] {
            assert_eq!(short_cut["story"][key], s.p["story"][key]);
        }
        assert_eq!(
            s.draft["limit"], 90,
            "Session draft should survive switching"
        );
        assert_eq!(
            s.p["story"]["limit"], 30,
            "Draft must not alter the saved brief"
        );
        s.handle(A::Edit("pin", 0))?;
        wait(&mut s)?;
        let pins = s.p["story"]["pinned"].clone();
        assert!(!list(&pins).is_empty());
        s.handle(A::Undo(false))?;
        wait(&mut s)?;
        s.handle(A::Undo(true))?;
        wait(&mut s)?;
        assert_eq!(s.p["story"]["pinned"], pins);
        s.handle(A::Switch(long))?;
        assert!(s.confirm.is_some());
        s.handle(A::Confirm)?;
        wait(&mut s)?;
        s.open(vec![file.clone()])?;
        if s.confirm.is_some() {
            s.handle(A::Confirm)?;
        }
        assert_eq!(version(&s.p), long);
        let out = dir.path().join("preview.mp4");
        s.answer(Prompt::Save, path(&out))?;
        s.handle(A::Cancel)?;
        assert!(wait(&mut s).is_err());
        assert!(!out.exists());
        if duration(&s.p) < 25. {
            s.answer(Prompt::Save, path(&out))?;
            wait(&mut s)?;
            assert!(out.is_file())
        }
        Ok(())
    }
}
