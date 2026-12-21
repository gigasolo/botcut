//! One child group and private event channel per job. Only the UI thread
//! may acknowledge publication. No asynchronous callback mutates the edit.
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver},
    time::Instant,
};

pub fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
pub fn engine() -> PathBuf {
    if let Some(p) = std::env::var_os("BOTCUT_ENGINE") {
        return p.into();
    }
    let exe = std::env::current_exe().unwrap();
    let next = exe.with_file_name("botcut-engine");
    if next.is_file() {
        return next;
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../engine/target/release/botcut-engine")
}
#[derive(Clone)]
pub struct Request {
    pub args: Vec<String>,
    pub project: PathBuf,
    pub title: String,
    pub output: Option<PathBuf>,
    pub edit: Option<Value>,
}
// Studio requests put the trusted operation and revision before user text.
fn hosted(args: &[String]) -> bool {
    if args.first().is_some_and(|s| s == "ingest") {
        // open_checked() places --ranker <val> immediately before --out <project>
        return args.len() >= 4
            && args[args.len() - 4] == "--ranker"
            && args[args.len() - 3] == "vision"
            && args[args.len() - 2] == "--out";
    }
    args.first().is_some_and(|s| s == "direct")
        && (args.get(4).is_some_and(|s| s == "--ask") && args.get(5).is_some_and(|s| s == "grok")
            || args.get(4).is_some_and(|s| s != "--ask")
                && (args
                    .windows(2)
                    .any(|w| w[0] == "--ranker" && w[1] == "vision")
                    || args
                        .iter()
                        .rev()
                        .nth(2)
                        .is_some_and(|s| s == "--review-timing")
                        && args.iter().rev().nth(1).is_some_and(|s| s == "--seconds")))
}
#[test]
fn explicit_hosted_only() {
    let check = |s: &str| hosted(&s.split_whitespace().map(str::to_owned).collect::<Vec<_>>());
    assert!(check("direct file --revision rev --ask grok request"));
    assert!(check(
        "direct file --revision rev --new-cut --ranker vision --seconds 30"
    ));
    assert!(check(
        "direct file --revision rev --new-cut --review-timing --seconds 90"
    ));
    assert!(check(
        "ingest clip.mp4 --mode demo --stt auto --ranker vision --out proj.edl.json"
    ));
    assert!(!check(
        "ingest clip.mp4 --mode demo --stt auto --ranker local --out proj.edl.json"
    ));
    assert!(!check(
        "ingest --ranker vision --mode demo --out proj.edl.json"
    ));
    assert!(!check(
        "direct file --revision rev --ask huey --review-timing"
    ));
    assert!(!check("campaign file --revision rev --ask grok request"));
}
impl Request {
    fn revision(&self) -> Option<&str> {
        if self.args.get(2).map(String::as_str) == Some("--revision") {
            return self.args.get(3).map(String::as_str);
        }
        None
    }
    pub fn journal(&self) -> PathBuf {
        self.project.with_added_extension("pending")
    }
    pub fn start(&self) -> Result<Job> {
        self.start_with(&engine(), None)
    }
    pub fn start_for(&self, route: &str) -> Result<Job> {
        self.start_with(&engine(), Some(route))
    }
    fn start_with(&self, program: &Path, route: Option<&str>) -> Result<Job> {
        let id = format!(
            "{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        );
        let dir = self.project.parent().context("Choose a project folder")?;
        fs::create_dir_all(dir)?;
        let mut args = self.args.clone();
        let mut editfile = None;
        if let Some(edit) = &self.edit {
            let mut file = tempfile::NamedTempFile::new()?;
            serde_json::to_writer(&mut file, edit)?;
            args.extend([
                "--edits".into(),
                file.path().display().to_string(),
                "--rebuild-only".into(),
            ]);
            editfile = Some(file);
        }
        let stage = tempfile::Builder::new()
            .prefix(".botcut-")
            .tempdir_in(self.output.as_deref().and_then(Path::parent).unwrap_or(dir))?;
        // Journal records intent, never executable arguments from a project.
        let mut log = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer(
            &mut log,
            &json!({"job":id,"operation":self.title,"revision":self.revision()}),
        )?;
        log.persist_noclobber(self.journal()).map_err(|_| {
            anyhow::anyhow!(
                "Another job is active or was interrupted. Reopen the project to recover."
            )
        })?;
        let mut command = Command::new(program);
        if !hosted(&args) {
            command.env_remove("XAI_API_KEY");
        }
        let child = command
            .args(&args)
            .env("BOTCUT_SW_ROUTE", route.unwrap_or(""))
            .env("BOTCUT_STAGE", stage.path())
            .env("BOTCUT_JOB", &id)
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn();
        let mut child = child.inspect_err(|_| {
            let _ = fs::remove_file(self.journal());
        })?;
        let (tx, rx) = mpsc::channel();
        let output = child.stdout.take().unwrap();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if let Ok(e) = serde_json::from_str::<Value>(&line) {
                    if e["job"] == id && tx.send(e).is_err() {
                        break;
                    }
                }
            }
        });
        Ok(Job {
            child,
            rx,
            request: self.clone(),
            started: Instant::now(),
            stage: "Starting…".into(),
            progress: None,
            commit: false,
            receipt: None,
            audit: None,
            variant: String::new(),
            units: "",
            cancel: false,
            finished: false,
            closed: false,
            error: None,
            complete: false,
            _edit: editfile,
            _stage: stage,
            advanced: Instant::now(),
        })
    }
}
pub struct Job {
    child: Child,
    rx: Receiver<Value>,
    pub request: Request,
    pub started: Instant,
    pub stage: String,
    pub progress: Option<(u64, u64)>,
    pub commit: bool,
    receipt: Option<String>,
    pub audit: Option<String>,
    pub variant: String,
    pub units: &'static str,
    pub cancel: bool,
    finished: bool,
    closed: bool,
    error: Option<String>,
    complete: bool,
    _stage: tempfile::TempDir,
    pub advanced: Instant,
    _edit: Option<tempfile::NamedTempFile>,
}
impl Job {
    pub fn stop(&mut self) {
        if self.commit || self.finished || self.cancel {
            return;
        }
        self.cancel = true;
        self.stage = "Canceling…".into();
        // Negative PGID addresses the isolated engine and its media workers.
        unsafe {
            libc::kill(-(self.child.id() as i32), libc::SIGKILL);
        }
    }
    pub fn poll(&mut self) -> Option<Result<()>> {
        loop {
            let e = match self.rx.try_recv() {
                Ok(v) => v,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(_) => {
                    self.closed = true;
                    break;
                }
            };
            if self.cancel {
                continue;
            }
            self.advanced = Instant::now();
            self.stage = e["label"].as_str().unwrap_or("Working").to_owned();
            self.progress = e["total"]
                .as_u64()
                .filter(|n| *n > 0)
                .map(|n| (e["done"].as_u64().unwrap_or(0), n));
            self.units = match e["phase"].as_str() {
                Some("audio_report") => {
                    if self.request.args[0] != "campaign"
                        || self.stage.starts_with("Check")
                        || self.stage.starts_with("Silent")
                    {
                        self.audit = Some(self.stage.clone());
                    }
                    ""
                }
                Some("render" | "analysis") => "frames",
                Some("variant") => {
                    self.variant = format!("{} / {} · {}", e["done"], e["total"], self.stage);
                    "videos"
                }
                Some("joins") => "joins",
                Some("scan") => "samples",
                Some("probe") => "files",
                _ => "units",
            };
            match e["phase"].as_str() {
                Some("publishing") => {
                    // The child still holds the project lock. Disarm cancellation before granting permission.
                    let fresh = self.request.revision().is_none_or(|expected| {
                        fs::read(&self.request.project)
                            .is_ok_and(|bytes| digest(&bytes) == expected)
                    });
                    if let Some(mut pipe) = self.child.stdin.take() {
                        if !fresh {
                            self.error = Some("Project changed. Reopen the saved version.".into())
                        } else {
                            self.commit = true;
                            if pipe.write_all(b"authorize\n").is_err() {
                                self.error =
                                    Some("Could not authorize save. Reopen the project.".into())
                            }
                        }
                    }
                }
                Some("stored") if self.commit => {
                    self.receipt = Some(self.stage.clone());
                    self.stage = "Verifying saved cut".into();
                }
                Some("failed") if self.error.is_none() => self.error = Some(self.stage.clone()),
                Some("complete") => self.complete = true,
                _ => {}
            }
        }
        if !self.closed {
            return None;
        }
        let status = match self.child.try_wait() {
            Ok(Some(s)) => s,
            Ok(None) => return None,
            Err(e) => return Some(Err(e.into())),
        };
        self.finished = true;
        let _ = fs::remove_file(self.request.journal());
        Some((|| {
            ensure!(!self.cancel, "Canceled");
            if let Some(error) = self.error.take() {
                anyhow::bail!("{error}")
            }
            ensure!(
                status.success() && self.complete && self.commit,
                "Engine stopped before confirming the save"
            );
            if let Some(out) = &self.request.output {
                ensure!(
                    if self.request.args[0] == "campaign" {
                        out.join("campaign.txt").is_file()
                    } else {
                        out.is_file()
                    },
                    "Export missing"
                )
            } else {
                let expected = self
                    .receipt
                    .as_deref()
                    .or_else(|| {
                        if self.request.args[0] == "optimize" {
                            self.request.revision()
                        } else {
                            None
                        }
                    })
                    .context("Missing save receipt. Reopen the project.")?;
                ensure!(
                    digest(&fs::read(&self.request.project)?) == expected,
                    "Project changed after saving. Reopen before continuing."
                );
            }
            Ok(())
        })())
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        if !self.finished {
            self.stop();
            let _ = self.child.wait();
            let _ = fs::remove_file(self.request.journal());
        }
    }
}
pub fn recover(path: &Path) -> Result<Option<String>> {
    let journal = path.with_added_extension("pending");
    if !journal.is_file() {
        return Ok(None);
    }
    let log: Value = serde_json::from_slice(&fs::read(&journal)?)?;
    let pid = log["job"]
        .as_str()
        .and_then(|s| s.split('-').next()?.parse::<u32>().ok())
        .context("Invalid job marker")?;
    if PathBuf::from(format!("/proc/{pid}")).exists() {
        return Ok(Some("A job is already running in another window".into()));
    }
    fs::remove_file(journal)?;
    Ok(Some(format!(
        "{} was interrupted. Check the last saved cut before retrying.",
        log["operation"].as_str().unwrap_or("Processing")
    )))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interrupted_marker_is_consumed_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cut.edl.json");
        fs::write(
            path.with_added_extension("pending"),
            r#"{"job":"99999999-12","operation":"Export"}"#,
        )
        .unwrap();
        assert!(recover(&path).unwrap().unwrap().contains("interrupted"));
        assert!(recover(&path).unwrap().is_none());
    }
    // Fake the engine over actual pipes. A late event is deliberately tagged with a different job.
    fn fake(dir: &Path, pause: u32) -> Request {
        let project = dir.join("cut.edl.json");
        fs::write(&project, "original").unwrap();
        let script = dir.join("engine.sh");
        fs::write(
            &script,
            r#"printf '{"job":"late","phase":"publishing","label":"Ignore"}\n'
printf '{"job":"%s","phase":"working","label":"Selecting"}\n' "$BOTCUT_JOB"
sleep "$4"
printf '{"job":"%s","phase":"publishing","label":"Saving"}\n' "$BOTCUT_JOB"
read -r answer || exit 2
test "$answer" = authorize || exit 3
printf '{"job":"%s","phase":"stored","label":"wrong"}\n' "$BOTCUT_JOB"
printf '{"job":"%s","phase":"complete","label":"Done"}\n' "$BOTCUT_JOB"
"#,
        )
        .unwrap();
        Request {
            args: vec![
                script.display().to_string(),
                project.display().to_string(),
                "--revision".into(),
                digest(b"original"),
                pause.to_string(),
            ],
            project,
            title: "Testing".into(),
            output: None,
            edit: None,
        }
    }
    fn wait(job: &mut Job) -> String {
        let start = Instant::now();
        loop {
            if let Some(r) = job.poll() {
                return r.unwrap_err().to_string();
            }
            assert!(start.elapsed().as_secs() < 70);
            std::thread::sleep(std::time::Duration::from_millis(20))
        }
    }
    #[test]
    fn stale_project_and_bad_receipts() {
        let dir = tempfile::tempdir().unwrap();
        let r = fake(dir.path(), 0);
        let mut job = r.start_with(Path::new("/bin/sh"), None).unwrap();
        fs::write(&r.project, "other").unwrap();
        assert!(wait(&mut job).contains("Project changed"));
        assert!(!job.commit);
        fs::write(&r.project, "original").unwrap();
        let mut job = r.start_with(Path::new("/bin/sh"), None).unwrap();
        assert!(wait(&mut job).contains("changed after saving"));
        assert!(job.commit);
    }
    #[test]
    fn cancellation_is_disarmed_before_authorization() {
        let dir = tempfile::tempdir().unwrap();
        let r = fake(dir.path(), 0);
        let script = dir.path().join("engine.sh");
        let code = fs::read_to_string(&script)
            .unwrap()
            .replace("wrong", &digest(b"original"));
        fs::write(script, code).unwrap();
        let mut job = r.start_with(Path::new("/bin/sh"), None).unwrap();
        let start = Instant::now();
        loop {
            let result = job.poll();
            if job.commit {
                job.stop();
                assert!(!job.cancel);
            }
            if let Some(r) = result {
                r.unwrap();
                assert!(job.commit);
                break;
            }
            assert!(start.elapsed().as_secs() < 5);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
    #[test]
    #[ignore = "one-minute silent worker"]
    fn long_wait() {
        let dir = tempfile::tempdir().unwrap();
        let mut job = fake(dir.path(), 60)
            .start_with(Path::new("/bin/sh"), None)
            .unwrap();
        let mut waiting = false;
        while job.started.elapsed().as_secs() < 59 {
            assert!(job.poll().is_none());
            assert!(!job.commit);
            waiting |= job.stage == "Selecting" && job.advanced.elapsed().as_secs() >= 15;
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(waiting);
        assert!(wait(&mut job).contains("changed after saving"));
    }
    #[test]
    fn cancel_before_save() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("a.edl.json");
        let request = Request {
            args: vec![
                "ingest".into(),
                "missing.mp4".into(),
                "--out".into(),
                project.display().to_string(),
            ],
            project: project.clone(),
            title: "Import".into(),
            output: None,
            edit: None,
        };
        let mut job = request.start().unwrap();
        assert!(request.start().is_err());
        job.stop();
        for _ in 0..200 {
            if let Some(r) = job.poll() {
                assert!(r.is_err());
                assert!(!project.exists() && !request.journal().exists());
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("cancel timed out")
    }
}
