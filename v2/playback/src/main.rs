#[path = "../../transitions.rs"]
mod transitions;
// BotCut desktop. GPUI owns interaction and a single active job.
mod edit;
mod input;
mod jobs;
mod preferences;
mod timeline;
mod view;
mod workflow;
use anyhow::{Context as _, Result, ensure};
use gpui::{prelude::*, *};
use jobs::{Job, Request};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};
use timeline::{Control, Timeline};

fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn txt(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.)
}
fn version(v: &Value) -> u64 {
    v["cut_id"].as_u64().unwrap_or(1)
}
fn duration(v: &Value) -> f64 {
    list(&v["timeline"])
        .last()
        .map_or(0., |s| num(&s["timeline_end"]))
}
fn clock(t: f64) -> String {
    let n = (t * 10.).round() as u64;
    format!("{}:{:02}.{}", n / 600, n / 10 % 60, n % 10)
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Panel {
    Moments,
    Transcript,
    Brief,
    Versions,
    Settings,
    Details,
    Keys,
    Export,
}
#[derive(Clone, Copy, Debug)]
enum Prompt {
    Open,
    Save,
    Terms,
    Preset,
    Campaign(bool),
    Replace(usize),
    Music,
    Broll,
    Project,
    Correct(usize, usize),
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum InlinePrompt {
    Correct(usize, usize),
    Terms,
    Preset,
}
#[derive(Clone, Copy, Debug)]
enum Intent {
    Close,
    Advanced,
    Feedback(bool),
    ApplyStyle(Option<usize>),
    Forget(Option<usize>),
    FinishOptions,
    Ask,
    Custom,
    Confirm,
    Back,
    Reopen,
    ChangeWorker,
    Reimport,
    LocalOnly,
    Panel(Panel),
    Play,
    Mute,
    Focus,
    Guides,
    Caption,
    Cancel,
    Retry,
    Dismiss,
    Recover,
    Optimize,
    Show(bool),
    Prompt(Prompt),
    ClearMusic,
    InlineSubmit,
    InlineCancel,
    TrimEdge(usize, bool, i32),
    MaskMode,
    ClearMasks(usize),
    DefaultRanker(&'static str),
    OpenRecent(usize),
    OpenDraft(usize),
    RefreshDrafts,
    Moment(usize),
    Line(usize),
    LoopOff,
    Select(&'static str, &'static str),
    Switch(u64),
    Create,
    Edit(&'static str, usize),
    Word(usize, usize),
    Undo(bool),
    Stt(bool),
    Burn,
    Reviewed,
}
struct Studio {
    preferences: Value,
    focus: Option<FocusHandle>,
    file: PathBuf,
    p: Value,
    rev: String,
    draft: Value,
    drafts: std::collections::HashMap<u64, Value>,
    fields: [input::Field; 7],
    field: Option<usize>,
    inputs: Vec<FocusHandle>,
    inline_prompt: Option<InlinePrompt>,
    scrub_bounds: Bounds<Pixels>,
    video_bounds: Bounds<Pixels>,
    hover_time: Option<f64>,
    mask_draw: bool,
    mask_drag: Option<([f32; 2], [f32; 2])>,
    draft_items: Vec<preferences::DraftEntry>,
    custom: bool,
    advanced: bool,
    finishing: bool,
    asking: bool,
    confirm: Option<workflow::Confirm>,
    returning: bool,
    route: Option<mpsc::Receiver<String>>,
    sw_mode: String,
    reopen: bool,
    scrub: bool,
    last_seek: Instant,
    prepared: Option<Timeline>,
    preparing: Option<(Request, Timeline, String, Instant)>,
    player: Option<Timeline>,
    frame: Option<Arc<RenderImage>>,
    expired: Option<Arc<RenderImage>>,
    viewport: Size<Pixels>,
    time: f64,
    playing: bool,
    muted: bool,
    mode: u8,
    panel: Panel,
    caption: bool,
    guides: u8,
    burn: bool,
    reviewed: bool,
    superwhisper: bool,
    selected: Option<usize>,
    line: Option<usize>,
    drawer: bool,
    compare: Option<u64>,
    job: Option<Job>,
    retry: Option<Request>,
    message: String,
    failed: bool,
    output: Option<PathBuf>,
    output_is_dir: bool,
    valid_thumbs: std::collections::HashMap<String, PathBuf>,
    fast_edit: Option<(String, bool, mpsc::Receiver<Result<(Vec<u8>, String)>>)>,
    repair: Option<PathBuf>,
    undo: Vec<Value>,
    redo: Vec<Value>,
    dialog: Option<mpsc::Receiver<(Prompt, Result<String>)>>,
    silent: bool,
    timing: bool,
    action_at: Option<Instant>,
    seek_at: Option<(Instant, f64)>,
    presented: Option<Instant>,
    last: Instant,
    started: Instant,
}
impl Studio {
    fn new(focus: Option<FocusHandle>, silent: bool) -> Self {
        Self {
            preferences: preferences::read(),
            focus,
            file: PathBuf::new(),
            p: Value::Null,
            rev: String::new(),
            draft: json!({}),
            drafts: Default::default(),
            fields: Default::default(),
            field: None,
            inputs: vec![],
            inline_prompt: None,
            scrub_bounds: Bounds::default(),
            video_bounds: Bounds::default(),
            hover_time: None,
            mask_draw: false,
            mask_drag: None,
            draft_items: preferences::scan_drafts(),
            custom: false,
            advanced: false,
            finishing: false,
            asking: false,
            confirm: None,
            returning: false,
            route: None,
            sw_mode: String::new(),
            reopen: false,
            scrub: false,
            last_seek: Instant::now(),
            prepared: None,
            preparing: None,
            player: None,
            frame: None,
            expired: None,
            viewport: Default::default(),
            time: 0.,
            playing: false,
            muted: false,
            mode: 0,
            panel: Panel::Moments,
            caption: true,
            guides: 0,
            burn: false,
            reviewed: false,
            superwhisper: false,
            selected: None,
            line: None,
            drawer: false,
            compare: None,
            job: None,
            retry: None,
            message: "Ready to import".into(),
            failed: false,
            output: None,
            output_is_dir: false,
            valid_thumbs: Default::default(),
            fast_edit: None,
            repair: None,
            undo: vec![],
            redo: vec![],
            dialog: None,
            silent,
            timing: std::env::var_os("BOTCUT_TIMINGS").is_some(),
            action_at: None,
            seek_at: None,
            presented: None,
            last: Instant::now(),
            started: Instant::now(),
        }
    }
    fn send(&self, c: Control) {
        if let Some(p) = &self.player {
            p.send(c)
        }
    }
    fn seek(&mut self, t: f64) {
        self.selected = None;
        self.send(Control::Loop(None));
        let target = t.clamp(0., duration(&self.p));
        if self.timing {
            self.seek_at = Some((Instant::now(), target))
        }
        self.send(Control::Seek(target))
    }
    fn report(&mut self, result: Result<()>) {
        if let Err(e) = result {
            self.failed = true;
            self.message = format!("{e:#}")
        }
    }
    fn act(&mut self, a: Intent, cx: &mut Context<Self>) {
        if self.timing {
            self.action_at = Some(Instant::now())
        }
        self.field = None;
        let r = self.handle(a);
        self.report(r);
        cx.notify()
    }
    fn tick(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let mut dirty = false;
        if let Some((kind, result)) = self.dialog.as_ref().and_then(|r| r.try_recv().ok()) {
            self.dialog = None;
            let r = result.and_then(|s| self.answer(kind, s));
            self.report(r);
            dirty = true;
        }
        if let Some(done) = self
            .fast_edit
            .as_ref()
            .and_then(|(_, _, rx)| rx.try_recv().ok())
        {
            let (title, is_switch, _) = self.fast_edit.take().unwrap();
            let r = self.finish_fast_edit(title, is_switch, done);
            self.report(r);
            dirty = true;
        }
        if let Some(result) = self.job.as_mut().and_then(Job::poll) {
            let job = self.job.take().unwrap();
            if job.cancel {
                self.message = "Canceled · Last saved cut unchanged".into();
                if !job.request.args.iter().any(|a| a == "superwhisper") {
                    self.retry = Some(job.request.clone())
                }
            } else if let Err(e) = result {
                self.job_failed(&job, e)
            } else {
                let r = self.prepare_saved(job.request.clone());
                if r.is_ok()
                    && let Some(ref audit) = job.audit
                {
                    self.message.push_str(&format!(" · {audit}"));
                }
                self.report(r)
            }
            dirty = true;
        }
        if let Some(route) = self.route.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.route = None;
            self.sw_mode = route;
            dirty = true;
        }
        match self.poll_preview() {
            Ok(false) => {}
            Ok(true) => dirty = true,
            Err(e) => {
                self.report(Err(e));
                dirty = true;
            }
        }
        if self.busy() && self.last.elapsed() >= Duration::from_millis(250) {
            self.last = Instant::now();
            dirty = true;
        }
        if let Some(old) = self.expired.take() {
            let _ = w.drop_image(old);
        }
        if let Some(player) = &self.player {
            let mut d = player.display.lock().unwrap();
            if let Some(e) = d.error.take() {
                self.failed = true;
                self.message = e;
                dirty = true;
            }
            if d.playing != self.playing || (d.time - self.time).abs() > 0.015 || d.frame.is_some()
            {
                self.playing = d.playing;
                self.time = d.time;
                dirty = true;
            }
            if let Some(f) = d.frame.take() {
                if let Some((start, t)) = self.seek_at
                    && (d.time - t).abs() < 0.04
                {
                    self.presented = Some(start);
                    self.seek_at = None
                }
                let img = Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(
                    f.image
                )]));
                if let Some(old) = self.frame.replace(img) {
                    let _ = w.drop_image(old);
                }
                dirty = true;
            }
        }
        if dirty {
            cx.notify();
        }
        if self.silent && self.started.elapsed() > Duration::from_secs(5) {
            eprintln!(
                "GPUI frame received: {}, {}",
                self.frame.is_some(),
                self.message
            );
            w.remove_window()
        }
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if self.input_key(e, w, cx) {
            return;
        }
        if self.confirm.is_some() {
            if e.keystroke.key == "escape" {
                self.act(Intent::Back, cx)
            }
            return;
        }
        use Intent::*;
        let a = match (
            e.keystroke.modifiers.control,
            e.keystroke.modifiers.shift,
            e.keystroke.key.as_str(),
        ) {
            (true, _, "o") => Prompt(crate::Prompt::Open),
            (true, _, "k") | (_, _, "?" | "/") => Panel(crate::Panel::Keys),
            (true, true, "z") | (true, _, "y") => Undo(true),
            (true, false, "z") => Undo(false),
            (true, _, "e") => Panel(crate::Panel::Export),
            (_, _, "space" | "k") => Play,
            (_, _, "m") => Mute,
            (_, _, "f") => Focus,
            (_, _, "j") => Guides,
            (_, _, "c") => Caption,
            (_, _, "x") => MaskMode,
            (_, _, "v") => {
                if let Some(id) = self.compare {
                    Switch(id)
                } else {
                    return;
                }
            }
            (_, _, "p") => {
                if let Some(i) = self.selected {
                    Edit("pin", i)
                } else {
                    return;
                }
            }
            (_, _, "delete" | "backspace") => {
                if let Some(i) = self.selected {
                    Edit("cut", i)
                } else {
                    return;
                }
            }
            (_, _, "escape") => {
                self.mode = 0;
                self.panel = crate::Panel::Moments;
                LoopOff
            }
            (_, shift, "left" | "right") => {
                let step = if shift { 0.1 } else { 2.0 };
                self.seek(self.time + if e.keystroke.key == "left" { -step } else { step });
                return;
            }
            (_, _, "," | ".") => {
                self.seek(self.time + if e.keystroke.key == "," { -0.1 } else { 0.1 });
                return;
            }
            (_, _, "h" | "l") => {
                self.seek(self.time + if e.keystroke.key == "h" { -5.0 } else { 5.0 });
                return;
            }
            _ => return,
        };
        self.act(a, cx)
    }
}
fn main() -> Result<()> {
    gstreamer::init()?;
    let mut args = std::env::args()
        .skip(1)
        .filter(|s| s != "--")
        .collect::<Vec<_>>();
    if args.iter().any(|s| s == "--check") {
        let file = args
            .iter()
            .find(|s| s.ends_with(".json"))
            .context("Provide an edit project")?;
        return timeline::check(&serde_json::from_slice(&std::fs::read(file)?)?);
    }
    let smoke = args.iter().any(|s| s == "--smoke");
    args.retain(|s| s != "--smoke");
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            cx.open_window(
                WindowOptions {
                    app_id: Some("botcut".into()),
                    titlebar: Some(TitlebarOptions {
                        title: Some("BotCut".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                move |window, cx| {
                    cx.new(move |cx| {
                        let focus = cx.focus_handle();
                        window.focus(&focus, cx);
                        let mut v = Studio::new(Some(focus), smoke);
                        v.inputs = (0..7).map(|_| cx.focus_handle().tab_stop(true)).collect();
                        if !args.is_empty() {
                            let r = v.open(args.into_iter().map(PathBuf::from).collect());
                            v.report(r)
                        }
                        if smoke {
                            v.drawer = true;
                            v.send(Control::Play(true));
                        }
                        cx.spawn_in(window, async move |this, cx| {
                            loop {
                                let playing = this
                                    .read_with(cx, |v: &Studio, _| v.playing)
                                    .unwrap_or(false);
                                cx.background_executor()
                                    .timer(Duration::from_millis(if playing { 8 } else { 15 }))
                                    .await;
                                if this
                                    .update_in(cx, |v: &mut Studio, w, cx| v.tick(w, cx))
                                    .is_err()
                                {
                                    break;
                                }
                            }
                        })
                        .detach();
                        v
                    })
                },
            )
            .expect("Open BotCut window");
        });
    Ok(())
}
