use super::*;
use Intent as A;
use Panel as P;
const CHROME: u32 = 0x1b1b18;
const BASE: u32 = 0x121210;
const BORDER: u32 = 0x3e3d37;
const MUTED: u32 = 0xbcb9b1;
const TEXT: u32 = 0xf2f1ed;
const ACTIVE: u32 = 0x1e2e4a;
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
fn bar() -> Div {
    row().px_3().py_2().flex_none().bg(rgb(CHROME))
}
fn btn(cx: &Context<Studio>, text: impl Into<SharedString>, a: Intent) -> Stateful<Div> {
    let text = text.into();
    div()
        .id(SharedString::from(format!("{a:?}-{text}")))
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
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(|d| d.bg(rgb(BORDER)).text_color(rgb(TEXT)))
        .active(|d| d.bg(rgb(ACTIVE)))
        .child(text)
        .on_click(cx.listener(move |s, _, w, cx| {
            w.focus(s.focus.as_ref().unwrap(), cx);
            s.act(a, cx)
        }))
}
fn primary(cx: &Context<Studio>, text: impl Into<SharedString>, a: Intent) -> Stateful<Div> {
    btn(cx, text, a).bg(rgb(TEXT)).text_color(rgb(BASE))
}
fn clip(s: &str, n: usize) -> String {
    if s.chars().count() > n {
        format!("{}…", s.chars().take(n).collect::<String>())
    } else {
        s.into()
    }
}
impl Studio {
    fn rail(&self, w: &Window, width: f32, cx: &Context<Self>) -> Div {
        let p = &self.p;
        let story = &p["story"];
        let idle = !self.busy();
        let mut body = col().px_3().pb_3().pt_2();
        let mut tabs = row().flex_wrap();
        if self.panel == P::Settings {
            tabs = tabs.child(div().flex_1().child("Settings"));
        } else if !p.is_null() {
            for (panel, title) in [
                (P::Moments, "Moments"),
                (P::Transcript, "Transcript"),
                (P::Brief, "Edit brief"),
            ] {
                tabs = tabs.child(
                    btn(cx, title, A::Panel(panel))
                        .when(self.panel == panel, |d| d.bg(rgb(BORDER))),
                );
            }
        }
        if (self.drawer && !wide_view(w)) || p.is_null() || self.panel != P::Moments {
            tabs = tabs.child(btn(cx, "Close", A::Close))
        }
        let fixed = col().px_3().pt_3().flex_none().child(tabs);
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
                body = body.child(label(format!(
                    "{mode}{target} · {count} moment{}",
                    if count == 1 { "" } else { "s" }
                )));
                if self.message.contains("Same footage") {
                    body = body.child(btn(cx, "Review brief", A::Panel(P::Brief)))
                }
                if !txt(&story["brief"]).is_empty() {
                    body = body.child(clip(txt(&story["brief"]), 140))
                }
                if !txt(&story["rationale"]).is_empty() {
                    body = body.child(label(txt(&story["rationale"]).to_owned()))
                }
                let worker = txt(&story["worker"]);
                if !worker.is_empty() {
                    body = body.child(label(format!("Opening · {worker}")))
                }
                if p["stt_backend"] == "vad" {
                    body = body.child(label("Speech detection only · No transcript available"))
                }
                if let Some(i) = self.compare.filter(|_| idle) {
                    body = body
                        .child(
                            btn(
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
                            .bg(rgb(BORDER)),
                        )
                        .child(label("Switching changes the edit and export target."))
                }
                if !txt(&story["summary"]).is_empty() {
                    body = body.child(label(txt(&story["summary"]).to_owned()));
                }
                let music_name = Path::new(txt(&p["music_path"]))
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_string();
                let broll_count = list(&p["clips"])
                    .iter()
                    .filter(|c| c["role"] == "broll")
                    .count();
                if idle {
                    let mut media_row = row().flex_wrap().child(btn(
                        cx,
                        if broll_count > 0 {
                            format!("Add B-roll… ({broll_count})")
                        } else {
                            "Add B-roll…".into()
                        },
                        A::Prompt(Prompt::Broll),
                    ));
                    if music_name.is_empty() {
                        media_row = media_row.child(btn(
                            cx,
                            "Add music…",
                            A::Prompt(Prompt::Music),
                        ));
                    } else {
                        media_row = media_row
                            .child(btn(cx, "Change music…", A::Prompt(Prompt::Music)))
                            .child(btn(cx, "Remove music", A::ClearMusic));
                    }
                    body = body.child(media_row);
                }
                if !music_name.is_empty() {
                    body = body.child(label(format!(
                        "Music · {} (auto-ducked under speech)",
                        clip(&music_name, 36)
                    )));
                }
                for warning in list(&story["warnings"]) {
                    body = body.child(label(txt(warning).to_string()))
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
                            d.border_l_2().border_color(rgb(0x7393ff))
                        })
                        .p_2()
                        .gap_2()
                        .rounded_md()
                        .cursor_pointer()
                        .when(active, |d| d.bg(rgb(ACTIVE)))
                        .hover(|d| d.bg(rgb(BORDER)))
                        .when(thumb.is_none(), |d| {
                            d.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(72.))
                                    .h(px(44.))
                                    .flex_none()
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
                                    .object_fit(ObjectFit::Contain),
                            )
                        })
                        .child(
                            col()
                                .flex_1()
                                .gap_1()
                                .child(label(format!(
                                    "{}    {} – {}  {}",
                                    i + 1,
                                    clock(num(&s["timeline_start"])),
                                    clock(num(&s["timeline_end"])),
                                    if pinned {
                                        "Pinned"
                                    } else if active && self.playing {
                                        "Playing"
                                    } else {
                                        ""
                                    }
                                )))
                                .child(clip(txt(&s["label"]), 80)),
                        )
                        .on_click(cx.listener(move |s, _, _, cx| s.act(A::Moment(i), cx)));
                    body = body.child(card);
                    if self.selected == Some(i) {
                        body = body.child(
                            row()
                                .flex_wrap()
                                .child(btn(cx, "End loop", A::LoopOff))
                                .when(idle, |d| {
                                    d.child(btn(
                                        cx,
                                        if pinned { "Unpin" } else { "Pin" },
                                        A::Edit(if pinned { "unpin" } else { "pin" }, i),
                                    ))
                                    .child(btn(cx, "Replace", A::Prompt(Prompt::Replace(i))))
                                    .child(btn(cx, "Remove", A::Edit("cut", i)))
                                    .child(
                                        btn(
                                            cx,
                                            if self.mask_draw { "Cancel mask" } else { "Draw mask" },
                                            A::MaskMode,
                                        )
                                        .when(self.mask_draw, |el| el.bg(rgb(ACTIVE))),
                                    )
                                    .when(story["screen"]["redact"] == true, |d| {
                                        d.child(btn(cx, "Clear masks", A::ClearMasks(i)))
                                    })
                                    .when(
                                        s["kind"] != "main",
                                        |d| {
                                            d.child(btn(
                                                cx,
                                                "Original picture",
                                                A::Edit("original", i),
                                            ))
                                        },
                                    )
                                }),
                        );
                        if idle {
                            body = body.child(
                                row()
                                    .flex_wrap()
                                    .child(label("Trim"))
                                    .child(btn(cx, "In -0.2s", A::TrimEdge(i, true, -200)))
                                    .child(btn(cx, "In +0.2s", A::TrimEdge(i, true, 200)))
                                    .child(btn(cx, "Out -0.2s", A::TrimEdge(i, false, -200)))
                                    .child(btn(cx, "Out +0.2s", A::TrimEdge(i, false, 200))),
                            );
                        }
                    }
                }
            }
            P::Transcript => {
                body = body.child(format!(
                    "Editing V{} · Click words to cut or restore",
                    version(p)
                ));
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
                            .hover(|d| d.bg(rgb(BORDER)))
                            .when(!keep, |d| d.text_color(rgb(MUTED)))
                            .when(is_playing, |d| d.border_l_2().border_color(rgb(0x8af5b4)))
                            .when(self.line == Some(i), |d| d.bg(rgb(ACTIVE)))
                            .child(label(format!(
                                "{}   {}{}",
                                clock(num(&l["start"])),
                                if keep { "In cut" } else { "Removed" },
                                if is_playing { " · Playing" } else { "" }
                            )))
                            .child(txt(&l["text"]).to_string())
                            .on_click(cx.listener(move |s, _, _, cx| s.act(A::Line(i), cx))),
                    );
                    if self.line == Some(i) && idle {
                        body = body.child(
                            row()
                                .flex_wrap()
                                .child(btn(
                                    cx,
                                    if keep { "Remove line" } else { "Restore line" },
                                    A::Edit("line", i),
                                ))
                                .when(num(&l["take_count"]) > 1., |d| {
                                    d.child(btn(cx, "Use this take", A::Edit("take", i)))
                                }),
                        );
                        // Inline clickable word pills: click to cut/restore instantly, right-click to correct spelling.
                        let mut pills = row().flex_wrap().gap_1().p_1();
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
                                    .bg(rgb(if cut { 0x2a1f1f } else { 0x262622 }))
                                    .text_color(rgb(if cut { 0x8d7b78 } else { TEXT }))
                                    .when(cut, |d| d.line_through())
                                    .hover(|d| d.bg(rgb(BORDER)))
                                    .child(word_txt)
                                    .on_click(cx.listener(move |s, _, _, cx| s.act(A::Word(i, j), cx)))
                                    .on_mouse_down(
                                        MouseButton::Right,
                                        cx.listener(move |s, _, _, cx| {
                                            s.act(A::Prompt(Prompt::Correct(i, j)), cx)
                                        }),
                                    ),
                            );
                        }
                        if !list(&l["words"]).is_empty() {
                            body = body
                                .child(pills)
                                .child(label("Click word to cut/restore · Right-click to correct spelling"));
                        }
                    }
                }
            }
            P::Brief => {
                let d = &self.draft;
                body = body
                    .child(format!("Editing a draft from V{}", version(p)))
                    .when(!self.advanced, |el| {
                        el.child(label("Creating a cut keeps this version saved."))
                    });
                if !idle {
                    body = body
                        .child(label("Brief locked while processing"))
                        .child(txt(&d["brief"]).to_owned());
                } else if self.asking {
                    body = body
                        .child(btn(cx, "Back to brief", A::Ask))
                        .child(label("Type or dictate with Superwhisper"))
                        .child(self.field_view(3, w, cx))
                        .child(label(
                            "Try “Remove the intro”, “Make it shorter” or “Use dissolves”.",
                        ));
                    let mut routes = row();
                    for (key, name) in [
                        ("local", "Local"),
                        ("huey", "Huey"),
                        ("duey", "Duey"),
                        ("grok", "Grok"),
                    ] {
                        routes = routes.child(
                            btn(cx, name, A::Select("editor", key))
                                .when(d["editor"] == key, |el| el.bg(rgb(ACTIVE))),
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
                        body = body.child(label("Common commands run on this device."))
                    }
                    body=body.child(label("Applies to the displayed cut. Unsaved brief changes stay with this version."));
                } else {
                    if !self.advanced && !self.finishing {
                        body = body
                            .child(row().child(label("Direction")).child(btn(
                                cx,
                                "Ask for an edit",
                                A::Ask,
                            )))
                            .child(self.field_view(0, w, cx));
                        let mut formats = row();
                        for (id, name) in [
                            ("demo", "Demo"),
                            ("update", "Update"),
                            ("cleanup", "Cleanup"),
                        ] {
                            formats = formats.child(
                                btn(cx, name, A::Select("mode", id))
                                    .when(d["mode"] == id, |el| el.bg(rgb(ACTIVE))),
                            );
                        }
                        body = body.child(formats);
                        if d["mode"] != "cleanup" {
                            let mut r = row();
                            for value in ["15", "30", "60", "90"] {
                                r = r.child(
                                    btn(cx, format!("{value}s"), A::Select("limit", value)).when(
                                        !self.custom && d["limit"].as_u64() == value.parse().ok(),
                                        |el| el.bg(rgb(ACTIVE)),
                                    ),
                                );
                            }
                            r = r.child(
                                btn(cx, "Custom", A::Custom)
                                    .when(self.custom, |d| d.bg(rgb(ACTIVE))),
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
                                        .when(!self.valid_limit(), |d| d.text_color(rgb(0xff9592))),
                                )
                                .child(r)
                                .when(self.custom, |d| {
                                    d.child(
                                        row()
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
                            body = body.child(label("Cleanup keeps the full take."))
                        }
                    }
                    body = body.child(
                        row()
                            .child(btn(
                                cx,
                                if self.advanced {
                                    "Back to brief"
                                } else {
                                    "More options"
                                },
                                A::Advanced,
                            ))
                            .child(btn(
                                cx,
                                if self.finishing {
                                    "Back to brief"
                                } else {
                                    "Audio & captions"
                                },
                                A::FinishOptions,
                            )),
                    );
                    if self.finishing {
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
                            let mut choices = row();
                            for &(id, name) in items {
                                choices = choices.child(
                                    btn(cx, name, A::Select(key, id))
                                        .when(d[key] == id, |el| el.bg(rgb(ACTIVE))),
                                );
                            }
                            body = body.child(label(title)).child(choices);
                            if key == "voice" {
                                body = body.child(label(
                                    "Speech reduces background noise before music is mixed.",
                                ))
                            }
                        }
                        body=body.child(label("Words uses recorded word timing when available. Subtitle files keep complete phrases."));
                    }
                    if self.finishing {
                        let mut colors = row();
                        for (id, name) in [
                            ("default", "Default"),
                            ("mint", "Mint"),
                            ("sky", "Sky"),
                            ("gold", "Gold"),
                        ] {
                            colors = colors.child(
                                btn(cx, name, A::Select("accent", id))
                                    .when(d["accent"] == id, |el| el.bg(rgb(ACTIVE))),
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
                            body = body.child(btn(
                                cx,
                                "Add music…",
                                A::Prompt(Prompt::Music),
                            ));
                        } else {
                            body = body
                                .child(label(clip(&music_name, 42)))
                                .child(
                                    row()
                                        .child(btn(
                                            cx,
                                            "Change music…",
                                            A::Prompt(Prompt::Music),
                                        ))
                                        .child(btn(cx, "Remove music", A::ClearMusic)),
                                );
                        }
                        body = body
                            .child(label("Live top headline (optional)"))
                            .child(self.field_view(4, w, cx))
                            .child(label("Brand name (optional)"))
                            .child(self.field_view(5, w, cx));
                        if d["redact"] != "on" {
                            body = body
                                .child(btn(cx, "Product spellings…", A::Prompt(Prompt::Terms)))
                                .child(label(txt(&d["terms"]).to_owned()));
                        }
                    }
                    if self.advanced {
                        body = body
                            .gap_1()
                            .child(label("Reference version (optional)"))
                            .child(self.field_view(2, w, cx));
                        if d["mode"] != "cleanup" {
                            let mut choices = row();
                            for (id, name) in [
                                ("balanced", "Balanced"),
                                ("action", "Action"),
                                ("benefit", "Benefit"),
                                ("all", "Try all"),
                            ] {
                                choices = choices.child(
                                    btn(cx, name, A::Select("strategy", id))
                                        .when(d["strategy"] == id, |el| el.bg(rgb(ACTIVE))),
                                );
                            }
                            body = body.child(label("Opening preference")).child(choices);
                            if d["strategy"] == "all" {
                                body = body.child(label(
                                    "Save up to three distinct cuts. The first opens here.",
                                ))
                            }
                            let mut r = row().flex_wrap();
                            for (id, name) in [
                                ("local", "Local"),
                                ("vision", "Vision AI"),
                                ("auto", "Auto"),
                                ("huey", "Huey"),
                                ("duey", "Duey"),
                            ] {
                                r = r.child(
                                    btn(cx, name, A::Select("ranker", id))
                                        .when(d["ranker"] == id, |el| el.bg(rgb(ACTIVE))),
                                );
                            }
                            body = body
                                .child(label("AI director (Local, Vision VLM, or Qwen4)"))
                                .child(r);
                            let on = d["review"] == "on";
                            body = body.child(
                                btn(
                                    cx,
                                    if on {
                                        "Grok timing review · On"
                                    } else {
                                        "Grok timing review · Off"
                                    },
                                    A::Select("review", if on { "off" } else { "on" }),
                                )
                                .when(on, |el| el.bg(rgb(ACTIVE))),
                            );
                        }
                        let mut controls = row();
                        body = body.child(label("Screen editing"));
                        for (key, name) in [
                            ("frame", "Auto frame"),
                            ("waits", "Trim waits"),
                            ("redact", "Mask private text"),
                        ] {
                            if key == "redact" && (d["redact"] != "on" || d["mode"] != "cleanup") {
                                body = body.child(controls);
                                controls = row();
                            }
                            if key == "frame" && d["redact"] == "on"
                                || key == "waits" && d["mode"] == "cleanup"
                            {
                                continue;
                            }
                            let on = d[key] == "on";
                            controls = controls.child(
                                btn(
                                    cx,
                                    format!("{name} · {}", if on { "On" } else { "Off" }),
                                    A::Select(key, if on { "off" } else { "on" }),
                                )
                                .when(on, |el| el.bg(rgb(ACTIVE))),
                            );
                        }
                        body = body.child(controls);
                        let mut joins = row();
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
                                btn(cx, name, A::Select("transition", id))
                                    .when(id == selected, |el| el.bg(rgb(ACTIVE))),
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
                            body=body.child(label("Local text scan · Full frame. Samples can miss private text. Audio and captions stay unchanged."))
                        }
                    }
                }
            }
            P::Versions => {
                body = body
                    .child("Saved cuts")
                    .child(label("Switching changes which cut you edit and export."));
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
                    if id == version(p) {
                        body = body.child(format!("{title}   Active"))
                    } else if idle {
                        body = body.child(
                            btn(cx, format!("Switch to {title}"), A::Switch(id)).bg(rgb(BORDER)),
                        )
                    }
                    if let name @ ("balanced" | "action" | "benefit") = txt(&v["story"]["strategy"])
                    {
                        body = body.child(label(format!("Opening preference · {name}")))
                    }
                    body = body.child(label(txt(&v["story"]["brief"]).to_string()))
                }
            }
            P::Settings => {
                body = body.child("Transcription for new imports").child(self.route_label()).child(label(
                    "Superwhisper follows its own configuration and may send audio to the cloud.",
                ));
                let mut routes = row();
                for (s, t) in [(false, "On this device"), (true, "Superwhisper")] {
                    routes = routes.child(
                        btn(cx, t, A::Stt(s)).when(s == self.superwhisper, |d| d.bg(rgb(ACTIVE))),
                    )
                }
                body = body.child(routes);
                let def_ranker = self.default_ranker().to_string();
                let mut ai_routes = row().flex_wrap();
                for (id, name) in [
                    ("local", "Local"),
                    ("auto", "Qwen4 Auto"),
                    ("huey", "Huey"),
                    ("duey", "Duey"),
                    ("vision", "Vision AI"),
                ] {
                    ai_routes = ai_routes.child(
                        btn(cx, name, A::DefaultRanker(id))
                            .when(def_ranker == id, |d| d.bg(rgb(ACTIVE))),
                    );
                }
                body = body
                    .child(div().pt_2().child("Default AI director"))
                    .child(label(
                        "Set once here so briefs stay uncluttered. Vision AI reads keyframes.",
                    ))
                    .child(ai_routes);
                if !p.is_null() && idle {
                    body = body
                        .child(div().pt_2().child("Editing preferences"))
                        .child(label(format!(
                            "Learn from the style of V{} on this device?",
                            version(p)
                        )))
                        .child(
                            row()
                                .child(
                                    btn(cx, "Accept", A::Feedback(true))
                                        .when(self.current_vote() == Some(true), |el| {
                                            el.bg(rgb(ACTIVE))
                                        }),
                                )
                                .child(
                                    btn(cx, "Reject", A::Feedback(false))
                                        .when(self.current_vote() == Some(false), |el| {
                                            el.bg(rgb(ACTIVE))
                                        }),
                                ),
                        )
                        .when(self.can_suggest(), |el| {
                            el.child(primary(cx, "Use suggested brief", A::ApplyStyle(None)))
                        })
                        .when(
                            self.preferences["votes"]
                                .as_object()
                                .is_some_and(|o| !o.is_empty()),
                            |el| el.child(btn(cx, "Reset votes", A::Forget(None))),
                        )
                        .child(label("Reuse editing, caption and export settings."))
                        .child(btn(
                            cx,
                            "Save current cut as preset…",
                            A::Prompt(Prompt::Preset),
                        ));
                    for (i, v) in list(&self.preferences["templates"]).iter().enumerate() {
                        body = body.child(
                            row()
                                .child(btn(cx, txt(&v["name"]).to_owned(), A::ApplyStyle(Some(i))))
                                .child(btn(cx, "Remove", A::Forget(Some(i)))),
                        );
                    }
                    body = body
                        .child(btn(cx, "Optimize preview", A::Optimize))
                        .child(label(
                            "Build a local 960 px seek cache. Export uses the full source.",
                        ))
                }
            }
            P::Export => {
                let cues = !list(&story["cues"]).is_empty();
                body = body
                    .child(format!("Export V{} · {}", version(p), clock(duration(p))))
                    .child(label(format!(
                        "MP4 · {} · Original media",
                        self.dimensions()
                    )))
                    .child(label("Suggested destination"))
                    .child(self.suggested().display().to_string())
                    .child(label("Choose the final name and folder when saving."));
                if cues {
                    body = body
                        .child(
                            btn(
                                cx,
                                if self.burn {
                                    "Burn captions · On"
                                } else {
                                    "Burn captions · Off"
                                },
                                A::Burn,
                            )
                            .bg(rgb(BORDER)),
                        )
                        .child(label(if self.burn {
                            "Captions in the video and a separate SRT."
                        } else {
                            "Clean video with a separate SRT."
                        }))
                        .child(label("CC only changes the preview."));
                } else {
                    body = body.child(label("No timed captions · MP4 only"))
                }
                let masked = story["screen"]["redact"] == true;
                if masked {
                    body=body.child(label("Sampled masks can miss private text. Check the full video, audio and subtitles before sharing."))
                    .child(btn(cx,if self.reviewed{"Review confirmed · Undo"}else{"I reviewed this cut"},A::Reviewed));
                }
                if idle && (!masked || self.reviewed) {
                    body = body.child(primary(
                        cx,
                        format!("Save V{} as MP4…", version(p)),
                        A::Prompt(Prompt::Save),
                    )).child(label("Campaign folder · Wide, square and vertical with thumbnails, title cards and draft copy."))
                    .child(btn(cx,"This cut · 3 videos…", A::Prompt(Prompt::Campaign(false))));
                    if !masked {
                        body=body.child(btn(cx,"Campaign · 15 videos…", A::Prompt(Prompt::Campaign(true))))
                            .child(label("15, 30, 60 and 90 second targets plus full cleanup. Locked lines may run longer."));
                    }
                }
            }
            P::Details => {
                body = body.child("Activity").child(self.message.clone());
                if let Some(j) = &self.job {
                    body = body
                        .child(j.stage.clone())
                        .child(label(j.request.project.display().to_string()))
                }
                if !p.is_null() {
                    body = body
                        .child(label(self.file.display().to_string()))
                        .child(format!("Transcript · {}", txt(&p["stt_backend"])))
                        .child(format!("Opening · {}", txt(&story["worker"])))
                        .child(label(txt(&p["sync_warning"]).to_owned()))
                }
            }
            P::Keys => {
                for s in [
                    "Space / K    Play or pause",
                    "←  →    Seek ±2s (Shift ±0.1s)",
                    ",  .    Step ±0.1s · H / L ±5s",
                    "P / Del    Pin or remove moment",
                    "X    Draw privacy mask on video",
                    "V    Quick A/B toggle compare version",
                    "C    Captions · M    Mute",
                    "F    Studio / Focus / Clean",
                    "J    Guides (16:9 / 9:16 / 1:1)",
                    "Esc    Return to Studio",
                    "Ctrl Z / Y    Undo / Redo",
                    "Ctrl O / E    Open / Export",
                ] {
                    body = body.child(s)
                }
                body = body
                    .child(btn(cx, "Open recording", A::Prompt(Prompt::Open)))
                    .child(btn(cx, "Settings", A::Panel(P::Settings)))
            }
        }
        col()
            .gap_0()
            .child(fixed)
            .w(px(width))
            .flex_none()
            .bg(rgb(CHROME))
            .border_l_1()
            .border_color(rgb(BORDER))
            .child(
                div()
                    .id(SharedString::from(format!("rail-{:?}", self.panel)))
                    .flex_1()
                    .overflow_y_scroll()
                    .child(body.flex_none()),
            )
            .when(self.panel == P::Moments && !p.is_null() && idle, |rail| {
                // Persistent AI-first quick Ask bar right inside Moments: press Enter to apply immediately.
                rail.child(
                    col()
                        .flex_none()
                        .gap_1()
                        .px_3()
                        .py_2()
                        .border_t_1()
                        .border_color(rgb(BORDER))
                        .child(label("Ask BotCut · Enter to create cut"))
                        .child(self.field_view(3, w, cx)),
                )
            })
            .when(self.panel == P::Brief && idle, |rail| {
                let d = &self.draft;
                let action = if self.asking {"Create requested cut"} else if d["mode"] != "cleanup" && d["strategy"] == "all" {
                    "Create alternatives"
                } else {
                    "Create new cut"
                };
                let mut footer=col().flex_none().px_3().py_2();
                    if !self.asking && d["mode"] != "cleanup" && d["ranker"] != "local" {
                        let host = match txt(&d["ranker"]) {
                            "huey" => "Huey",
                            "duey" => "Duey",
                            _ => "Huey, then Duey if unavailable",
                        };
                        footer=footer.child(label(format!("Qwen4 on {host} receives the brief and candidate lines over your tailnet.")))
                    }
                    if !self.asking && d["mode"] != "cleanup" && d["review"] == "on" {
                        footer=footer.child(label("Grok 4.7 receives shot IDs, durations, screen change counts and the target."))
                    }
                rail.child(footer.when(self.valid_limit(), |footer| {
                            footer.child(primary(cx, action, A::Create))
                        })
                        .when(!self.valid_limit(), |footer| {
                            footer.child(label(if self.asking {"Enter one instruction, up to 600 characters."}else{"Enter 3 to 300 seconds in the brief."}))
                        }),
                )
            })
    }
    fn confirmation(&self, c: &workflow::Confirm, cx: &Context<Self>) -> Div {
        use workflow::Confirm::*;
        let (title,body,action)=match c{
            Switch(id)=>(format!("Switch to V{id}?"),format!("Edits and exports will use V{id}. Your draft for V{} stays in this session. Switching clears undo and redo.",version(&self.p)),format!("Switch to V{id}")),
            Open(_)=>("Open another project?".into(),"Saved cuts stay on disk. This closes the current project and clears unsaved drafts and undo history.".into(),"Continue".into()),
            Transcribe(_)=>("Transcribe this recording?".into(),match self.sw_mode.as_str(){
                "offline"|"offline_lite"=>format!("{} processes the audio on this device.",self.route_label()),
                "cloud"=>"Superwhisper Cloud sends this recording’s audio to its provider.".into(),
                ""=>"Checking the Superwhisper processing mode…".into(),
                _=>"The Superwhisper route could not be verified. Continuing may send this recording’s audio to its provider.".into()
            },if self.sw_mode=="cloud"{"Send to Superwhisper Cloud".into()}else{"Use Superwhisper".into()})
        };
        let sw = matches!(c, Transcribe(_));
        col().size_full().justify_center().items_center().child(
            col()
                .w(px(410.))
                .gap_3()
                .child(div().text_size(px(20.)).child(title))
                .child(body)
                .when(!sw || self.route.is_none(), |d| {
                    d.child(primary(cx, action, A::Confirm))
                })
                .when(sw, |d| {
                    d.child(btn(cx, "Use local Whisper instead", A::LocalOnly))
                })
                .child(btn(cx, "Cancel", A::Back)),
        )
    }
    fn footer(&self, cx: &Context<Self>) -> Div {
        let mut d = bar().border_t_1().border_color(rgb(BORDER));
        if self.mode == 2 && !self.p.is_null() && self.busy() {
            d = d.child(format!(
                "{} V{} ·",
                if self.playing { "Playing" } else { "Viewing" },
                version(&self.p)
            ))
        }
        if let Some((r, _, _, start)) = &self.preparing {
            d = d
                .child(format!(
                    "{} · Preparing playback · {}s",
                    r.title,
                    start.elapsed().as_secs()
                ))
                .child(div().flex_1());
        } else if let Some(j) = &self.job {
            let t = j.started.elapsed().as_secs();
            d = d
                .child(format!(
                    "{}   {}:{:02}",
                    if j.variant.is_empty() {
                        &j.request.title
                    } else {
                        &j.variant
                    },
                    t / 60,
                    t % 60
                ))
                .child(label(j.stage.clone()).flex_1().truncate());
            if let Some((n, total)) = j.progress {
                d = d.child(label(format!("{n} / {total} {}", j.units))).child(
                    div().w(px(88.)).h(px(4.)).bg(rgb(BORDER)).child(
                        div()
                            .h_full()
                            .w(relative(n as f32 / total as f32))
                            .bg(rgb(0x86b3ef)),
                    ),
                )
            }
            if j.advanced.elapsed().as_secs() >= 15 {
                d = d.child(label(format!(
                    "Last update {}s ago",
                    j.advanced.elapsed().as_secs()
                )))
            }
            if !j.commit && !j.cancel {
                d = d.child(btn(cx, "Cancel", A::Cancel))
            }
        } else {
            d = d.child(
                div()
                    .flex_1()
                    .truncate()
                    .text_color(rgb(if self.failed { 0xffaf94 } else { TEXT }))
                    .child(self.message.clone()),
            );
            if self.reopen {
                d = d.child(btn(cx, "Reopen", A::Reopen))
            }
            if self.repair.is_some() {
                d = d.child(btn(cx, "Recover copy", A::Recover)).child(btn(
                    cx,
                    "Reimport",
                    A::Reimport,
                ))
            }
            if self.retry.is_some() {
                d = d.child(btn(cx, "Retry", A::Retry));
                if self.message.contains("Qwen") || self.message.contains("worker") {
                    d = d.child(btn(cx, "Change worker", A::ChangeWorker))
                }
            }
            if self.output.is_some() && self.output_is_dir {
                d = d.child(btn(cx, "Open campaign", A::Show(false)));
            } else if self.output.is_some() {
                d = d.child(btn(cx, "Play export", A::Show(true))).child(btn(
                    cx,
                    "Show in folder",
                    A::Show(false),
                ))
            }
            if self.failed {
                d = d.child(btn(cx, "Dismiss", A::Dismiss))
            }
        }
        d.child(btn(cx, "Details", A::Panel(P::Details)))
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
            )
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
                        .w(px(420.))
                        .p_4()
                        .gap_3()
                        .rounded_md()
                        .bg(rgb(CHROME))
                        .border_1()
                        .border_color(rgb(BORDER))
                        .child(div().text_size(px(18.)).font_weight(FontWeight::BOLD).child(title))
                        .child(label(hint))
                        .child(self.field_view(6, w, cx))
                        .child(
                            row()
                                .gap_2()
                                .child(primary(cx, "Save", A::InlineSubmit))
                                .child(btn(cx, "Cancel", A::InlineCancel)),
                        ),
                ),
            );
        }
        if self.mode != 2 {
            let mut h = bar()
                .gap_2()
                .border_b_1()
                .border_color(rgb(BORDER))
                .child(div().font_weight(FontWeight::BOLD).child("BotCut"));
            if idle && loaded {
                h = h.child(btn(cx, "Open", A::Prompt(Prompt::Open)))
            }
            h = h.child(
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .child(txt(&self.p["title"]).to_owned()),
            );
            if loaded {
                h = h.child(
                    btn(
                        cx,
                        format!(
                            "{} V{} ▾",
                            if self.playing { "Playing" } else { "Viewing" },
                            version(&self.p)
                        ),
                        A::Panel(P::Versions),
                    )
                    .bg(rgb(BORDER)),
                )
            }

            if idle && !self.undo.is_empty() {
                h = h.child(btn(cx, "Undo", A::Undo(false)))
            }
            if idle && !self.redo.is_empty() {
                h = h.child(btn(cx, "Redo", A::Undo(true)))
            }
            root = root.child(
                h.child(btn(cx, "Settings", A::Panel(P::Settings)))
                    .child(btn(cx, "?", A::Panel(P::Keys))),
            )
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
            picture = picture.child(
                img(ImageSource::Render(frame.clone()))
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            );
            let mut overlay = div()
                .absolute()
                .w(px(h * aspect))
                .h(px(h))
                .flex()
                .items_center()
                .justify_center();
            // Live Swiss Top Editorial Headline / Brand Bar preview (matches MP4 export 1:1)
            let headline = txt(&self.p["story"]["headline"]).trim();
            let brand_name = txt(&self.p["story"]["brand_name"]).trim();
            if (!headline.is_empty() || !brand_name.is_empty()) && h > 40. {
                let bar_h = (h * 0.068).max(20.);
                let font_px = (bar_h * 0.48).clamp(11., 28.);
                overlay = overlay.child(
                    row()
                        .absolute()
                        .top_0()
                        .left_0()
                        .w_full()
                        .h(px(bar_h))
                        .px_3()
                        .bg(rgba(0x0d0d0fee))
                        .text_size(px(font_px))
                        .when(!brand_name.is_empty(), |el| {
                            el.child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(0xffffff))
                                    .child(brand_name.to_string()),
                            )
                        })
                        .child(div().flex_1())
                        .when(!headline.is_empty(), |el| {
                            el.child(
                                div()
                                    .text_color(rgb(0xe8e8ec))
                                    .child(headline.to_string()),
                            )
                        }),
                );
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
                        // 9:16 vertical crop overlay centered on preview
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
                        // 1:1 square crop overlay centered on preview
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
                        .bg(rgba(0x121210aa))
                        .rounded_md()
                        .child(btn(cx, "Exit Clean (Esc)", A::Focus)),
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
                if let Some(cue) = list(&self.p["story"]["cues"])
                    .iter()
                    .find(|c| num(&c["start"]) <= self.time && num(&c["end"]) > self.time)
                {
                    let active_word = if style == "words" {
                        list(&self.p["story"]["word_cues"])
                            .iter()
                            .find(|w| num(&w["start"]) <= self.time && num(&w["end"]) > self.time)
                            .map(|w| txt(&w["text"]))
                    } else {
                        None
                    };
                    let mut cap_box = row()
                        .flex_wrap()
                        .justify_center()
                        .gap_1()
                        .absolute()
                        .bottom(relative(if !headline.is_empty() || !brand_name.is_empty() {
                            0.04
                        } else {
                            0.08
                        }))
                        .max_w(relative(0.86))
                        .px_2()
                        .py_0p5()
                        .rounded_sm()
                        .bg(rgba(0x0d0d0fcc))
                        .text_size(px(cap_px))
                        .font_weight(FontWeight::BOLD);
                    if let Some(aw) = active_word {
                        for tok in txt(&cue["text"]).split_whitespace() {
                            let is_active = tok.eq_ignore_ascii_case(aw);
                            cap_box = cap_box.child(
                                div()
                                    .text_color(rgb(if is_active { accent_hex } else { 0xffffff }))
                                    .child(tok.to_string()),
                            );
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
                    let ox = f32::from(vb.origin.x) + (f32::from(vb.size.width) - h * aspect).max(0.) * 0.5;
                    let oy = f32::from(vb.origin.y) + (f32::from(vb.size.height) - h).max(0.) * 0.5;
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
                            .border_color(rgb(0xff6b6b)),
                    );
                }
                overlay = overlay.child(mask_layer);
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
                .max_w(px(640.))
                .px_4()
                .child(
                    col()
                        .items_center()
                        .gap_2()
                        .child(div().text_size(px(20.)).font_weight(FontWeight::BOLD).child("BotCut Studio"))
                        .child(label("Drop recordings or a BotCut project anywhere"))
                        .child(
                            row()
                                .gap_2()
                                .child(primary(cx, "Open recording", A::Prompt(Prompt::Open)))
                                .child(btn(cx, "Open project", A::Prompt(Prompt::Project)))
                                .child(btn(cx, self.route_label(), A::Panel(P::Settings))),
                        ),
                );
            if !recents.is_empty() || !self.draft_items.is_empty() {
                let mut cols = row().items_start().gap_4().w_full();
                if !recents.is_empty() {
                    let mut rcol = col().flex_1().gap_1().p_3().rounded_md().bg(rgb(CHROME)).border_1().border_color(rgb(BORDER))
                        .child(label("Recent projects"));
                    for (i, path_str) in recents.iter().take(5).enumerate() {
                        let name = Path::new(path_str)
                            .file_stem()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string();
                        rcol = rcol.child(btn(cx, clip(&name, 34), A::OpenRecent(i)));
                    }
                    cols = cols.child(rcol);
                }
                let mut dcol = col().flex_1().gap_1().p_3().rounded_md().bg(rgb(CHROME)).border_1().border_color(rgb(BORDER))
                    .child(
                        row()
                            .child(label("Background drafts").flex_1())
                            .child(btn(cx, "Refresh", A::RefreshDrafts)),
                    );
                if self.draft_items.is_empty() {
                    dcol = dcol.child(label("No drafts in ~/Videos/BotCut/Drafts"));
                } else {
                    for (i, item) in self.draft_items.iter().take(5).enumerate() {
                        if item.path.is_some() {
                            dcol = dcol.child(btn(
                                cx,
                                format!("{} · {}", item.status, clip(&item.name, 26)),
                                A::OpenDraft(i),
                            ));
                        } else {
                            dcol = dcol.child(label(format!(
                                "{} · {} ({})",
                                item.status,
                                item.name,
                                clip(&item.detail, 28)
                            )));
                        }
                    }
                }
                cols = cols.child(dcol);
                home = home.child(cols);
            }
            picture = picture.child(home)
        } else {
            picture = picture.child(label(if self.failed {
                "Preview unavailable"
            } else {
                "Preparing preview…"
            }))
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
                // Render subtle audio waveform bars inside each clip segment using clip.waveform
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
            // Played progress tint + crisp playhead needle + hover time indicator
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
                        .bg(rgb(0x7393ff)),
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
                .px_3()
                .py_1p5()
                .cursor_pointer()
                .on_children_prepainted(move |bounds, _, cx| {
                    if let Some(first) = bounds.first().copied() {
                        let _ = scrub_view.update(cx, |v, _| {
                            v.scrub_bounds = first;
                        });
                    }
                })
                .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, _, cx| {
                    s.hover_time = Some(position(e.position.x));
                    cx.notify()
                }))
                .child(track)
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
            let r = bar()
                .flex_wrap()
                .child(
                    btn(cx, if self.playing { "Pause" } else { "Play" }, A::Play).bg(rgb(BORDER)),
                )
                .child(label(format!(
                    "{} / {}{}",
                    clock(self.time),
                    clock(len),
                    self.hover_time
                        .map(|t| format!("  ·  {}", clock(t)))
                        .unwrap_or_default()
                )))
                .child(btn(cx, if self.muted { "Unmute" } else { "Mute" }, A::Mute))
                .child(btn(cx, "CC", A::Caption).when(self.caption, |d| d.bg(rgb(ACTIVE))))
                .child(btn(
                    cx,
                    if self.mode == 0 { "Focus" } else { "Clean" },
                    A::Focus,
                ))
                .when(self.selected.is_some() && self.panel != P::Moments, |d| {
                    d.child(btn(cx, "End loop", A::LoopOff))
                })
                .child(div().flex_1())
                .when(!show, |d| {
                    d.child(btn(cx, "Moments", A::Panel(P::Moments))).child(btn(
                        cx,
                        "Edit brief",
                        A::Panel(P::Brief),
                    ))
                })
                .when(
                    idle && (!show || !matches!(self.panel, P::Brief | P::Export | P::Settings)),
                    |d| {
                        d.child(
                            primary(
                                cx,
                                format!("Export V{}", version(&self.p)),
                                A::Panel(P::Export),
                            )
                            .min_w(px(84.)),
                        )
                    },
                );
            preview = preview.child(scrub).child(r)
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
            root = root.child(self.footer(cx))
        }
        root
    }
}
