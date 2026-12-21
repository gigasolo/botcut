//! Pull source video against the mastered WAV clock. Each decoder has a
//! bounded queue. Preparing the following shot never blocks the audio clock.
use anyhow::{Context, Result, ensure};
use gstreamer::{self as gst, ClockTime, State, prelude::*};
use gstreamer_app::AppSink;
use serde_json::Value;
use std::{
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
#[derive(Clone)]
struct Shot {
    path: String,
    source_width: u32,
    start: u64,
    end: u64,
    source: u64,
    crop: [i32; 4],
    masks: Vec<[u32; 4]>,
    fade: bool,
    black: bool,
    hold: Option<std::path::PathBuf>,
}
fn ns(v: &Value) -> u64 {
    (v.as_f64().unwrap_or_default() * 1e9).round() as u64
}
fn shots(p: &Value) -> Result<Vec<Shot>> {
    let clips = p["clips"].as_array().context("Missing sources")?;
    let mut out = vec![];
    for s in p["timeline"].as_array().context("Missing timeline")? {
        let c = clips
            .iter()
            .find(|c| c["id"] == s["video_clip_id"])
            .context("Unknown video source")?;
        let mut path = c["path"].as_str().context("Missing file")?.to_owned();
        ensure!(Path::new(&path).is_file(), "Source missing · {path}");
        let src_w = c["width"].as_f64().unwrap_or(960.).max(1.);
        let source_width = (src_w.round() as u32).max(2);
        let mut scale = 1.;
        if let Some(key) = p["story"]["sources"][c["id"].to_string()]
            .as_str()
            .filter(|k| k.len() == 64 && k.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            if let Some(dir) = p["preview_audio"]
                .as_str()
                .and_then(|s| Path::new(s).parent())
            {
                let proxy = dir.join(format!("proxy-hd-{key}.mp4"));
                if proxy.is_file() {
                    path = proxy.display().to_string();
                    scale = src_w.min(1920.) / src_w;
                }
            }
        }
        let inv = 1. - 1. / s["zoom"].as_f64().unwrap_or(1.).clamp(1., 3.);
        let mut crop = [0; 4];
        for (i, (dim, eye)) in [("width", "eye_x"), ("height", "eye_y")].iter().enumerate() {
            let n = c[*dim].as_f64().unwrap_or_default() * inv * scale;
            let point = s[*eye]
                .as_f64()
                .unwrap_or(0.5)
                .clamp(0.15, if i == 0 { 0.85 } else { 0.7 });
            crop[i * 2] = (n * point) as i32;
            crop[i * 2 + 1] = n.round() as i32 - crop[i * 2];
        }
        let screen = &p["story"]["screen"];
        let masks = if screen["redact"] == true {
            let scan = &screen["scans"][s["id"].to_string()];
            ensure!(
                scan["source"].is_string()
                    && scan["source"] == p["story"]["sources"][c["id"].to_string()]
                    && scan["start"].as_i64()
                        == Some((ns(&s["video_start"]) as f64 / 1e6).round() as i64)
                    && scan["end"].as_i64()
                        == Some((ns(&s["video_end"]) as f64 / 1e6).round() as i64)
                    && crop == [0; 4],
                "Stale screen scan. Rebuild this cut."
            );
            let boxes: Vec<[u32; 4]> = serde_json::from_value(scan["boxes"].clone())?;
            ensure!(
                boxes.len() <= 128
                    && boxes
                        .iter()
                        .all(|&[x, y, r, b]| x < r && y < b && r <= 10000 && b <= 10000),
                "Invalid mask geometry"
            );
            boxes
        } else {
            vec![]
        };
        let mut hold = None;
        if screen["dissolve"] == true && !out.is_empty() {
            let prev: &Shot = out.last().unwrap();
            if crate::transitions::eligible(
                (prev.end - prev.start) / 1_000_000,
                ns(&s["video_end"]).saturating_sub(ns(&s["video_start"])) / 1_000_000,
            ) {
                let name = screen["holds"][s["id"].to_string()]
                    .as_str()
                    .context("Missing dissolve")?;
                ensure!(
                    name.starts_with("join-")
                        && name.ends_with(".jpg")
                        && name.len() == 73
                        && name.as_bytes()[5..69].iter().all(u8::is_ascii_hexdigit),
                    "Invalid dissolve"
                );
                hold = Some(
                    Path::new(p["preview_audio"].as_str().context("Missing preview")?)
                        .parent()
                        .context("Missing cache")?
                        .join(name),
                );
            }
        }
        out.push(Shot {
            hold,
            black: screen["black"] == true
                && ns(&s["video_end"]).saturating_sub(ns(&s["video_start"])) >= 500_000_000,
            masks,
            fade: screen["fade"] == true
                && !out.is_empty()
                && ns(&s["video_end"]).saturating_sub(ns(&s["video_start"])) >= 1_000_000_000,
            path,
            source_width,
            start: ns(&s["timeline_start"]),
            end: ns(&s["timeline_end"]),
            source: ns(&s["video_start"]),
            crop,
        });
    }
    ensure!(!out.is_empty(), "Restore a line to play this cut");
    Ok(out)
}
struct Pipeline(gst::Element);
impl Drop for Pipeline {
    fn drop(&mut self) {
        let _ = self.0.set_state(State::Null);
    }
}
fn playbin(path: &str, flags: &str) -> Result<Pipeline> {
    let uri = gst::glib::filename_to_uri(std::fs::canonicalize(path)?, None)?;
    Ok(Pipeline(
        gst::ElementFactory::make("playbin")
            .property("uri", uri.as_str())
            .property_from_str("flags", flags)
            .build()?,
    ))
}
fn seek(p: &Pipeline, t: u64) -> Result<()> {
    p.0.seek_simple(
        gst::SeekFlags::FLUSH | gst::SeekFlags::ACCURATE,
        ClockTime::from_nseconds(t),
    )?;
    Ok(())
}
struct Decoder {
    first: bool,
    pipe: Pipeline,
    sink: AppSink,
    next: Option<gst::Sample>,
    shot: Shot,
    still: Option<(std::path::PathBuf, image::RgbaImage)>,
}
impl Decoder {
    fn open(s: &Shot, t: u64) -> Result<Self> {
        let pipe = playbin(&s.path, "video")?;
        pipe.0
            .set_property("audio-sink", gst::ElementFactory::make("fakesink").build()?);
        let target_w = ((s.source_width.min(1920) & !1).max(2)) as i32;
        let scale_el = gst::ElementFactory::make("videoscale")
            .property_from_str("method", "lanczos")
            .property("n-threads", 2u32)
            .build()?;
        let convert = gst::ElementFactory::make("videoconvert").build()?;
        let sink = AppSink::builder()
            .caps(
                &gst::Caps::builder("video/x-raw")
                    .field("format", "BGRA")
                    .field("width", target_w)
                    .field("pixel-aspect-ratio", gst::Fraction::new(1, 1))
                    .build(),
            )
            .max_buffers(3)
            .drop(false)
            .sync(false)
            .build();
        let bin = gst::Bin::new();
        bin.add_many([&scale_el, &convert, sink.upcast_ref()])?;
        gst::Element::link_many([&scale_el, &convert, sink.upcast_ref()])?;
        let sink_pad = scale_el
            .static_pad("sink")
            .context("Missing videoscale sink pad")?;
        let ghost = gst::GhostPad::with_target(&sink_pad)?;
        bin.add_pad(&ghost)?;
        pipe.0.set_property("video-sink", &bin);
        if s.crop != [0; 4] {
            let [left, right, top, bottom] = s.crop;
            let crop = gst::ElementFactory::make("videocrop")
                .property("left", left)
                .property("right", right)
                .property("top", top)
                .property("bottom", bottom)
                .build()?;
            pipe.0.set_property("video-filter", crop);
        }
        pipe.0.set_state(State::Paused)?;
        sink.try_pull_preroll(ClockTime::from_seconds(10))
            .context("Cannot decode video. Check GStreamer codecs.")?;
        let mut d = Self {
            first: true,
            pipe,
            sink,
            next: None,
            shot: s.clone(),
            still: None,
        };
        d.jump(s, t)?;
        Ok(d)
    }
    fn jump(&mut self, s: &Shot, t: u64) -> Result<()> {
        self.first = true;
        self.shot = s.clone();
        if self.still.as_ref().map(|(p, _)| p) != s.hold.as_ref() {
            self.still = None;
        }
        seek(&self.pipe, s.source + t.saturating_sub(s.start))?;
        self.pipe.0.set_state(State::Playing)?;
        let sample = self
            .sink
            .try_pull_sample(ClockTime::from_seconds(6))
            .context("Video seek timed out")?;
        // Standby decoders prepare the still off the playback thread.
        if let Some(path) = s
            .hold
            .as_ref()
            .filter(|_| t.saturating_sub(s.start) < crate::transitions::DISSOLVE_MS * 1_000_000)
        {
            let fmt = sample
                .caps()
                .and_then(|caps| caps.structure(0))
                .context("Missing video format")?;
            let w = fmt.get::<i32>("width")? as u32;
            let h = fmt.get::<i32>("height")? as u32;
            let cached = self
                .still
                .as_ref()
                .is_some_and(|(p, img)| p == path && img.width() == w && img.height() == h);
            if !cached {
                let mut still = image::open(path)?
                    .resize_exact(w, h, image::imageops::FilterType::Triangle)
                    .into_rgba8();
                for p in still.pixels_mut() {
                    p.0.swap(0, 2)
                }
                self.still = Some((path.clone(), still));
            }
        }
        self.next = Some(sample);
        Ok(())
    }
    fn frame(&mut self, t: u64) -> Result<Option<Frame>> {
        let target = self.shot.source + t.saturating_sub(self.shot.start);
        let mut found = None;
        for _ in 0..12 {
            let Some(sample) = self
                .next
                .take()
                .or_else(|| self.sink.try_pull_sample(ClockTime::ZERO))
            else {
                break;
            };
            let pts = sample
                .buffer()
                .and_then(|b| b.pts())
                .context("Missing frame timestamp")?;
            let stamp = sample
                .segment()
                .and_then(|s| s.downcast_ref::<ClockTime>())
                .and_then(|seg| seg.to_stream_time(pts))
                .context("Missing stream position")?
                .nseconds();
            if stamp > target + 500_000
                && !(found.is_none() && self.first && stamp <= target + 42_000_000)
            {
                self.next = Some(sample);
                break;
            }
            self.first = false;
            found = Some((sample, stamp));
        }
        let Some((sample, stamp)) = found else {
            return Ok(None);
        };
        let fmt = sample
            .caps()
            .and_then(|c| c.structure(0))
            .context("Missing format")?;
        let w = fmt.get::<i32>("width")? as u32;
        let h = fmt.get::<i32>("height")? as u32;
        let bytes = sample.buffer().unwrap().map_readable()?;
        let row_bytes = (w as usize) * 4;
        let expected_len = row_bytes * (h as usize);
        let raw = bytes.as_slice();
        let pixel_buf = if raw.len() == expected_len {
            raw.to_vec()
        } else if h > 0 && raw.len() > expected_len && raw.len() % (h as usize) == 0 {
            let stride = raw.len() / (h as usize);
            let mut packed = Vec::with_capacity(expected_len);
            for y in 0..(h as usize) {
                packed.extend_from_slice(&raw[y * stride..y * stride + row_bytes]);
            }
            packed
        } else {
            anyhow::bail!("Invalid video stride")
        };
        let mut image = image::RgbaImage::from_raw(w, h, pixel_buf)
            .context("Invalid video stride")?;
        for &[x, y, r, b] in &self.shot.masks {
            for row in (y * h / 10000)..(b * h).div_ceil(10000) {
                for col in (x * w / 10000)..(r * w).div_ceil(10000) {
                    image.put_pixel(col, row, image::Rgba([0, 0, 0, 255]))
                }
            }
        }
        let elapsed = stamp.saturating_sub(self.shot.source);
        let duration = crate::transitions::DISSOLVE_MS * 1_000_000;
        if let Some((_, still)) = self.still.as_ref().filter(|_| elapsed < duration) {
            let alpha = (elapsed * 256 / duration) as u32;
            for (a, b) in image.as_mut().iter_mut().zip(still.as_raw()) {
                *a = (((*a as u32) * alpha + (*b as u32) * (256 - alpha)) >> 8) as u8;
            }
        }
        if self.shot.black {
            let t = elapsed.min((self.shot.end - self.shot.start).saturating_sub(elapsed));
            if t < duration {
                let factor = (t * 256 / duration) as u16;
                for px in image.pixels_mut() {
                    for v in &mut px.0[..3] {
                        *v = ((*v as u16 * factor) >> 8) as u8
                    }
                }
            }
        }
        if self.shot.fade {
            let elapsed = stamp.saturating_sub(self.shot.source);
            if elapsed < 120_000_000 {
                let factor = (elapsed * 256 / 120_000_000) as u16;
                for px in image.pixels_mut() {
                    for v in &mut px.0[..3] {
                        *v = ((*v as u16 * factor) >> 8) as u8
                    }
                }
            }
        }
        Ok(Some(Frame { image, stamp }))
    }
}
pub struct Frame {
    pub image: image::RgbaImage,
    stamp: u64,
}
pub enum Control {
    Seek(f64),
    Play(bool),
    Loop(Option<(f64, f64)>),
    Mute(bool),
}
#[derive(Default)]
pub struct Display {
    pub frame: Option<Frame>,
    pub time: f64,
    pub playing: bool,
    pub ready: bool,
    pub error: Option<String>,
}
pub struct Timeline {
    pub display: Arc<Mutex<Display>>,
    tx: mpsc::Sender<Control>,
}
impl Timeline {
    pub fn send(&self, c: Control) {
        let _ = self.tx.send(c);
    }
    pub fn start(p: Value, silent: bool) -> Self {
        let (tx, rx) = mpsc::channel();
        let display = Arc::new(Mutex::new(Display::default()));
        let sink = display.clone();
        thread::spawn(move || {
            if let Err(e) = run(p, silent, rx, &sink) {
                sink.lock().unwrap().error = Some(e.to_string())
            }
        });
        Self { tx, display }
    }
}
fn run(p: Value, silent: bool, rx: mpsc::Receiver<Control>, out: &Mutex<Display>) -> Result<()> {
    let list = shots(&p)?;
    let length = list.last().unwrap().end;
    let audio = playbin(
        p["preview_audio"].as_str().context("Missing audio")?,
        "audio+soft-volume",
    )?;
    if silent {
        audio.0.set_property(
            "audio-sink",
            gst::ElementFactory::make("fakesink")
                .property("sync", true)
                .build()?,
        );
    }
    audio.0.set_state(State::Paused)?;
    audio.0.state(ClockTime::from_seconds(8)).0?;
    let mut dec = Decoder::open(&list[0], 0)?;
    let mut standby: Option<(Arc<AtomicBool>, std::thread::JoinHandle<Result<Decoder>>)> = None;
    let cancel_standby = |slot: &mut Option<(Arc<AtomicBool>, std::thread::JoinHandle<Result<Decoder>>)>| {
        if let Some((flag, _handle)) = slot.take() {
            flag.store(true, Ordering::Relaxed);
        }
    };
    let mut playing = false;
    let mut index = 0;
    let mut t = 0;
    let mut repeat = None;
    let mut new_shot = true;
    loop {
        let mut jump = None;
        loop {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Disconnected) => return Ok(()),
                Err(_) => break,
                Ok(Control::Seek(sec)) => jump = Some((sec * 1e9) as u64),
                Ok(Control::Loop(range)) => repeat = range,
                Ok(Control::Mute(m)) => audio.0.set_property("mute", m),
                Ok(Control::Play(on)) => {
                    if on && t + 20_000_000 >= length {
                        jump = Some(0)
                    }
                    playing = on;
                    audio
                        .0
                        .set_state(if on { State::Playing } else { State::Paused })?;
                }
            }
        }
        if let Some(msg) = audio
            .0
            .bus()
            .unwrap()
            .pop_filtered(&[gst::MessageType::Error, gst::MessageType::Eos])
        {
            if let gst::MessageView::Error(e) = msg.view() {
                anyhow::bail!("Audio · {}", e.error())
            }
            if playing && jump.is_none() {
                t = length
            }
        }
        if playing && t < length {
            t = audio
                .0
                .query_position::<ClockTime>()
                .map(|v| v.nseconds())
                .unwrap_or(t)
        }
        if playing && jump.is_none() {
            if let Some((a, b)) = repeat.filter(|&(_, b)| t as f64 >= b * 1e9) {
                let _ = b;
                jump = Some((a * 1e9) as u64)
            } else if t >= length {
                playing = false;
                audio.0.set_state(State::Paused)?;
                t = length;
            }
        }
        if let Some(pos) = jump {
            audio.0.set_state(State::Paused)?;
            t = pos.min(length.saturating_sub(1_000_000));
            seek(&audio, t)?;
        }
        let i = list.partition_point(|s| s.end <= t).min(list.len() - 1);
        if index != i || jump.is_some() {
            if i == index + 1 && standby.is_some() && jump.is_none() {
                let (_, handle) = standby.take().unwrap();
                dec = handle
                    .join()
                    .map_err(|_| anyhow::anyhow!("Video decoder stopped"))??;
            } else if dec.shot.path == list[i].path && dec.shot.crop == list[i].crop {
                dec.jump(&list[i], t)?;
            } else {
                dec = Decoder::open(&list[i], t)?;
            }
            if index != i {
                cancel_standby(&mut standby);
            }
            new_shot = true;
            index = i;
            if jump.is_some() && playing {
                audio.0.set_state(State::Playing)?;
            }
        }
        let frame = dec.frame(t)?;
        {
            let mut d = out.lock().unwrap();
            if frame.is_some() {
                d.frame = frame;
                d.ready = true;
            }
            d.time = t as f64 / 1e9;
            d.playing = playing;
        }
        if new_shot && index + 1 < list.len() {
            new_shot = false;
            let next_shot = &list[index + 1];
            // Pre-warm a standby decoder when the following shot changes source, crop,
            // or jumps non-contiguously in source time (>50ms) so cuts never stall playback.
            let dec_source_end = dec.shot.source + dec.shot.end.saturating_sub(dec.shot.start);
            let non_contiguous = next_shot.source.abs_diff(dec_source_end) > 50_000_000;
            let needs_standby = next_shot.path != dec.shot.path
                || next_shot.crop != dec.shot.crop
                || non_contiguous;
            if needs_standby && standby.is_none() {
                let s = next_shot.clone();
                let flag = Arc::new(AtomicBool::new(false));
                let cancel = flag.clone();
                standby = Some((
                    flag,
                    thread::spawn(move || {
                        if cancel.load(Ordering::Relaxed) {
                            anyhow::bail!("Canceled standby")
                        }
                        Decoder::open(&s, s.start)
                    }),
                ));
            }
        }
        thread::sleep(Duration::from_millis(if playing { 4 } else { 12 }));
    }
}
pub fn check(p: &Value) -> Result<()> {
    let list = shots(p)?;
    let mut d = Decoder::open(&list[0], 0)?;
    let mut latency = vec![];
    let mut worst = 0;
    for n in 0..list.len().max(20) {
        let s = &list[n % list.len()];
        let t = if n < list.len() {
            s.start
        } else {
            s.start + (s.end - s.start) * (n as u64 * 7 % 20) / 20
        };
        let now = Instant::now();
        if d.shot.path == s.path && d.shot.crop == s.crop {
            d.jump(s, t)?
        } else {
            d = Decoder::open(s, t)?
        }
        let frame = match d.frame(t)? {
            Some(f) => f,
            None => {
                let alt = d
                    .frame(t + 40_000_000)?
                    .context("Missing frame after seek")?;
                alt
            }
        };
        if let Ok(dir) = std::env::var("BOTCUT_FRAME_DIR") {
            std::fs::write(format!("{dir}/seek-{n}.bgra"), frame.image.as_raw())?;
        }
        worst = worst.max(frame.stamp.abs_diff(s.source + t - s.start));
        latency.push(now.elapsed().as_millis());
    }
    latency.sort_unstable();
    println!(
        "{} source spans, {} seeks, p95 {} ms, max timestamp error {} us",
        list.len(),
        latency.len(),
        latency[(latency.len() * 95).div_ceil(100) - 1],
        worst / 1000
    );
    ensure!(worst <= 42_000_000, "Seek position mismatch");
    drop(d);
    let full = std::env::var_os("BOTCUT_CHECK_RUN").is_some();
    let end = list.last().unwrap().end as f64 / 1e9;
    let mut received = 0;
    let mut drift = 0;
    let mut observed = std::collections::HashSet::new();
    let player = Timeline::start(p.clone(), true);
    let start = Instant::now();
    player.send(Control::Play(true));
    loop {
        {
            let mut state = player.display.lock().unwrap();
            if let Some(e) = state.error.take() {
                anyhow::bail!("{e}")
            }
            if let Some(frame) = state.frame.take() {
                let t = (state.time * 1e9).round() as u64;
                let i = list.partition_point(|s| s.end <= t).min(list.len() - 1);
                let s = &list[i];
                drift = drift.max(frame.stamp.abs_diff(s.source + t.saturating_sub(s.start)));
                observed.insert(i);
                received += 1;
            }
            if full && state.ready && !state.playing && state.time + 0.001 >= end {
                println!(
                    "Clock run · {} frames, {}/{} spans, max drift {} us",
                    received,
                    observed.len(),
                    list.len(),
                    drift / 1000
                );
                ensure!(
                    observed.len() == list.len() && drift <= 42_000_000,
                    "Dropped span or excessive drift"
                );
                break;
            }
            if !full && state.ready && state.time > 0.1 {
                break;
            }
        }
        ensure!(
            start.elapsed() < Duration::from_secs_f64(12. + if full { end } else { 0. }),
            "Master clock failed to advance"
        );
        thread::sleep(Duration::from_millis(2));
    }
    Ok(())
}
