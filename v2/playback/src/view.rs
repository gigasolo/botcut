use super::*;
use Intent as A;
use Panel as P;

// Vellum & Ink dark tokens
const BASE: u32 = 0x121210;
const CHROME: u32 = 0x1b1b18;
const RAISED: u32 = 0x242420;
const LINE: u32 = 0x2c2b27;
const BORDER: u32 = 0x3e3d37;
const MUTED: u32 = 0x9e9b93;
const TEXT: u32 = 0xf2f1ed;
const SIGNAL: u32 = 0x7393ff;
const ACTIVE: u32 = 0x1a2238;
const SIGNAL_BORDER: u32 = 0x2b3b66;
const DANGER: u32 = 0xf87171;
const SUCCESS: u32 = 0x3fd187;

fn wide_view(w: &Window) -> bool {
    w.viewport_size().width >= px(1000.)
}
fn row() -> Div {
    div().flex().items_center().gap_1().min_w_0()
}
fn col() -> Div {
    div().flex().flex_col().gap_2().min_w_0()
}
fn label(s: impl Into<SharedString>) -> Div {
    div()
        .text_color(rgb(MUTED))
        .text_size(px(12.))
        .child(s.into())
}
fn section_card() -> Div {
    col()
        .gap_2()
        .p_3()
        .rounded_lg()
        .bg(rgb(BASE))
        .border_1()
        .border_color(rgb(LINE))
}
fn section_title(s: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(TEXT))
        .child(s.into())
}
fn seg_track() -> Div {
    row()
        .gap_0p5()
        .p_0p5()
        .rounded_md()
        .bg(rgb(BASE))
        .border_1()
        .border_color(rgb(LINE))
}
fn bar() -> Div {
    row().px_3().py_2().flex_none().bg(rgb(CHROME))
}
fn btn(cx: &Context<Studio>, text: impl Into<SharedString>, a: Intent) -> Stateful<Div> {
    let text = text.into();
    div()
        .id(SharedString::from(format!("{a:?}-{text}")))
        .flex()
        .items_center()
        .justify_center()
        .tab_index(0)
        .focus_visible(|d| d.bg(rgb(0x304e91)).text_color(rgb(TEXT)).underline())
        .on_key_down(cx.listener(move |s, e: &KeyDownEvent, _, cx| {
            if e.keystroke.key == "enter" || e.keystroke.key == "space" {
                cx.stop_propagation();
                s.act(a, cx)
            }
        }))
        .px_2p5()
        .py_1()
        .rounded_md()
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(|d| d.bg(rgb(LINE)).text_color(rgb(TEXT)))
        .active(|d| d.bg(rgb(ACTIVE)))
        .child(text)
        .on_click(cx.listener(move |s, _, w, cx| {
            w.focus(s.focus.as_ref().unwrap(), cx);
            s.act(a, cx)
        }))
}
fn secondary(cx: &Context<Studio>, text: impl Into<SharedString>, a: Intent) -> Stateful<Div> {
    btn(cx, text, a)
        .bg(rgb(RAISED))
        .border_1()
        .border_color(rgb(BORDER))
        .hover(|d| d.bg(rgb(LINE)).border_color(rgb(0x54524b)))
}
fn primary(cx: &Context<Studio>, text: impl Into<SharedString>, a: Intent) -> Stateful<Div> {
    btn(cx, text, a)
        .bg(rgb(TEXT))
        .text_color(rgb(BASE))
        .font_weight(FontWeight::SEMIBOLD)
        .hover(|d| d.bg(rgb(0xdedcd5)).text_color(rgb(BASE)))
}
fn danger(cx: &Context<Studio>, text: impl Into<SharedString>, a: Intent) -> Stateful<Div> {
    btn(cx, text, a)
        .text_color(rgb(DANGER))
        .hover(|d| d.bg(rgb(0x331416)).text_color(rgb(0xfca5a5)))
}
fn pill_active(el: Stateful<Div>) -> Stateful<Div> {
    el.bg(rgb(ACTIVE))
        .border_1()
        .border_color(rgb(SIGNAL_BORDER))
        .text_color(rgb(TEXT))
}
fn seg_btn(
    cx: &Context<Studio>,
    text: impl Into<SharedString>,
    a: Intent,
    active: bool,
) -> Stateful<Div> {
    btn(cx, text, a)
        .border_1()
        .border_color(rgba(0x00000000))
        .text_color(rgb(if active { TEXT } else { MUTED }))
        .when(active, pill_active)
}
fn switch_brief_tab(s: &mut Studio, tab: u8, cx: &mut Context<Studio>) {
    s.asking = false;
    match tab {
        0 => {
            if s.advanced {
                s.act(A::Advanced, cx);
            } else if s.finishing {
                s.act(A::FinishOptions, cx);
            }
        }
        1 => {
            if !s.finishing {
                s.act(A::FinishOptions, cx);
            }
        }
        2 => {
            if !s.advanced {
                s.act(A::Advanced, cx);
            }
        }
        _ => {}
    }
}
fn brief_subtab(
    cx: &Context<Studio>,
    text: &'static str,
    tab: u8,
    active: bool,
) -> Stateful<Div> {
    div()
        .id(SharedString::from(format!("brief-tab-{tab}")))
        .flex()
        .flex_1()
        .items_center()
        .justify_center()
        .tab_index(0)
        .focus_visible(|d| d.bg(rgb(0x304e91)).text_color(rgb(TEXT)).underline())
        .on_key_down(cx.listener(move |s, e: &KeyDownEvent, _, cx| {
            if e.keystroke.key == "enter" || e.keystroke.key == "space" {
                cx.stop_propagation();
                switch_brief_tab(s, tab, cx);
            }
        }))
        .px_2()
        .py_1()
        .rounded_sm()
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .cursor_pointer()
        .text_color(rgb(if active { TEXT } else { MUTED }))
        .when(active, |d| d.bg(rgb(RAISED)))
        .when(!active, |d| d.hover(|h| h.text_color(rgb(TEXT))))
        .child(text)
        .on_click(cx.listener(move |s, _, w, cx| {
            w.focus(s.focus.as_ref().unwrap(), cx);
            switch_brief_tab(s, tab, cx);
        }))
}
fn list_row_btn(cx: &Context<Studio>, text: String, a: Intent) -> Stateful<Div> {
    div()
        .id(SharedString::from(format!("{a:?}-{text}")))
        .flex()
        .items_center()
        .justify_start()
        .w_full()
        .min_w_0()
        .overflow_hidden()
        .tab_index(0)
        .focus_visible(|d| d.bg(rgb(0x304e91)).text_color(rgb(TEXT)).underline())
        .on_key_down(cx.listener(move |s, e: &KeyDownEvent, _, cx| {
            if e.keystroke.key == "enter" || e.keystroke.key == "space" {
                cx.stop_propagation();
                s.act(a, cx)
            }
        }))
        .px_2()
        .py_1()
        .rounded_md()
        .text_size(px(13.))
        .text_color(rgb(TEXT))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(RAISED)).text_color(rgb(TEXT)))
        .active(|d| d.bg(rgb(ACTIVE)))
        .child(div().min_w_0().flex_1().truncate().child(text))
        .on_click(cx.listener(move |s, _, w, cx| {
            w.focus(s.focus.as_ref().unwrap(), cx);
            s.act(a, cx)
        }))
}
fn clip(s: &str, n: usize) -> String {
    if s.chars().count() > n {
        format!("{}…", s.chars().take(n).collect::<String>())
    } else {
        s.into()
    }
}
fn recent_name(path_str: &str) -> String {
    let file = Path::new(path_str)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    let stem = file.strip_suffix(".edl.json").unwrap_or(&file);
    let stem = stem.rsplit_once("-botcut-").map_or(stem, |(s, _)| s);
    stem.to_string()
}

impl Studio {
    fn rail(&self, w: &Window, width: f32, cx: &Context<Self>) -> Div {
        let p = &self.p;
        let story = &p["story"];
        let idle = !self.busy();
        let mut body = col().px_3().pb_3().pt_2p5();
        let is_workspace = matches!(self.panel, P::Moments | P::Transcript | P::Brief) && !p.is_null();
        let header_row = if is_workspace {
            let mut track = seg_track().flex_1();
            for (panel, title) in [
                (P::Moments, "Moments"),
                (P::Transcript, "Transcript"),
                (P::Brief, "Edit brief"),
            ] {
                let active = self.panel == panel;
                track = track.child(
                    btn(cx, title, A::Panel(panel))
                        .flex_1()
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .text_size(px(12.))
                        .text_color(rgb(if active { TEXT } else { MUTED }))
                        .when(active, |d| d.bg(rgb(RAISED))),
                );
            }
            let mut r = row().gap_1p5().child(track);
            if self.drawer && !wide_view(w) {
                r = r.child(
                    btn(cx, "×", A::Close)
                        .px_2()
                        .text_color(rgb(MUTED)),
                );
            }
            r
        } else {
            let panel_title = match self.panel {
                P::Versions => "Saved cuts",
                P::Export => "Export",
                P::Settings => "Settings",
                P::Details => "Activity & details",
                P::Keys => "Keyboard shortcuts",
                _ => "BotCut",
            };
            row()
                .child(
                    div()
                        .flex_1()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(TEXT))
                        .child(panel_title),
                )
                .child(
                    btn(cx, "×", A::Close)
                        .px_2()
                        .text_color(rgb(MUTED)),
                )
        };
        let fixed = col()
            .px_3()
            .py_2p5()
            .flex_none()
            .border_b_1()
            .border_color(rgb(LINE))
            .child(header_row);

        let masked = story["screen"]["redact"] == true;
        match self.panel {
            P::Moments => {
                let count = list(&p["timeline"]).len();
                let mode = match txt(&story["mode"]) {
                    "demo" => "Demo",
                    "update" => "Update",
                    _ => "Cleanup",
                };
                let target = if mode == "Cleanup" {
                    String::new()
                } else {
                    format!(" · {}s target", story["limit"])
                };
                let music_name = Path::new(txt(&p["music_path"]))
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_string();
                let broll_count = list(&p["clips"])
                    .iter()
                    .filter(|c| c["role"] == "broll")
                    .count();

                // Compact top metadata + tight media toolbar so Moments cards start immediately
                body = body.child(
                    row()
                        .gap_1p5()
                        .child(
                            label(format!(
                                "{mode}{target} · {count} moment{}",
                                if count == 1 { "" } else { "s" }
                            ))
                            .flex_1()
                            .truncate(),
                        )
                        .when(self.message.contains("Same footage"), |d| {
                            d.child(
                                secondary(cx, "Review brief", A::Panel(P::Brief))
                                    .text_size(px(11.))
                                    .px_2()
                                    .py_0p5(),
                            )
                        }),
                );

                if idle {
                    let mut media_row = row().flex_wrap().gap_1p5().child(
                        secondary(
                            cx,
                            if broll_count > 0 {
                                format!("+ B-roll ({broll_count})")
                            } else {
                                "+ B-roll".into()
                            },
                            A::Prompt(Prompt::Broll),
                        )
                        .text_size(px(12.))
                        .px_2()
                        .py_0p5(),
                    );
                    if music_name.is_empty() {
                        media_row = media_row.child(
                            secondary(cx, "+ Music", A::Prompt(Prompt::Music))
                                .text_size(px(12.))
                                .px_2()
                                .py_0p5(),
                        );
                    } else {
                        media_row = media_row.child(
                            row()
                                .gap_0p5()
                                .child(
                                    secondary(
                                        cx,
                                        format!("♪ {}", clip(&music_name, 18)),
                                        A::Prompt(Prompt::Music),
                                    )
                                    .text_size(px(12.))
                                    .px_2()
                                    .py_0p5(),
                                )
                                .child(
                                    danger(cx, "×", A::ClearMusic)
                                        .text_size(px(12.))
                                        .px_1p5()
                                        .py_0p5(),
                                ),
                        );
                    }
                    body = body.child(media_row);
                } else if !music_name.is_empty() {
                    body = body.child(label(format!("Music · {}", clip(&music_name, 32))));
                }

                // Single-line truncated note for brief/summary/rationale (verbose details live in Details panel)
                let note = if !txt(&story["brief"]).is_empty() {
                    txt(&story["brief"])
                } else if !txt(&story["summary"]).is_empty() {
                    txt(&story["summary"])
                } else {
                    txt(&story["rationale"])
                };
                if !note.is_empty() {
                    body = body.child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(MUTED))
                            .truncate()
                            .child(note.to_owned()),
                    );
                }

                if p["stt_backend"] == "vad" {
                    body = body.child(label("Speech detection only · No transcript available"));
                }
                if let Some(i) = self.compare.filter(|_| idle) {
                    body = body.child(
                        row()
                            .gap_1p5()
                            .child(
                                secondary(
                                    cx,
                                    format!(
                                        "{} V{i}",
                                        if self.returning {
                                            "Return to"
                                        } else {
                                            "Switch to"
                                        }
                                    ),
                                    A::Switch(i),
                                )
                                .text_size(px(12.)),
                            )
                            .child(label("Compare cut (V)").flex_1().truncate()),
                    );
                }
                for warning in list(&story["warnings"]) {
                    body = body.child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(DANGER))
                            .child(txt(warning).to_string()),
                    );
                }

                for (i, s) in list(&p["timeline"]).iter().enumerate() {
                    let active = self.time >= num(&s["timeline_start"])
                        && self.time < num(&s["timeline_end"]);
                    let pinned = list(&s["line_ids"])
                        .iter()
                        .all(|id| list(&story["pinned"]).contains(id));
                    let thumb = self.valid_thumbs.get(&s["id"].to_string());
                    let card = row()
                        .id(("shot", i))
                        .tab_index(0)
                        .focus_visible(|d| d.bg(rgb(0x304e91)).underline())
                        .on_key_down(cx.listener(move |s, e: &KeyDownEvent, _, cx| {
                            if e.keystroke.key == "enter" {
                                cx.stop_propagation();
                                s.act(A::Moment(i), cx)
                            }
                        }))
                        .when(self.selected == Some(i), |d| {
                            d.border_l_2().border_color(rgb(SIGNAL))
                        })
                        .p_2()
                        .gap_2()
                        .rounded_md()
                        .cursor_pointer()
                        .when(active, |d| d.bg(rgb(ACTIVE)))
                        .hover(|d| d.bg(rgb(RAISED)))
                        .when(thumb.is_none(), |d| {
                            d.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(72.))
                                    .h(px(44.))
                                    .flex_none()
                                    .rounded_sm()
                                    .bg(rgb(BASE))
                                    .child(label(format!("Shot {}", i + 1))),
                            )
                        })
                        .when_some(thumb.cloned(), |d, pb| {
                            d.child(
                                img(pb)
                                    .w(px(72.))
                                    .h(px(44.))
                                    .flex_none()
                                    .rounded_sm()
                                    .object_fit(ObjectFit::Contain),
                            )
                        })
                        .child(
                            col()
                                .flex_1()
                                .gap_0p5()
                                .child(label(format!(
                                    "{} · {} – {}{}",
                                    i + 1,
                                    clock(num(&s["timeline_start"])),
                                    clock(num(&s["timeline_end"])),
                                    if pinned {
                                        " · Pinned"
                                    } else if active && self.playing {
                                        " · Playing"
                                    } else {
                                        ""
                                    }
                                )))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .text_color(rgb(TEXT))
                                        .child(clip(txt(&s["label"]), 80)),
                                ),
                        )
                        .on_click(cx.listener(move |s, _, _, cx| s.act(A::Moment(i), cx)));
                    body = body.child(card);
                    if self.selected == Some(i) {
                        let mut tray = col()
                            .gap_1p5()
                            .p_2()
                            .rounded_md()
                            .bg(rgb(BASE))
                            .border_1()
                            .border_color(rgb(LINE))
                            .child(
                                row()
                                    .flex_wrap()
                                    .gap_1()
                                    .child(
                                        secondary(cx, "End loop", A::LoopOff)
                                            .text_size(px(12.))
                                            .px_2()
                                            .py_0p5(),
                                    )
                                    .when(idle, |d| {
                                        d.child(
                                            secondary(
                                                cx,
                                                if pinned { "Unpin" } else { "Pin" },
                                                A::Edit(if pinned { "unpin" } else { "pin" }, i),
                                            )
                                            .text_size(px(12.))
                                            .px_2()
                                            .py_0p5()
                                            .when(pinned, pill_active),
                                        )
                                        .child(
                                            secondary(cx, "Replace", A::Prompt(Prompt::Replace(i)))
                                                .text_size(px(12.))
                                                .px_2()
                                                .py_0p5(),
                                        )
                                        .child(
                                            secondary(
                                                cx,
                                                if self.mask_draw {
                                                    "Cancel mask"
                                                } else {
                                                    "Draw mask"
                                                },
                                                A::MaskMode,
                                            )
                                            .text_size(px(12.))
                                            .px_2()
                                            .py_0p5()
                                            .when(self.mask_draw, pill_active),
                                        )
                                        .when(masked, |d| {
                                            d.child(
                                                danger(cx, "Clear masks", A::ClearMasks(i))
                                                    .text_size(px(12.))
                                                    .px_2()
                                                    .py_0p5(),
                                            )
                                        })
                                        .when(s["kind"] != "main", |d| {
                                            d.child(
                                                secondary(
                                                    cx,
                                                    "Original picture",
                                                    A::Edit("original", i),
                                                )
                                                .text_size(px(12.))
                                                .px_2()
                                                .py_0p5(),
                                            )
                                        })
                                        .child(
                                            danger(cx, "Remove", A::Edit("cut", i))
                                                .text_size(px(12.))
                                                .px_2()
                                                .py_0p5(),
                                        )
                                    }),
                            );
                        if idle {
                            tray = tray.child(
                                row()
                                    .flex_wrap()
                                    .gap_1()
                                    .child(label("In"))
                                    .child(
                                        secondary(cx, "-0.2s", A::TrimEdge(i, true, -200))
                                            .text_size(px(11.))
                                            .px_1p5()
                                            .py_0p5(),
                                    )
                                    .child(
                                        secondary(cx, "+0.2s", A::TrimEdge(i, true, 200))
                                            .text_size(px(11.))
                                            .px_1p5()
                                            .py_0p5(),
                                    )
                                    .child(label("· Out").pl_1())
                                    .child(
                                        secondary(cx, "-0.2s", A::TrimEdge(i, false, -200))
                                            .text_size(px(11.))
                                            .px_1p5()
                                            .py_0p5(),
                                    )
                                    .child(
                                        secondary(cx, "+0.2s", A::TrimEdge(i, false, 200))
                                            .text_size(px(11.))
                                            .px_1p5()
                                            .py_0p5(),
                                    ),
                            );
                        }
                        body = body.child(tray);
                    }
                }
            }
            P::Transcript => {
                body = body.child(label(format!(
                    "Editing V{} · Click a line to trim words",
                    version(p)
                )));
                let active_line_ids: Vec<&Value> = list(&p["timeline"])
                    .iter()
                    .find(|s| {
                        self.time >= num(&s["timeline_start"])
                            && self.time < num(&s["timeline_end"])
                    })
                    .map(|s| list(&s["line_ids"]).iter().collect())
                    .unwrap_or_default();
                for (i, l) in list(&p["lines"]).iter().enumerate() {
                    let keep = l["keep"] == true;
                    let is_playing = active_line_ids.iter().any(|id| *id == &l["id"]);
                    body = body.child(
                        col()
                            .id(("line", i))
                            .tab_index(0)
                            .focus_visible(|d| d.bg(rgb(0x304e91)).underline())
                            .on_key_down(cx.listener(move |s, e: &KeyDownEvent, _, cx| {
                                if e.keystroke.key == "enter" {
                                    cx.stop_propagation();
                                    s.act(A::Line(i), cx)
                                }
                            }))
                            .gap_1()
                            .p_2()
                            .rounded_md()
                            .cursor_pointer()
                            .hover(|d| d.bg(rgb(RAISED)))
                            .when(!keep, |d| d.text_color(rgb(MUTED)))
                            .when(is_playing, |d| d.border_l_2().border_color(rgb(SUCCESS)))
                            .when(self.line == Some(i), |d| d.bg(rgb(ACTIVE)))
                            .child(label(format!(
                                "{} · {}{}",
                                clock(num(&l["start"])),
                                if keep { "In cut" } else { "Removed" },
                                if is_playing { " · Playing" } else { "" }
                            )))
                            .child(txt(&l["text"]).to_string())
                            .on_click(cx.listener(move |s, _, _, cx| s.act(A::Line(i), cx))),
                    );
                    if self.line == Some(i) && idle {
                        let mut line_box = col()
                            .gap_1p5()
                            .p_2()
                            .rounded_md()
                            .bg(rgb(BASE))
                            .border_1()
                            .border_color(rgb(LINE))
                            .child(
                                row()
                                    .flex_wrap()
                                    .gap_1p5()
                                    .child(if keep {
                                        danger(cx, "Remove line", A::Edit("line", i))
                                            .text_size(px(12.))
                                            .px_2()
                                            .py_0p5()
                                    } else {
                                        secondary(cx, "Restore line", A::Edit("line", i))
                                            .text_size(px(12.))
                                            .px_2()
                                            .py_0p5()
                                    })
                                    .when(num(&l["take_count"]) > 1., |d| {
                                        d.child(
                                            secondary(cx, "Use this take", A::Edit("take", i))
                                                .text_size(px(12.))
                                                .px_2()
                                                .py_0p5(),
                                        )
                                    }),
                            );
                        if !list(&l["words"]).is_empty() {
                            if !keep {
                                // Dim word pills when the whole line is removed to prevent silent no-op confusion
                                let mut pills = row().flex_wrap().gap_1();
                                for (j, w) in list(&l["words"]).iter().enumerate() {
                                    let word_txt = txt(&w["text"]).to_string();
                                    pills = pills.child(
                                        div()
                                            .id(("word-pill-dim", i * 1000 + j))
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded_sm()
                                            .text_size(px(12.))
                                            .bg(rgb(0x1a1a17))
                                            .text_color(rgb(0x6b6860))
                                            .line_through()
                                            .child(word_txt),
                                    );
                                }
                                line_box = line_box
                                    .child(pills)
                                    .child(label("Restore line to edit individual words"));
                            } else {
                                let mut pills = row().flex_wrap().gap_1();
                                for (j, w) in list(&l["words"]).iter().enumerate() {
                                    let cut = w["cut"] == true;
                                    let word_txt = txt(&w["text"]).to_string();
                                    pills = pills.child(
                                        div()
                                            .id(("word-pill", i * 1000 + j))
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded_sm()
                                            .text_size(px(13.))
                                            .cursor_pointer()
                                            .bg(rgb(if cut { 0x2a1f1f } else { RAISED }))
                                            .text_color(rgb(if cut { 0x8d7b78 } else { TEXT }))
                                            .border_1()
                                            .border_color(rgb(if cut { 0x3d2424 } else { LINE }))
                                            .when(cut, |d| d.line_through())
                                            .hover(|d| d.bg(rgb(BORDER)))
                                            .child(word_txt)
                                            .on_click(cx.listener(move |s, _, _, cx| {
                                                s.act(A::Word(i, j), cx)
                                            }))
                                            .on_mouse_down(
                                                MouseButton::Right,
                                                cx.listener(move |s, _, _, cx| {
                                                    s.act(A::Prompt(Prompt::Correct(i, j)), cx)
                                                }),
                                            ),
                                    );
                                }
                                line_box = line_box.child(pills).child(label(
                                    "Click word to cut/restore · Right-click to correct spelling",
                                ));
                            }
                        }
                        body = body.child(line_box);
                    }
                }
            }
            P::Brief => {
                let d = &self.draft;
                body = body.child(label(format!(
                    "Draft from V{} · Creating a cut keeps V{} saved",
                    version(p),
                    version(p)
                )));
                if !idle {
                    body = body
                        .child(label("Brief locked while processing"))
                        .child(txt(&d["brief"]).to_owned());
                } else if self.asking {
                    body = body
                        .child(
                            row().child(
                                secondary(cx, "← Back to brief", A::Ask)
                                    .text_size(px(12.))
                                    .px_2()
                                    .py_0p5(),
                            ),
                        )
                        .child(label("Type or dictate with Superwhisper"))
                        .child(self.field_view(3, w, cx))
                        .child(label(
                            "Try “Remove the intro”, “Make it shorter” or “Use dissolves”.",
                        ));
                    let mut routes = seg_track().w_full();
                    for (key, name) in [
                        ("local", "Local"),
                        ("huey", "Huey"),
                        ("duey", "Duey"),
                        ("grok", "Grok"),
                    ] {
                        routes = routes.child(
                            seg_btn(cx, name, A::Select("editor", key), d["editor"] == key)
                                .flex_1()
                                .px_1p5()
                                .text_size(px(12.)),
                        );
                    }
                    body = body.child(label("Editor")).child(routes);
                    if d["editor"] != "local" {
                        let host = match txt(&d["editor"]) {
                            "grok" => "Grok 4.7 at xAI",
                            "huey" => "Qwen4 on Huey",
                            _ => "Qwen4 on Duey",
                        };
                        body = body.child(label(format!(
                            "{host} receives your instruction, V{} and duration ({}s).",
                            version(p),
                            duration(p).round()
                        )));
                    } else {
                        body = body.child(label("Common commands run on this device."));
                    }
                    body = body.child(label(
                        "Applies to the displayed cut. Unsaved brief changes stay with this version.",
                    ));
                } else {
                    // Clean 3-tab sub-nav: Brief | Audio & captions | Options
                    let active_tab = if self.finishing {
                        1
                    } else if self.advanced {
                        2
                    } else {
                        0
                    };
                    body = body.child(
                        seg_track()
                            .w_full()
                            .child(brief_subtab(cx, "Brief", 0, active_tab == 0))
                            .child(brief_subtab(cx, "Audio & captions", 1, active_tab == 1))
                            .child(brief_subtab(cx, "Options", 2, active_tab == 2)),
                    );

                    if active_tab == 0 {
                        body = body
                            .child(
                                row()
                                    .child(label("Direction").flex_1())
                                    .child(
                                        secondary(cx, "Ask for an edit", A::Ask)
                                            .text_size(px(12.))
                                            .px_2()
                                            .py_0p5(),
                                    ),
                            )
                            .child(self.field_view(0, w, cx));
                        let mut formats = seg_track().w_full();
                        for (id, name) in [
                            ("demo", "Demo"),
                            ("update", "Update"),
                            ("cleanup", "Cleanup"),
                        ] {
                            formats = formats.child(
                                seg_btn(cx, name, A::Select("mode", id), d["mode"] == id)
                                    .flex_1()
                                    .text_size(px(12.)),
                            );
                        }
                        body = body.child(label("Format")).child(formats);
                        if d["mode"] != "cleanup" {
                            let mut r = seg_track().w_full();
                            for value in ["15", "30", "60", "90"] {
                                let is_sel =
                                    !self.custom && d["limit"].as_u64() == value.parse().ok();
                                r = r.child(
                                    seg_btn(
                                        cx,
                                        format!("{value}s"),
                                        A::Select("limit", value),
                                        is_sel,
                                    )
                                    .flex_1()
                                    .px_1()
                                    .text_size(px(12.)),
                                );
                            }
                            r = r.child(
                                seg_btn(cx, "Custom", A::Custom, self.custom)
                                    .flex_1()
                                    .px_1()
                                    .text_size(px(12.)),
                            );
                            let hint = if self.valid_limit() {
                                let n = d["limit"].as_u64().unwrap();
                                format!("Aim for up to {}:{:02}", n / 60, n % 60)
                            } else {
                                "Enter 3 to 300 seconds".to_string()
                            };
                            body = body
                                .child(
                                    label(hint)
                                        .when(!self.valid_limit(), |d| d.text_color(rgb(DANGER))),
                                )
                                .child(r)
                                .when(self.custom, |d| {
                                    d.child(
                                        row()
                                            .gap_2()
                                            .child(
                                                div().w(px(94.)).child(self.field_view(1, w, cx)),
                                            )
                                            .child(label("seconds")),
                                    )
                                })
                                .child(label(format!(
                                    "{} pinned lines · Pins and complete sentences can run longer.",
                                    list(&story["pinned"]).len()
                                )));
                        } else {
                            body = body.child(label("Cleanup keeps the full take."));
                        }
                    } else if active_tab == 1 {
                        for (key, title, items) in [
                            (
                                "voice",
                                "Voice",
                                &[("original", "Standard"), ("speech", "Speech")][..],
                            ),
                            (
                                "caption-style",
                                "Caption style",
                                &[("classic", "Classic"), ("bold", "Bold"), ("words", "Words")][..],
                            ),
                        ] {
                            let mut choices = seg_track().w_full();
                            for &(id, name) in items {
                                choices = choices.child(
                                    seg_btn(cx, name, A::Select(key, id), d[key] == id)
                                        .flex_1()
                                        .text_size(px(12.)),
                                );
                            }
                            body = body.child(label(title)).child(choices);
                            if key == "voice" {
                                body = body.child(label(
                                    "Speech reduces background noise before music is mixed.",
                                ));
                            }
                        }
                        body = body.child(label(
                            "Words uses recorded word timing when available. Subtitle files keep complete phrases.",
                        ));
                        let mut colors = seg_track().w_full();
                        for (id, name) in [
                            ("default", "Default"),
                            ("mint", "Mint"),
                            ("sky", "Sky"),
                            ("gold", "Gold"),
                        ] {
                            colors = colors.child(
                                seg_btn(cx, name, A::Select("accent", id), d["accent"] == id)
                                    .flex_1()
                                    .px_1p5()
                                    .text_size(px(12.)),
                            );
                        }
                        body = body
                            .child(label("Caption and title color"))
                            .child(colors)
                            .child(label("Background music (auto-ducked under speech)"));
                        let music_name = Path::new(txt(&p["music_path"]))
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("")
                            .to_string();
                        if music_name.is_empty() {
                            body = body.child(
                                row().child(
                                    secondary(cx, "Add music…", A::Prompt(Prompt::Music))
                                        .text_size(px(12.)),
                                ),
                            );
                        } else {
                            body = body.child(label(clip(&music_name, 42))).child(
                                row()
                                    .gap_1p5()
                                    .child(
                                        secondary(cx, "Change music…", A::Prompt(Prompt::Music))
                                            .text_size(px(12.)),
                                    )
                                    .child(
                                        danger(cx, "Remove music", A::ClearMusic)
                                            .text_size(px(12.)),
                                    ),
                            );
                        }
                        body = body
                            .child(label("Live top headline (optional)"))
                            .child(self.field_view(4, w, cx))
                            .child(label("Brand name (optional)"))
                            .child(self.field_view(5, w, cx));
                        if d["redact"] != "on" {
                            body = body
                                .child(
                                    row().child(
                                        secondary(
                                            cx,
                                            "Product spellings…",
                                            A::Prompt(Prompt::Terms),
                                        )
                                        .text_size(px(12.)),
                                    ),
                                )
                                .when(!txt(&d["terms"]).is_empty(), |el| {
                                    el.child(label(txt(&d["terms"]).to_owned()))
                                });
                        }
                    } else {
                        body = body
                            .child(label("Reference version (optional)"))
                            .child(self.field_view(2, w, cx));
                        if d["mode"] != "cleanup" {
                            let mut choices = seg_track().w_full();
                            for (id, name) in [
                                ("balanced", "Balanced"),
                                ("action", "Action"),
                                ("benefit", "Benefit"),
                                ("all", "Try all"),
                            ] {
                                choices = choices.child(
                                    seg_btn(
                                        cx,
                                        name,
                                        A::Select("strategy", id),
                                        d["strategy"] == id,
                                    )
                                    .flex_1()
                                    .px_1()
                                    .text_size(px(12.)),
                                );
                            }
                            body = body.child(label("Opening preference")).child(choices);
                            if d["strategy"] == "all" {
                                body = body.child(label(
                                    "Save up to three distinct cuts. The first opens here.",
                                ));
                            }
                            let mut r = row().flex_wrap().gap_1();
                            for (id, name) in [
                                ("local", "Local"),
                                ("vision", "Vision AI"),
                                ("auto", "Auto"),
                                ("huey", "Huey"),
                                ("duey", "Duey"),
                            ] {
                                r = r.child(
                                    secondary(cx, name, A::Select("ranker", id))
                                        .text_size(px(12.))
                                        .px_2()
                                        .py_0p5()
                                        .when(d["ranker"] == id, pill_active),
                                );
                            }
                            body = body
                                .child(label("AI director (Local, Vision VLM, or Qwen4)"))
                                .child(r);
                            let on = d["review"] == "on";
                            body = body.child(
                                row().child(
                                    secondary(
                                        cx,
                                        if on {
                                            "Grok timing review · On"
                                        } else {
                                            "Grok timing review · Off"
                                        },
                                        A::Select("review", if on { "off" } else { "on" }),
                                    )
                                    .text_size(px(12.))
                                    .when(on, pill_active),
                                ),
                            );
                        }
                        let mut controls = row().flex_wrap().gap_1();
                        body = body.child(label("Screen editing"));
                        for (key, name) in [
                            ("frame", "Auto frame"),
                            ("waits", "Trim waits"),
                            ("redact", "Mask private text"),
                        ] {
                            if key == "frame" && d["redact"] == "on"
                                || key == "waits" && d["mode"] == "cleanup"
                            {
                                continue;
                            }
                            let on = d[key] == "on";
                            controls = controls.child(
                                secondary(
                                    cx,
                                    format!("{name} · {}", if on { "On" } else { "Off" }),
                                    A::Select(key, if on { "off" } else { "on" }),
                                )
                                .text_size(px(12.))
                                .px_2()
                                .py_0p5()
                                .when(on, pill_active),
                            );
                        }
                        body = body.child(controls);
                        let mut joins = seg_track().w_full();
                        let selected = if d["black"] == "on" {
                            "black"
                        } else if d["dissolve"] == "on" {
                            "dissolve"
                        } else if d["fade"] == "on" {
                            "fade"
                        } else {
                            "clean"
                        };
                        for (id, name) in [
                            ("clean", "Clean"),
                            ("dissolve", "Dissolve"),
                            ("black", "Via black"),
                        ] {
                            joins = joins.child(
                                seg_btn(
                                    cx,
                                    name,
                                    A::Select("transition", id),
                                    id == selected,
                                )
                                .flex_1()
                                .text_size(px(12.)),
                            );
                        }
                        body = body
                            .child(label(if selected == "fade" {
                                "Legacy fade · Choose Clean to remove flashes"
                            } else {
                                "Transitions"
                            }))
                            .child(joins);
                        if d["redact"] == "on" {
                            body = body.child(label(
                                "Local text scan · Full frame. Samples can miss private text. Audio and captions stay unchanged.",
                            ));
                        }
                    }
                }
            }
            P::Versions => {
                body = body.child(label(
                    "Switching changes which cut you edit and export.",
                ));
                for v in std::iter::once(p).chain(list(&p["saved_cuts"]).iter().rev()) {
                    let id = version(v);
                    let title = format!(
                        "V{id} · {} · {}",
                        clock(duration(v)),
                        if v["story"]["mode"] == "cleanup" {
                            "Cleanup".into()
                        } else {
                            format!("{}s target", v["story"]["limit"])
                        }
                    );
                    let mut card = section_card().gap_1();
                    if id == version(p) {
                        card = card.border_color(rgb(SIGNAL_BORDER)).child(
                            row()
                                .child(section_title(title).flex_1())
                                .child(
                                    div()
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded_sm()
                                        .bg(rgb(ACTIVE))
                                        .text_size(px(11.))
                                        .text_color(rgb(SIGNAL))
                                        .child("Active"),
                                ),
                        );
                    } else if idle {
                        card = card.child(
                            secondary(cx, format!("Switch to {title}"), A::Switch(id))
                                .w_full()
                                .justify_start(),
                        );
                    } else {
                        card = card.child(section_title(title));
                    }
                    if let name @ ("balanced" | "action" | "benefit") = txt(&v["story"]["strategy"])
                    {
                        card = card.child(label(format!("Opening preference · {name}")));
                    }
                    if !txt(&v["story"]["brief"]).is_empty() {
                        card = card.child(label(txt(&v["story"]["brief"]).to_string()));
                    }
                    body = body.child(card);
                }
            }
            P::Settings => {
                let mut routes = seg_track().w_full();
                for (s, t) in [(false, "On this device"), (true, "Superwhisper")] {
                    routes = routes.child(
                        seg_btn(cx, t, A::Stt(s), s == self.superwhisper)
                            .flex_1()
                            .text_size(px(12.)),
                    );
                }
                body = body.child(
                    section_card()
                        .child(section_title("Transcription"))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(TEXT))
                                .child(self.route_label()),
                        )
                        .child(label(
                            "Superwhisper follows its own configuration and may send audio to the cloud.",
                        ))
                        .child(routes),
                );

                let def_ranker = self.default_ranker().to_string();
                let mut ai_routes = row().flex_wrap().gap_1();
                for (id, name) in [
                    ("local", "Local"),
                    ("auto", "Qwen4 Auto"),
                    ("huey", "Huey"),
                    ("duey", "Duey"),
                    ("vision", "Vision AI"),
                ] {
                    ai_routes = ai_routes.child(
                        secondary(cx, name, A::DefaultRanker(id))
                            .text_size(px(12.))
                            .px_2()
                            .py_0p5()
                            .when(def_ranker == id, pill_active),
                    );
                }
                body = body.child(
                    section_card()
                        .child(section_title("Default AI director"))
                        .child(label(
                            "Set once here so briefs stay uncluttered. Vision AI reads keyframes.",
                        ))
                        .child(ai_routes),
                );

                if !p.is_null() && idle {
                    let mut learning = section_card()
                        .child(section_title("Learning & Presets"))
                        .child(label(format!(
                            "Learn from the style of V{} on this device?",
                            version(p)
                        )))
                        .child(
                            row()
                                .gap_1p5()
                                .child(
                                    secondary(cx, "Accept", A::Feedback(true))
                                        .text_size(px(12.))
                                        .when(self.current_vote() == Some(true), pill_active),
                                )
                                .child(
                                    secondary(cx, "Reject", A::Feedback(false))
                                        .text_size(px(12.))
                                        .when(self.current_vote() == Some(false), pill_active),
                                )
                                .when(
                                    self.preferences["votes"]
                                        .as_object()
                                        .is_some_and(|o| !o.is_empty()),
                                    |el| {
                                        el.child(
                                            danger(cx, "Reset votes", A::Forget(None))
                                                .text_size(px(12.)),
                                        )
                                    },
                                ),
                        )
                        .when(self.can_suggest(), |el| {
                            el.child(
                                primary(cx, "Use suggested brief", A::ApplyStyle(None)).w_full(),
                            )
                        })
                        .child(label("Reuse editing, caption and export settings."))
                        .child(
                            secondary(
                                cx,
                                "Save current cut as preset…",
                                A::Prompt(Prompt::Preset),
                            )
                            .w_full()
                            .text_size(px(12.)),
                        );
                    for (i, v) in list(&self.preferences["templates"]).iter().enumerate() {
                        learning = learning.child(
                            row()
                                .gap_1()
                                .child(
                                    secondary(
                                        cx,
                                        txt(&v["name"]).to_owned(),
                                        A::ApplyStyle(Some(i)),
                                    )
                                    .flex_1()
                                    .justify_start()
                                    .text_size(px(12.)),
                                )
                                .child(
                                    danger(cx, "Remove", A::Forget(Some(i)))
                                        .text_size(px(12.))
                                        .px_2(),
                                ),
                        );
                    }
                    body = body.child(learning).child(
                        section_card()
                            .child(section_title("Preview Cache"))
                            .child(label(
                                "Build a local 1080p HD seek cache. Export uses the full source.",
                            ))
                            .child(
                                secondary(cx, "Optimize preview", A::Optimize)
                                    .w_full()
                                    .text_size(px(12.)),
                            ),
                    );
                }
            }
            P::Export => {
                let cues = !list(&story["cues"]).is_empty();
                // Crisp summary card
                body = body.child(
                    section_card()
                        .gap_1()
                        .child(section_title(format!(
                            "V{} · {} · {} MP4",
                            version(p),
                            clock(duration(p)),
                            self.dimensions()
                        )))
                        .child(label("Original media · Choose final name when saving"))
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_family("JetBrains Mono")
                                .text_color(rgb(MUTED))
                                .truncate()
                                .child(self.suggested().display().to_string()),
                        ),
                );
                // Captions card with distinct On/Off state
                if cues {
                    let burn_btn = if self.burn {
                        pill_active(btn(cx, "● Burn captions · On", A::Burn)).w_full()
                    } else {
                        secondary(cx, "○ Burn captions · Off", A::Burn).w_full()
                    };
                    body = body.child(
                        section_card()
                            .gap_1p5()
                            .child(section_title("Captions"))
                            .child(burn_btn)
                            .child(label(if self.burn {
                                "Captions burned into video plus a separate SRT."
                            } else {
                                "Clean video with a separate SRT."
                            }))
                            .child(label("CC only changes the preview.")),
                    );
                } else {
                    body = body.child(label("No timed captions · MP4 only"));
                }
                if masked {
                    let rev_btn = if self.reviewed {
                        pill_active(btn(cx, "Review confirmed · Undo", A::Reviewed)).w_full()
                    } else {
                        secondary(cx, "I reviewed this cut", A::Reviewed).w_full()
                    };
                    body = body.child(
                        section_card()
                            .child(section_title("Privacy review required"))
                            .child(label(
                                "Sampled masks can miss private text. Check the full video, audio and subtitles before sharing.",
                            ))
                            .child(rev_btn),
                    );
                }
                if idle && (!masked || self.reviewed) {
                    let mut packs = section_card()
                        .child(section_title("Campaign packs"))
                        .child(label(
                            "Wide, square and vertical with thumbnails, title cards and draft copy.",
                        ))
                        .child(
                            secondary(cx, "This cut · 3 videos…", A::Prompt(Prompt::Campaign(false)))
                                .w_full()
                                .text_size(px(12.)),
                        );
                    if !masked {
                        packs = packs
                            .child(
                                secondary(
                                    cx,
                                    "Campaign · 15 videos…",
                                    A::Prompt(Prompt::Campaign(true)),
                                )
                                .w_full()
                                .text_size(px(12.)),
                            )
                            .child(label(
                                "15, 30, 60 and 90s targets plus full cleanup. Locked lines may run longer.",
                            ));
                    }
                    body = body.child(packs);
                }
            }
            P::Details => {
                let mut card = section_card()
                    .child(section_title("Activity"))
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(if self.failed { DANGER } else { TEXT }))
                            .child(self.message.clone()),
                    );
                if let Some(j) = &self.job {
                    card = card
                        .child(label(j.stage.clone()))
                        .child(label(j.request.project.display().to_string()));
                }
                body = body.child(card);
                if !p.is_null() {
                    let mut info = section_card()
                        .child(section_title("Project"))
                        .child(
                            div()
                                .text_size(px(11.))
                                .font_family("JetBrains Mono")
                                .text_color(rgb(MUTED))
                                .truncate()
                                .child(self.file.display().to_string()),
                        )
                        .child(label(format!("Transcript · {}", txt(&p["stt_backend"]))))
                        .child(label(format!("Opening · {}", txt(&story["worker"]))));
                    if !txt(&story["rationale"]).is_empty() {
                        info = info.child(label(txt(&story["rationale"]).to_owned()));
                    }
                    if !txt(&p["sync_warning"]).is_empty() {
                        info = info.child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(DANGER))
                                .child(txt(&p["sync_warning"]).to_owned()),
                        );
                    }
                    body = body.child(info);
                }
            }
            P::Keys => {
                let mut keys_card = section_card().gap_1p5();
                for (keys, desc) in [
                    ("Space / K", "Play or pause"),
                    ("← / →", "Seek ±2s (Shift ±0.1s)"),
                    (", / .", "Step ±0.1s · H / L ±5s"),
                    ("P / Del", "Pin or remove moment"),
                    ("X", "Draw privacy mask on video"),
                    ("V", "A/B toggle compare version"),
                    ("C / M", "Captions / Mute"),
                    ("F", "Studio / Focus / Clean"),
                    ("J", "Guides (16:9 / 9:16 / 1:1)"),
                    ("Esc", "Return to Studio"),
                    ("Ctrl Z / Y", "Undo / Redo"),
                    ("Ctrl O / E", "Open / Export"),
                ] {
                    keys_card = keys_card.child(
                        row()
                            .gap_2()
                            .child(
                                div().w(px(88.)).flex_none().flex().child(
                                    div()
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded_sm()
                                        .bg(rgb(RAISED))
                                        .border_1()
                                        .border_color(rgb(BORDER))
                                        .font_family("JetBrains Mono")
                                        .text_size(px(11.))
                                        .text_color(rgb(TEXT))
                                        .child(keys),
                                ),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(12.))
                                    .text_color(rgb(MUTED))
                                    .child(desc),
                            ),
                    );
                }
                body = body.child(keys_card).child(
                    row()
                        .gap_2()
                        .child(
                            secondary(cx, "Open recording", A::Prompt(Prompt::Open))
                                .flex_1()
                                .text_size(px(12.)),
                        )
                        .child(
                            secondary(cx, "Settings", A::Panel(P::Settings))
                                .flex_1()
                                .text_size(px(12.)),
                        ),
                );
            }
        }

        col()
            .gap_0()
            .child(fixed)
            .w(px(width))
            .flex_none()
            .bg(rgb(CHROME))
            .border_l_1()
            .border_color(rgb(LINE))
            .child(
                div()
                    .id(SharedString::from(format!("rail-{:?}", self.panel)))
                    .flex_1()
                    .overflow_y_scroll()
                    .child(body.flex_none()),
            )
            .when(self.panel == P::Moments && !p.is_null() && idle, |rail| {
                // Persistent AI-first quick Ask bar with inline Apply button
                let has_text = !self.fields[3].text.trim().is_empty();
                let apply_btn = div()
                    .id("quick-ask-apply")
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_none()
                    .h(px(36.))
                    .px_2p5()
                    .rounded_md()
                    .text_size(px(13.))
                    .font_weight(if has_text {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .cursor_pointer()
                    .when(has_text, |d| {
                        d.bg(rgb(TEXT))
                            .text_color(rgb(BASE))
                            .hover(|h| h.bg(rgb(0xdedcd5)))
                    })
                    .when(!has_text, |d| {
                        d.bg(rgb(RAISED))
                            .border_1()
                            .border_color(rgb(BORDER))
                            .text_color(rgb(MUTED))
                            .hover(|h| h.bg(rgb(LINE)).text_color(rgb(TEXT)))
                    })
                    .child("Apply")
                    .on_click(cx.listener(|s, _, w, cx| {
                        if !s.fields[3].text.trim().is_empty() {
                            s.draft["ask"] = Value::String(s.fields[3].text.clone());
                            w.focus(s.focus.as_ref().unwrap(), cx);
                            s.field = None;
                            s.asking = true;
                            s.act(A::Create, cx);
                        } else {
                            w.focus(&s.inputs[3], cx);
                            s.field = Some(3);
                            cx.notify();
                        }
                    }));
                rail.child(
                    row()
                        .flex_none()
                        .gap_1p5()
                        .px_3()
                        .py_2()
                        .bg(rgb(CHROME))
                        .border_t_1()
                        .border_color(rgb(LINE))
                        .child(div().flex_1().min_w_0().child(self.field_view(3, w, cx)))
                        .child(apply_btn),
                )
            })
            .when(self.panel == P::Export && !p.is_null() && idle && (!masked || self.reviewed), |rail| {
                rail.child(
                    col()
                        .flex_none()
                        .px_3()
                        .py_2p5()
                        .bg(rgb(CHROME))
                        .border_t_1()
                        .border_color(rgb(LINE))
                        .child(
                            primary(
                                cx,
                                format!("Save V{} as MP4…", version(p)),
                                A::Prompt(Prompt::Save),
                            )
                            .w_full(),
                        ),
                )
            })
            .when(self.panel == P::Brief && idle, |rail| {
                let d = &self.draft;
                let action = if self.asking {
                    "Create requested cut"
                } else if d["mode"] != "cleanup" && d["strategy"] == "all" {
                    "Create alternatives"
                } else {
                    "Create new cut"
                };
                let mut footer = col()
                    .flex_none()
                    .gap_1p5()
                    .px_3()
                    .py_2p5()
                    .bg(rgb(CHROME))
                    .border_t_1()
                    .border_color(rgb(LINE));
                if !self.asking && d["mode"] != "cleanup" && d["ranker"] != "local" {
                    let host = match txt(&d["ranker"]) {
                        "huey" => "Huey",
                        "duey" => "Duey",
                        _ => "Huey, then Duey if unavailable",
                    };
                    footer = footer.child(label(format!(
                        "Qwen4 on {host} receives the brief and candidate lines over your tailnet."
                    )));
                }
                if !self.asking && d["mode"] != "cleanup" && d["review"] == "on" {
                    footer = footer.child(label(
                        "Grok 4.7 receives shot IDs, durations, screen change counts and the target.",
                    ));
                }
                rail.child(
                    footer
                        .when(self.valid_limit(), |footer| {
                            footer.child(primary(cx, action, A::Create).w_full())
                        })
                        .when(!self.valid_limit(), |footer| {
                            footer.child(label(if self.asking {
                                "Enter one instruction, up to 600 characters."
                            } else {
                                "Enter 3 to 300 seconds in the brief."
                            }))
                        }),
                )
            })
    }

    fn confirmation(&self, c: &workflow::Confirm, cx: &Context<Self>) -> Div {
        use workflow::Confirm::*;
        let (title, body, action) = match c {
            Switch(id) => (
                format!("Switch to V{id}?"),
                format!(
                    "Edits and exports will use V{id}. Your draft for V{} stays in this session. Switching clears undo and redo.",
                    version(&self.p)
                ),
                format!("Switch to V{id}"),
            ),
            Open(_) => (
                "Open another project?".into(),
                "Saved cuts stay on disk. This closes the current project and clears unsaved drafts and undo history.".into(),
                "Continue".into(),
            ),
            Transcribe(_) => (
                "Transcribe this recording?".into(),
                match self.sw_mode.as_str() {
                    "offline" | "offline_lite" => {
                        format!("{} processes the audio on this device.", self.route_label())
                    }
                    "cloud" => {
                        "Superwhisper Cloud sends this recording’s audio to its provider.".into()
                    }
                    "" => "Checking the Superwhisper processing mode…".into(),
                    _ => "The Superwhisper route could not be verified. Continuing may send this recording’s audio to its provider.".into(),
                },
                if self.sw_mode == "cloud" {
                    "Send to Superwhisper Cloud".into()
                } else {
                    "Use Superwhisper".into()
                },
            ),
        };
        let sw = matches!(c, Transcribe(_));
        col().size_full().justify_center().items_center().child(
            col()
                .w(px(430.))
                .p_5()
                .gap_3()
                .rounded_xl()
                .bg(rgb(CHROME))
                .border_1()
                .border_color(rgb(BORDER))
                .child(
                    div()
                        .text_size(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(TEXT))
                        .child(title),
                )
                .child(div().text_size(px(13.)).text_color(rgb(MUTED)).child(body))
                .child(
                    row()
                        .justify_end()
                        .flex_wrap()
                        .gap_2()
                        .pt_1()
                        .child(secondary(cx, "Cancel", A::Back))
                        .when(sw, |d| {
                            d.child(secondary(cx, "Use local Whisper", A::LocalOnly))
                        })
                        .when(!sw || self.route.is_none(), |d| {
                            d.child(primary(cx, action, A::Confirm))
                        }),
                ),
        )
    }

    fn footer(&self, cx: &Context<Self>) -> Div {
        let mut d = bar()
            .py_1p5()
            .gap_2()
            .border_t_1()
            .border_color(rgb(LINE))
            .when(self.failed && self.job.is_none() && self.preparing.is_none(), |el| {
                el.bg(rgb(0x221515))
            });
        if self.mode == 2 && !self.p.is_null() && self.busy() {
            d = d.child(label(format!(
                "{} V{} ·",
                if self.playing { "Playing" } else { "Viewing" },
                version(&self.p)
            )));
        }
        if let Some((r, _, _, start)) = &self.preparing {
            d = d
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(TEXT))
                        .child(format!(
                            "{} · Preparing playback · {}s",
                            r.title,
                            start.elapsed().as_secs()
                        )),
                )
                .child(div().flex_1());
        } else if let Some(j) = &self.job {
            let t = j.started.elapsed().as_secs();
            d = d
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(TEXT))
                        .child(format!(
                            "{}  {}:{:02}",
                            if j.variant.is_empty() {
                                &j.request.title
                            } else {
                                &j.variant
                            },
                            t / 60,
                            t % 60
                        )),
                )
                .child(label(j.stage.clone()).flex_1().truncate());
            if let Some((n, total)) = j.progress {
                d = d.child(label(format!("{n} / {total} {}", j.units))).child(
                    div()
                        .w(px(88.))
                        .h(px(5.))
                        .rounded_full()
                        .overflow_hidden()
                        .bg(rgb(LINE))
                        .child(
                            div()
                                .h_full()
                                .rounded_full()
                                .w(relative(n as f32 / total as f32))
                                .bg(rgb(SIGNAL)),
                        ),
                );
            }
            if j.advanced.elapsed().as_secs() >= 15 {
                d = d.child(label(format!(
                    "Last update {}s ago",
                    j.advanced.elapsed().as_secs()
                )));
            }
            if !j.commit && !j.cancel {
                d = d.child(
                    danger(cx, "Cancel", A::Cancel)
                        .text_size(px(12.))
                        .px_2()
                        .py_0p5(),
                );
            }
        } else {
            if self.failed {
                d = d.child(div().w(px(6.)).h(px(6.)).rounded_full().flex_none().bg(rgb(DANGER)));
            }
            d = d.child(
                div()
                    .flex_1()
                    .truncate()
                    .text_size(px(12.))
                    .text_color(rgb(if self.failed { DANGER } else { MUTED }))
                    .child(self.message.clone()),
            );
            if self.reopen {
                d = d.child(
                    secondary(cx, "Reopen", A::Reopen)
                        .text_size(px(12.))
                        .px_2()
                        .py_0p5(),
                );
            }
            if self.repair.is_some() {
                d = d
                    .child(
                        secondary(cx, "Recover copy", A::Recover)
                            .text_size(px(12.))
                            .px_2()
                            .py_0p5(),
                    )
                    .child(
                        secondary(cx, "Reimport", A::Reimport)
                            .text_size(px(12.))
                            .px_2()
                            .py_0p5(),
                    );
            }
            if self.retry.is_some() {
                d = d.child(
                    secondary(cx, "Retry", A::Retry)
                        .text_size(px(12.))
                        .px_2()
                        .py_0p5(),
                );
                if self.message.contains("Qwen") || self.message.contains("worker") {
                    d = d.child(
                        secondary(cx, "Change worker", A::ChangeWorker)
                            .text_size(px(12.))
                            .px_2()
                            .py_0p5(),
                    );
                }
            }
            if self.output.is_some() && self.output_is_dir {
                d = d.child(
                    secondary(cx, "Open campaign", A::Show(false))
                        .text_size(px(12.))
                        .px_2()
                        .py_0p5(),
                );
            } else if self.output.is_some() {
                d = d
                    .child(
                        secondary(cx, "Play export", A::Show(true))
                            .text_size(px(12.))
                            .px_2()
                            .py_0p5(),
                    )
                    .child(
                        secondary(cx, "Show in folder", A::Show(false))
                            .text_size(px(12.))
                            .px_2()
                            .py_0p5(),
                    );
            }
            if self.failed {
                d = d.child(
                    btn(cx, "Dismiss", A::Dismiss)
                        .text_size(px(12.))
                        .text_color(rgb(MUTED))
                        .px_2()
                        .py_0p5(),
                );
            }
        }
        d.child(
            btn(cx, "Details", A::Panel(P::Details))
                .text_size(px(12.))
                .text_color(rgb(MUTED))
                .px_2()
                .py_0p5()
                .when(self.panel == P::Details, pill_active),
        )
    }
}

impl Render for Studio {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let loaded = !self.p.is_null();
        let idle = !self.busy();
        let wide = wide_view(w);
        let inspector = if wide { 336. } else { 304. };
        let show = self.mode == 0 && (self.panel != P::Moments || loaded && (wide || self.drawer));
        let mut root = col()
            .gap_0()
            .size_full()
            .bg(rgb(BASE))
            .text_color(rgb(TEXT))
            .text_size(px(14.))
            .when_some(self.focus.as_ref(), |d, f| d.track_focus(f))
            .on_key_down(cx.listener(Self::key))
            .on_drop(cx.listener(|s, p: &ExternalPaths, _, cx| {
                let r = s.open(p.paths().to_vec());
                s.report(r);
                cx.notify()
            }));
        if self.timing {
            let action = self.action_at.take();
            let seek = self.presented.take();
            let busy = self.busy();
            root = root.child(
                canvas(
                    |_, _, _| (),
                    move |_, _, _, _| {
                        for (name, at) in [("action", action), ("seek", seek)] {
                            if let Some(time) = at {
                                eprintln!(
                                    "botcut-perf {name} {} busy={busy}",
                                    time.elapsed().as_micros()
                                )
                            }
                        }
                    },
                )
                .absolute()
                .size(px(1.)),
            );
        }
        if let Some(c) = &self.confirm {
            return root.child(self.confirmation(c, cx));
        }
        if let Some(kind) = self.inline_prompt {
            let (title, hint) = match kind {
                InlinePrompt::Correct(_, _) => (
                    "Correct word spelling",
                    "Updates the transcript & captions in-place. Press Enter to save.",
                ),
                InlinePrompt::Terms => (
                    "Product spellings",
                    "Space-separated names (e.g. BotCut GigaStreamer). Only capitalization changes.",
                ),
                InlinePrompt::Preset => (
                    "Save editing preset",
                    "Name this local style & export preset (up to 32 characters).",
                ),
            };
            return root.child(
                col().size_full().justify_center().items_center().child(
                    col()
                        .w(px(430.))
                        .p_5()
                        .gap_3()
                        .rounded_xl()
                        .bg(rgb(CHROME))
                        .border_1()
                        .border_color(rgb(BORDER))
                        .child(
                            div()
                                .text_size(px(18.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(TEXT))
                                .child(title),
                        )
                        .child(label(hint))
                        .child(self.field_view(6, w, cx))
                        .child(
                            row()
                                .justify_end()
                                .gap_2()
                                .pt_1()
                                .child(secondary(cx, "Cancel", A::InlineCancel))
                                .child(primary(cx, "Save", A::InlineSubmit)),
                        ),
                ),
            );
        }
        if self.mode != 2 {
            let mut h = bar()
                .gap_2()
                .border_b_1()
                .border_color(rgb(LINE))
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(TEXT))
                        .child("BotCut"),
                );
            if idle && loaded {
                h = h
                    .child(div().w(px(1.)).h(px(16.)).bg(rgb(LINE)))
                    .child(
                        secondary(cx, "Open", A::Prompt(Prompt::Open))
                            .text_size(px(12.))
                            .px_2()
                            .py_0p5(),
                    )
                    .child(div().w(px(1.)).h(px(16.)).bg(rgb(LINE)));
            }
            h = h.child(
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(MUTED))
                    .child(txt(&self.p["title"]).to_owned()),
            );
            if loaded {
                let ver_active = self.panel == P::Versions;
                let ver_btn = div()
                    .id("header-version-pill")
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_1p5()
                    .tab_index(0)
                    .focus_visible(|d| d.bg(rgb(0x304e91)).text_color(rgb(TEXT)).underline())
                    .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                        if e.keystroke.key == "enter" || e.keystroke.key == "space" {
                            cx.stop_propagation();
                            s.act(A::Panel(P::Versions), cx);
                        }
                    }))
                    .px_2p5()
                    .py_1()
                    .rounded_md()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .bg(rgb(if ver_active { ACTIVE } else { RAISED }))
                    .border_1()
                    .border_color(rgb(if ver_active { SIGNAL_BORDER } else { BORDER }))
                    .text_color(rgb(TEXT))
                    .hover(|d| d.bg(rgb(if ver_active { ACTIVE } else { LINE })))
                    .child(
                        div()
                            .w(px(6.))
                            .h(px(6.))
                            .rounded_full()
                            .bg(rgb(if self.playing { SUCCESS } else { MUTED })),
                    )
                    .child(format!("V{} ▾", version(&self.p)))
                    .on_click(cx.listener(|s, _, w, cx| {
                        w.focus(s.focus.as_ref().unwrap(), cx);
                        s.act(A::Panel(P::Versions), cx);
                    }));
                h = h.child(ver_btn);
            }
            if idle && !self.undo.is_empty() {
                h = h.child(btn(cx, "Undo", A::Undo(false)).text_size(px(12.)));
            }
            if idle && !self.redo.is_empty() {
                h = h.child(btn(cx, "Redo", A::Undo(true)).text_size(px(12.)));
            }
            root = root.child(
                h.child(
                    btn(cx, "Settings", A::Panel(P::Settings))
                        .text_size(px(12.))
                        .text_color(rgb(if self.panel == P::Settings {
                            TEXT
                        } else {
                            MUTED
                        }))
                        .when(self.panel == P::Settings, pill_active),
                )
                .child(
                    btn(cx, "?", A::Panel(P::Keys))
                        .text_size(px(12.))
                        .px_2()
                        .text_color(rgb(if self.panel == P::Keys { TEXT } else { MUTED }))
                        .when(self.panel == P::Keys, pill_active),
                ),
            );
        }

        let width = f32::from(w.viewport_size().width) - if show { inspector } else { 0. };
        let mut preview = col().gap_0().flex_1().min_h_0();
        let mut picture = div()
            .relative()
            .flex()
            .flex_1()
            .min_h_0()
            .items_center()
            .justify_center()
            .bg(rgb(0x090a0c))
            .overflow_hidden();

        if let Some(frame) = &self.frame {
            let size = frame.size(0);
            let aspect = size.width.0 as f32 / size.height.0.max(1) as f32;
            let h = f32::from(self.viewport.height).min(f32::from(self.viewport.width) / aspect);
            let headline = txt(&self.p["story"]["headline"]).trim();
            let brand_name = txt(&self.p["story"]["brand_name"]).trim();
            let has_header = !headline.is_empty() || !brand_name.is_empty();
            let redact = self.p["story"]["screen"]["redact"] == true;
            let studio_frame = aspect > 1.0
                && !redact
                && (self.p["story"]["screen"]["studio"] == true
                    || (txt(&self.p["story"]["mode"]) == "demo" && (self.burn || has_header)));

            let view = cx.entity().downgrade();
            picture = picture.on_children_prepainted(move |bounds, _, cx| {
                if let Some(first) = bounds.first() {
                    let b = *first;
                    let size = b.size;
                    let _ = view.update(cx, |v, cx| {
                        v.video_bounds = b;
                        if v.viewport != size {
                            v.viewport = size;
                            cx.notify()
                        }
                    });
                }
            });

            // Video layer wrapped in size_full container so bounds.first() always measures full viewport
            let video_stage = if studio_frame && h > 40. {
                let frame_w = h * aspect;
                let pad_x = frame_w * 0.022;
                let pad_top = h * if has_header { 0.072 } else { 0.025 };
                let pad_bot = h * if self.burn { 0.105 } else { 0.030 };
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .w(px(frame_w))
                            .h(px(h))
                            .bg(rgb(0x0d0d0f))
                            .pl(px(pad_x))
                            .pr(px(pad_x))
                            .pt(px(pad_top))
                            .pb(px(pad_bot))
                            .child(
                                div()
                                    .size_full()
                                    .bg(rgb(0x0d0d0f))
                                    .border_1()
                                    .border_color(rgb(0x2a2a2e))
                                    .child(
                                        img(ImageSource::Render(frame.clone()))
                                            .size_full()
                                            .object_fit(ObjectFit::Contain),
                                    ),
                            ),
                    )
            } else {
                div().size_full().child(
                    img(ImageSource::Render(frame.clone()))
                        .size_full()
                        .object_fit(ObjectFit::Contain),
                )
            };
            picture = picture.child(video_stage);

            let mut overlay = div()
                .absolute()
                .w(px(h * aspect))
                .h(px(h))
                .flex()
                .items_center()
                .justify_center();

            // Live Swiss Top Editorial Headline / Brand Bar preview (matches MP4 export 1:1)
            if has_header && h > 40. {
                let bar_h = (h * 0.068).max(20.);
                let font_px = (bar_h * 0.48).clamp(11., 28.);
                let header_bar = row()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h(px(bar_h))
                    .px_3()
                    .bg(rgba(0x0d0d0fee))
                    .text_size(px(font_px))
                    .when(brand_name.is_empty(), |el| el.justify_center())
                    .when(!brand_name.is_empty(), |el| {
                        el.child(
                            div()
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0xffffff))
                                .child(brand_name.to_string()),
                        )
                        .child(div().flex_1())
                    })
                    .when(!headline.is_empty(), |el| {
                        el.child(
                            div()
                                .text_color(rgb(0xe8e8ec))
                                .child(headline.to_string()),
                        )
                    });
                overlay = overlay.child(header_bar);
            }

            if self.guides > 0 && self.mode != 2 {
                let guide_el = match self.guides {
                    1 => div()
                        .absolute()
                        .top(relative(0.1))
                        .left(relative(0.1))
                        .size(relative(0.8))
                        .border_1()
                        .border_color(rgba(0xffffff88))
                        .child(label("16:9 safe").p_1()),
                    2 => {
                        let vw = (h * 9. / 16.).min(h * aspect);
                        div()
                            .absolute()
                            .w(px(vw))
                            .h(px(h))
                            .border_1()
                            .border_color(rgba(0x8af5b4bb))
                            .child(label("9:16 vertical").p_1())
                    }
                    _ => {
                        let sw = h.min(h * aspect);
                        div()
                            .absolute()
                            .w(px(sw))
                            .h(px(h))
                            .border_1()
                            .border_color(rgba(0x8de3ffbb))
                            .child(label("1:1 square").p_1())
                    }
                };
                overlay = overlay.child(guide_el);
            }

            if self.mode == 2 {
                overlay = overlay.child(
                    div()
                        .absolute()
                        .top_2()
                        .right_2()
                        .bg(rgba(0x121210cc))
                        .rounded_md()
                        .child(secondary(cx, "Exit Clean (Esc)", A::Focus).text_size(px(12.))),
                );
            }

            if self.caption {
                let style = txt(&self.p["story"]["caption_style"]);
                let bold = matches!(style, "bold" | "words");
                let cap_px = (h * if bold { 0.052 } else { 0.044 }).clamp(12., 34.);
                let accent_hex = match txt(&self.p["story"]["accent"]) {
                    "mint" => 0x8af5b4,
                    "sky" => 0x8de3ff,
                    "gold" => 0xffd500,
                    _ if bold => 0xffd500,
                    _ => 0xffffff,
                };
                // Aspect-aware caption bottom margins matching export.rs:180-188
                let cap_bottom = if aspect < 0.99 {
                    0.16
                } else if (aspect - 1.0).abs() <= 0.01 {
                    0.10
                } else if has_header {
                    0.032
                } else {
                    0.065
                };
                if let Some(cue) = list(&self.p["story"]["cues"])
                    .iter()
                    .find(|c| num(&c["start"]) <= self.time && num(&c["end"]) > self.time)
                {
                    let mut cap_box = row()
                        .flex_wrap()
                        .justify_center()
                        .gap_1()
                        .absolute()
                        .bottom(relative(cap_bottom))
                        .max_w(relative(0.86))
                        .px_2()
                        .py_0p5()
                        .rounded_sm()
                        .bg(rgba(0x0d0d0fcc))
                        .text_size(px(cap_px))
                        .font_weight(FontWeight::BOLD);

                    if style == "words" {
                        // Index-based karaoke word matching mirroring export.rs:248-277
                        let phrase_words: Vec<&str> =
                            txt(&cue["text"]).split_whitespace().collect();
                        let cue_start = num(&cue["start"]);
                        let cue_end = num(&cue["end"]);
                        let matching: Vec<&Value> = list(&self.p["story"]["word_cues"])
                            .iter()
                            .filter(|w| {
                                let mid = (num(&w["start"]) + num(&w["end"])) * 0.5;
                                mid >= cue_start - 0.01 && mid <= cue_end + 0.01
                            })
                            .collect();
                        if !matching.is_empty() {
                            let tokens: Vec<&str> = if matching.len() == phrase_words.len() {
                                phrase_words
                            } else {
                                matching.iter().map(|w| txt(&w["text"])).collect()
                            };
                            let active_idx = matching.iter().enumerate().position(|(idx, w)| {
                                let ws = num(&w["start"]);
                                let next_s = matching
                                    .get(idx + 1)
                                    .map(|nw| num(&nw["start"]))
                                    .unwrap_or(cue_end);
                                let we = next_s.max(num(&w["end"]));
                                self.time >= ws && self.time < we
                            });
                            for (wi, tok) in tokens.iter().enumerate() {
                                let is_active = active_idx == Some(wi);
                                cap_box = cap_box.child(
                                    div()
                                        .text_color(rgb(if is_active {
                                            accent_hex
                                        } else {
                                            0xffffff
                                        }))
                                        .child(tok.to_string()),
                                );
                            }
                        } else {
                            // Keep non-active text white in Words mode
                            cap_box = cap_box
                                .text_color(rgb(0xffffff))
                                .child(txt(&cue["text"]).to_owned());
                        }
                    } else {
                        cap_box = cap_box
                            .text_color(rgb(accent_hex))
                            .child(txt(&cue["text"]).to_owned());
                    }
                    overlay = overlay.child(cap_box);
                }
            }

            if self.mask_draw {
                let vb = self.video_bounds;
                let norm_pt = move |pos: Point<Pixels>| -> [f32; 2] {
                    let ox = f32::from(vb.origin.x)
                        + (f32::from(vb.size.width) - h * aspect).max(0.) * 0.5;
                    let oy =
                        f32::from(vb.origin.y) + (f32::from(vb.size.height) - h).max(0.) * 0.5;
                    [
                        ((f32::from(pos.x) - ox) / (h * aspect).max(1.)).clamp(0., 1.),
                        ((f32::from(pos.y) - oy) / h.max(1.)).clamp(0., 1.),
                    ]
                };
                let mut mask_layer = div()
                    .absolute()
                    .inset_0()
                    .cursor_crosshair()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                            let pt = norm_pt(e.position);
                            s.mask_drag = Some((pt, pt));
                            cx.notify()
                        }),
                    )
                    .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, _, cx| {
                        if let Some((start, _)) = s.mask_drag {
                            s.mask_drag = Some((start, norm_pt(e.position)));
                            cx.notify()
                        }
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(move |s, e: &MouseUpEvent, _, cx| {
                            if let Some((a, _)) = s.mask_drag.take() {
                                let b = norm_pt(e.position);
                                let rect = [
                                    (a[0].min(b[0]) * 10000.).round() as u32,
                                    (a[1].min(b[1]) * 10000.).round() as u32,
                                    (a[0].max(b[0]) * 10000.).round() as u32,
                                    (a[1].max(b[1]) * 10000.).round() as u32,
                                ];
                                let r = s.add_canvas_mask(rect);
                                s.report(r);
                                cx.notify()
                            }
                        }),
                    );
                if let Some((a, b)) = self.mask_drag {
                    let l = a[0].min(b[0]);
                    let t = a[1].min(b[1]);
                    let rw = (a[0] - b[0]).abs();
                    let rh = (a[1] - b[1]).abs();
                    mask_layer = mask_layer.child(
                        div()
                            .absolute()
                            .left(relative(l))
                            .top(relative(t))
                            .w(relative(rw))
                            .h(relative(rh))
                            .bg(rgba(0x000000bb))
                            .border_2()
                            .border_color(rgb(DANGER)),
                    );
                }
                overlay = overlay.child(mask_layer).child(
                    row()
                        .absolute()
                        .top_2()
                        .gap_2()
                        .px_3()
                        .py_1()
                        .rounded_full()
                        .bg(rgba(0x1b1b18ee))
                        .border_1()
                        .border_color(rgb(DANGER))
                        .child(div().w(px(6.)).h(px(6.)).rounded_full().bg(rgb(DANGER)))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(TEXT))
                                .child("Mask mode · Drag to redact · Esc to exit"),
                        )
                        .child(
                            secondary(cx, "Exit", A::MaskMode)
                                .text_size(px(11.))
                                .px_2()
                                .py_0p5(),
                        ),
                );
            }

            picture = picture.child(overlay);
        } else if !loaded && idle {
            let recents: Vec<String> = list(&self.preferences["recents"])
                .iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect();
            let mut home = col()
                .items_center()
                .gap_4()
                .w_full()
                .max_w(px(640.))
                .px_4()
                .child(
                    col()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_size(px(22.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(TEXT))
                                .child("BotCut Studio"),
                        )
                        .child(label("Drop recordings or a BotCut project anywhere"))
                        .child(
                            row()
                                .gap_2()
                                .pt_1()
                                .child(primary(cx, "Open recording", A::Prompt(Prompt::Open)))
                                .child(secondary(cx, "Open project", A::Prompt(Prompt::Project))),
                        )
                        .child(
                            btn(
                                cx,
                                format!("Transcription: {} · Change", self.route_label()),
                                A::Panel(P::Settings),
                            )
                            .text_size(px(12.))
                            .text_color(rgb(MUTED))
                            .px_2()
                            .py_0p5(),
                        ),
                );
            if !recents.is_empty() || !self.draft_items.is_empty() {
                let mut cols = row().items_stretch().gap_4().w_full();
                if !recents.is_empty() {
                    let mut rcol = col()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .gap_1()
                        .p_3()
                        .rounded_lg()
                        .bg(rgb(CHROME))
                        .border_1()
                        .border_color(rgb(BORDER))
                        .child(
                            div()
                                .pb_1()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(MUTED))
                                .child("Recent projects"),
                        );
                    for (i, path_str) in recents.iter().take(5).enumerate() {
                        rcol = rcol.child(list_row_btn(cx, recent_name(path_str), A::OpenRecent(i)));
                    }
                    cols = cols.child(rcol);
                }
                let mut dcol = col()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .gap_1()
                    .p_3()
                    .rounded_lg()
                    .bg(rgb(CHROME))
                    .border_1()
                    .border_color(rgb(BORDER))
                    .child(
                        row()
                            .pb_1()
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(MUTED))
                                    .child("Background drafts"),
                            )
                            .child(
                                btn(cx, "Refresh", A::RefreshDrafts)
                                    .text_size(px(12.))
                                    .text_color(rgb(MUTED))
                                    .px_1p5()
                                    .py_0p5(),
                            ),
                    );
                if self.draft_items.is_empty() {
                    dcol = dcol.child(label("No drafts in ~/Videos/BotCut/Drafts"));
                } else {
                    for (i, item) in self.draft_items.iter().take(5).enumerate() {
                        if item.path.is_some() {
                            dcol = dcol.child(list_row_btn(
                                cx,
                                format!("{} · {}", item.status, item.name),
                                A::OpenDraft(i),
                            ));
                        } else {
                            dcol = dcol.child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(MUTED))
                                    .truncate()
                                    .child(format!(
                                        "{} · {} ({})",
                                        item.status, item.name, item.detail
                                    )),
                            );
                        }
                    }
                }
                cols = cols.child(dcol);
                home = home.child(cols);
            }
            picture = picture.child(home);
        } else {
            picture = picture.child(label(if self.failed {
                "Preview unavailable"
            } else {
                "Preparing preview…"
            }));
        }

        preview = preview.child(picture);

        if loaded && self.mode != 2 {
            let len = duration(&self.p).max(0.001);
            let timeline_shots = list(&self.p["timeline"]);
            let mut track = div()
                .relative()
                .w_full()
                .h(px(28.))
                .rounded_sm()
                .overflow_hidden()
                .bg(rgb(0x1f1f1b));
            for (idx, s) in timeline_shots.iter().enumerate() {
                let start = num(&s["timeline_start"]);
                let end = num(&s["timeline_end"]);
                let is_active = self.time >= start && self.time < end;
                let is_selected = self.selected == Some(idx);
                let is_broll = txt(&s["kind"]) == "broll";
                let seg_bg = if is_selected {
                    0x2b416c
                } else if is_active {
                    0x26344d
                } else if is_broll {
                    0x24362c
                } else {
                    0x2d2d28
                };
                let left_frac = (start / len).clamp(0., 1.) as f32;
                let width_frac = ((end - start) / len).clamp(0.004, 1.) as f32;
                let mut seg_box = div()
                    .absolute()
                    .top_0()
                    .left(relative(left_frac))
                    .w(relative(width_frac))
                    .h_full()
                    .bg(rgb(seg_bg))
                    .border_r_1()
                    .border_color(rgb(BASE))
                    .overflow_hidden();
                if let Some(clip_obj) = list(&self.p["clips"])
                    .iter()
                    .find(|c| c["id"] == s["audio_clip_id"])
                {
                    let wf = list(&clip_obj["waveform"]);
                    let cdur = num(&clip_obj["duration"]).max(0.01);
                    if !wf.is_empty() {
                        let bars = ((width_frac * 64.0).round() as usize).clamp(4, 40);
                        let ss = num(&s["source_start"]);
                        let se = num(&s["source_end"]);
                        let mut wf_row = div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_end()
                            .gap_px()
                            .px_0p5()
                            .pb_0p5();
                        for b in 0..bars {
                            let t_src = ss + (se - ss) * (b as f64 + 0.5) / bars as f64;
                            let wi = ((t_src / cdur) * wf.len() as f64) as usize;
                            let amp = wf.get(wi).map(num).unwrap_or(0.0).clamp(0.08, 1.0) as f32;
                            wf_row = wf_row.child(
                                div()
                                    .flex_1()
                                    .h(relative(amp * 0.72))
                                    .bg(rgba(if is_active { 0x86b3ef55 } else { 0xbcb9b133 })),
                            );
                        }
                        seg_box = seg_box.child(wf_row);
                    }
                }
                seg_box = seg_box.child(
                    div()
                        .relative()
                        .px_1()
                        .pt_0p5()
                        .text_size(px(10.))
                        .text_color(rgb(if is_active { TEXT } else { MUTED }))
                        .truncate()
                        .child(format!("{} · {:.1}s", idx + 1, end - start)),
                );
                track = track.child(seg_box);
            }
            track = track
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .h_full()
                        .w(relative((self.time / len).clamp(0., 1.) as f32))
                        .bg(rgba(0x7393ff26)),
                )
                .when_some(self.hover_time, |d, ht| {
                    d.child(
                        div()
                            .absolute()
                            .top_0()
                            .left(relative((ht / len).clamp(0., 1.) as f32))
                            .w(px(1.))
                            .h_full()
                            .bg(rgba(0xffffff66)),
                    )
                })
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left(relative((self.time / len).clamp(0., 1.) as f32))
                        .w(px(2.))
                        .h_full()
                        .bg(rgb(SIGNAL)),
                );
            let sb = self.scrub_bounds;
            let position = move |x: Pixels| {
                let (origin_x, track_w) = if f32::from(sb.size.width) > 10. {
                    (f32::from(sb.origin.x), f32::from(sb.size.width))
                } else {
                    (12., (width - 24.).max(1.))
                };
                ((f32::from(x) - origin_x) / track_w.max(1.)).clamp(0., 1.) as f64 * len
            };
            let scrub_view = cx.entity().downgrade();
            let scrub = div()
                .id("scrub-bar")
                .px_3()
                .py_1p5()
                .cursor_pointer()
                .on_hover(cx.listener(|s, hovered: &bool, _, cx| {
                    if !*hovered && s.hover_time.is_some() {
                        s.hover_time = None;
                        cx.notify();
                    }
                }))
                .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, _, cx| {
                    s.hover_time = Some(position(e.position.x));
                    cx.notify()
                }))
                .child(
                    div()
                        .on_children_prepainted(move |bounds, _, cx| {
                            if let Some(first) = bounds.first().copied() {
                                let _ = scrub_view.update(cx, |v, _| {
                                    v.scrub_bounds = first;
                                });
                            }
                        })
                        .child(track),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                        s.scrub = true;
                        s.last_seek = Instant::now();
                        s.seek(position(e.position.x));
                        cx.notify()
                    }),
                )
                .on_mouse_move_all({
                    let f = cx.listener(move |s, e: &MouseMoveEvent, _, cx| {
                        if s.scrub
                            && e.pressed_button == Some(MouseButton::Left)
                            && s.last_seek.elapsed() >= Duration::from_millis(65)
                        {
                            s.last_seek = Instant::now();
                            s.seek(position(e.position.x));
                            cx.notify()
                        }
                    });
                    move |e, phase, _, w, cx| {
                        if phase == DispatchPhase::Bubble {
                            f(e, w, cx)
                        }
                    }
                })
                .on_mouse_up_all({
                    let f = cx.listener(move |s, e: &MouseUpEvent, _, cx| {
                        if s.scrub {
                            s.scrub = false;
                            s.seek(position(e.position.x));
                            cx.notify()
                        }
                    });
                    move |e, phase, _, w, cx| {
                        if phase == DispatchPhase::Bubble && e.button == MouseButton::Left {
                            f(e, w, cx)
                        }
                    }
                });

            let compact = width < 520.;
            let tight = width < 440.;
            let guide_label = match self.guides {
                1 => "16:9",
                2 => "9:16",
                3 => "1:1",
                _ => "Guides",
            };
            let time_str = if tight {
                clock(self.time)
            } else if let Some(ht) = self.hover_time.filter(|_| !compact) {
                format!("{} / {} · {}", clock(self.time), clock(len), clock(ht))
            } else {
                format!("{} / {}", clock(self.time), clock(len))
            };
            let ctrl_text = px(if tight { 11. } else { 12. });
            let r = bar()
                .when(tight, |d| d.px_2().gap_1())
                .when(!tight, |d| d.gap_1p5())
                .border_t_1()
                .border_color(rgb(LINE))
                .child(
                    secondary(
                        cx,
                        if compact {
                            if self.playing { "❚❚" } else { "▶" }
                        } else if self.playing {
                            "Pause"
                        } else {
                            "Play"
                        },
                        A::Play,
                    )
                    .min_w(px(if tight {
                        28.
                    } else if compact {
                        32.
                    } else {
                        58.
                    }))
                    .when(tight, |d| d.px_1p5())
                    .when(!tight, |d| d.px_2()),
                )
                .child(
                    div()
                        .font_family("JetBrains Mono")
                        .text_size(ctrl_text)
                        .text_color(rgb(MUTED))
                        .whitespace_nowrap()
                        .min_w(px(if tight {
                            44.
                        } else if compact {
                            88.
                        } else {
                            104.
                        }))
                        .child(time_str),
                )
                .child(
                    btn(
                        cx,
                        if self.muted { "Unmute" } else { "Mute" },
                        A::Mute,
                    )
                    .text_size(ctrl_text)
                    .when(tight, |d| d.px_1p5())
                    .when(!tight, |d| d.px_2())
                    .when(self.muted, pill_active),
                )
                .child(
                    btn(cx, "CC", A::Caption)
                        .text_size(ctrl_text)
                        .when(tight, |d| d.px_1p5())
                        .when(!tight, |d| d.px_2())
                        .when(self.caption, pill_active),
                )
                .when(!tight || width >= 350. || self.guides > 0, |d| {
                    d.child(
                        btn(cx, guide_label, A::Guides)
                            .text_size(ctrl_text)
                            .when(tight, |d| d.px_1p5())
                            .when(!tight, |d| d.px_2())
                            .when(self.guides > 0, pill_active),
                    )
                })
                .child(
                    btn(cx, if self.mode == 0 { "Focus" } else { "Clean" }, A::Focus)
                        .text_size(ctrl_text)
                        .when(tight, |d| d.px_1p5())
                        .when(!tight, |d| d.px_2()),
                )
                .when(self.selected.is_some() && self.panel != P::Moments, |d| {
                    d.child(
                        secondary(cx, "End loop", A::LoopOff)
                            .text_size(ctrl_text)
                            .when(tight, |d| d.px_1p5())
                            .when(!tight, |d| d.px_2()),
                    )
                })
                .child(div().flex_1())
                .when(!show, |d| {
                    d.child(
                        secondary(cx, "Moments", A::Panel(P::Moments))
                            .text_size(ctrl_text)
                            .when(tight, |d| d.px_1p5())
                            .when(!tight, |d| d.px_2()),
                    )
                    .child(
                        secondary(
                            cx,
                            if compact { "Brief" } else { "Edit brief" },
                            A::Panel(P::Brief),
                        )
                        .text_size(ctrl_text)
                        .when(tight, |d| d.px_1p5())
                        .when(!tight, |d| d.px_2()),
                    )
                })
                .when(
                    idle && (!show || !matches!(self.panel, P::Brief | P::Export | P::Settings)),
                    |d| {
                        d.child(
                            primary(
                                cx,
                                if compact {
                                    "Export".into()
                                } else {
                                    format!("Export V{}", version(&self.p))
                                },
                                A::Panel(P::Export),
                            )
                            .when(tight, |d| d.text_size(px(12.)).px_2().min_w(px(56.)))
                            .when(!tight, |d| {
                                d.min_w(px(if compact { 64. } else { 88. }))
                            }),
                        )
                    },
                );
            preview = preview.child(scrub).child(r);
        }

        root = root.child(
            row()
                .gap_0()
                .items_stretch()
                .flex_1()
                .min_h_0()
                .child(preview)
                .when(show, |d| d.child(self.rail(w, inspector, cx))),
        );
        if self.mode != 2 || !idle || self.failed || self.output.is_some() || self.retry.is_some() {
            root = root.child(self.footer(cx));
        }
        root
    }
}
