use super::*;

pub enum Confirm {
    Switch(u64),
    Open(Vec<PathBuf>),
    Transcribe(Vec<PathBuf>),
}

pub fn brief(p: &Value) -> Value {
    let s = &p["story"];
    let rank = txt(&s["ranker"]);
    let mut value = json!({"strategy":match txt(&s["strategy"]){""=>"balanced",v=>v},"review":"off","mode":s["mode"],"brief":txt(&s["brief"]),"limit":s["limit"],"reference":txt(&s["reference"]),"ranker":if rank.is_empty(){"local"}else{rank}});
    value["accent"] = json!(match txt(&s["accent"]) {
        "" => "default",
        v => v,
    });
    value["terms"] = json!(txt(&s["terms"]));
    value["headline"] = json!(txt(&s["headline"]));
    value["brand_name"] = json!(txt(&s["brand_name"]));
    value["ask"] = json!("");
    value["editor"] = json!("local");
    value["voice"] = json!(if s["speech"] == true {
        "speech"
    } else {
        "original"
    });
    value["caption-style"] = json!(match txt(&s["caption_style"]) {
        "" => "classic",
        v => v,
    });
    for key in ["frame", "waits", "fade", "black", "dissolve", "redact"] {
        value[key] = json!(if s["screen"][key] == true {
            "on"
        } else {
            "off"
        })
    }
    value
}
pub fn read_route() -> String {
    Command::new("timeout")
        .args(["4", "superwhisper", "models", "show"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| serde_json::from_slice::<Value>(&o.stdout).ok())
        .and_then(|v| match txt(&v["processing"]) {
            "offline" | "offline_lite" | "cloud" => Some(txt(&v["processing"]).to_owned()),
            _ => None,
        })
        .unwrap_or_else(|| "unknown".into())
}
impl Studio {
    pub fn busy(&self) -> bool {
        self.job.is_some() || self.preparing.is_some() || self.fast_edit.is_some()
    }
    pub fn dirty(&self) -> bool {
        !self.p.is_null() && self.draft != brief(&self.p)
    }
    pub fn risk(&self) -> bool {
        self.dirty() || !self.undo.is_empty() || !self.redo.is_empty()
    }
    pub fn switch(&mut self, id: u64) -> Result<()> {
        ensure!(!self.busy(), "Already working");
        let file = self.file.clone();
        let rev = self.rev.clone();
        let title = format!("Loading V{id}");
        self.reopen = false;
        self.repair = None;
        self.failed = false;
        self.output = None;
        self.output_is_dir = false;
        self.retry = None;
        self.message = title.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let res = botcut_engine::fast_switch_cut(&file, &rev, id as usize)
                .map_err(|e| anyhow::anyhow!(e));
            let _ = tx.send(res);
        });
        self.fast_edit = Some((title, true, rx));
        Ok(())
    }
    pub fn route_label(&self) -> &'static str {
        if !self.superwhisper {
            return "Local Whisper";
        }
        match self.sw_mode.as_str() {
            "offline" => "Superwhisper · Offline",
            "offline_lite" => "Superwhisper · Offline Lite",
            "cloud" => "Superwhisper · Cloud",
            "" => "Checking Superwhisper…",
            _ => "Superwhisper · Route unknown",
        }
    }
    pub fn check_route(&mut self) {
        self.sw_mode.clear();
        let (tx, rx) = mpsc::channel();
        self.route = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(read_route());
        });
    }
    pub fn confirm_action(&mut self, local: bool) -> Result<()> {
        match self.confirm.take() {
            Some(Confirm::Switch(id)) => self.switch(id),
            Some(Confirm::Open(files)) => self.open_checked(files, false),
            Some(Confirm::Transcribe(files)) => {
                if local {
                    self.superwhisper = false;
                    self.route = None;
                }
                self.open_checked(files, true)
            }
            None => Ok(()),
        }
    }
    pub fn job_failed(&mut self, job: &Job, e: anyhow::Error) {
        let error = e.to_string();
        let stale = error.to_lowercase().contains("project changed")
            || error.contains("Reopen")
            || error.contains("changed after saving");
        if job.commit && error.starts_with("MP4 saved.") {
            self.output_is_dir = job.request.output.as_ref().is_some_and(|p| p.is_dir());
            self.output = job.request.output.clone();
        } else if stale || job.commit || job.request.output.as_ref().is_some_and(|out| out.exists())
        {
            self.reopen = !self.file.as_os_str().is_empty();
        } else if job.request.args.first().is_some_and(|s| s == "ingest")
            && job.request.args.iter().any(|s| s == "superwhisper")
        {
            self.panel = Panel::Settings;
            self.mode = 0;
        } else {
            self.retry = Some(job.request.clone());
        }
        self.report(Err(e));
    }
    pub fn suggested(&self) -> PathBuf {
        let file = self.file.file_name().unwrap_or_default().to_string_lossy();
        let stem = file.strip_suffix(".edl.json").unwrap_or(&file);
        let stem = stem.rsplit_once("-botcut-").map_or(stem, |(s, _)| s);
        self.file
            .with_file_name(format!("{stem}-V{}.mp4", version(&self.p)))
    }
    pub fn dimensions(&self) -> String {
        let clips = list(&self.p["clips"]);
        let Some(clip) = clips.iter().find(|c| c["role"] == "main").or(clips.first()) else {
            return String::new();
        };
        let (w, h) = (num(&clip["width"]) as u32, num(&clip["height"]) as u32);
        if self.p["story"]["mode"] == "demo" && w >= 1920 && w >= h {
            "1920 × 1080".into()
        } else {
            format!("{} × {}", w.next_multiple_of(2), h.next_multiple_of(2))
        }
    }
    pub fn valid_limit(&self) -> bool {
        if self.asking {
            return (1..=600).contains(&txt(&self.draft["ask"]).trim().chars().count());
        }
        self.draft["mode"] == "cleanup"
            || self.draft["limit"]
                .as_u64()
                .is_some_and(|n| (3..=300).contains(&n))
    }
    // A successful disk write and a playable video are separate milestones.
    pub fn prepare_saved(&mut self, r: Request) -> Result<()> {
        if r.output.is_some() {
            return self.finish(r);
        }
        let bytes = std::fs::read(&r.project)?;
        let p: Value = serde_json::from_slice(&bytes)?;
        let player = Timeline::start(p, self.silent);
        self.preparing = Some((r, player, jobs::digest(&bytes), Instant::now()));
        Ok(())
    }
    pub fn poll_preview(&mut self) -> Result<bool> {
        let Some((_, player, _, start)) = &self.preparing else {
            return Ok(false);
        };
        let (ready, error) = {
            let d = player.display.lock().unwrap();
            (d.ready, d.error.clone())
        };
        if !ready && error.is_none() && start.elapsed() < Duration::from_secs(30) {
            return Ok(false);
        }
        let (req, player, hash, _) = self.preparing.take().unwrap();
        if !ready || jobs::digest(&std::fs::read(&req.project)?) != hash {
            self.repair = Some(req.project);
            anyhow::bail!(
                "Saved project needs review · {}",
                error
                    .as_deref()
                    .unwrap_or("Preview unavailable or project changed")
            )
        }
        self.prepared = Some(player);
        let result = self.finish(req);
        self.prepared = None;
        result?;
        Ok(true)
    }
}
