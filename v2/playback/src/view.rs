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
                for warning in list(&story["warnings"]) {
                    body = body.child(label(txt(warning).to_string()))
                }
                for (i, s) in list(&p["timeline"]).iter().enumerate() {
                    let active = self.time >= num(&s["timeline_start"])
                        && self.time < num(&s["timeline_end"]);
                    let pinned = list(&s["line_ids"])
                        .iter()
                        .all(|id| list(&story["pinned"]).contains(id));
                    let thumb = txt(&story["thumbs"][s["id"].to_string()]);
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
                        .when(thumb.is_empty() || !Path::new(thumb).is_file(), |d| {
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
                        .when(!thumb.is_empty() && Path::new(thumb).is_file(), |d| {
                            d.child(
                                img(PathBuf::from(thumb))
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
                    }
                }
            }
            P::Transcript => {
                body = body.child(format!(
                    "Editing V{} · Changes save to this cut",
                    version(p)
                ));
                body = body.child(label("Select a line to edit individual words."));
                for (i, l) in list(&p["lines"]).iter().enumerate() {
                    let keep = l["keep"] == true;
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
                            .when(self.line == Some(i), |d| d.bg(rgb(ACTIVE)))
                            .child(label(format!(
                                "{}   {}",
                                clock(num(&l["start"])),
                                if keep { "In cut" } else { "Removed" }
                            )))
                            .child(txt(&l["text"]).to_string())
                            .on_click(cx.listener(move |s, _, _, cx| s.act(A::Line(i), cx))),
                    );
                    if self.line == Some(i) && idle {
                        body = body.child(
                            row()
                                .child(btn(
                                    cx,
                                    if keep { "Remove line" } else { "Restore line" },
                                    A::Edit("line", i),
                                ))
                                .when(num(&l["take_count"]) > 1., |d| {
                                    d.child(btn(cx, "Use this take", A::Edit("take", i)))
                                }),
                        );
                        for (j, w) in list(&l["words"]).iter().enumerate() {
                            body = body.child(
                                row()
                                    .child(div().flex_1().child(txt(&w["text"]).to_string()))
                                    .child(btn(
                                        cx,
                                        if w["cut"] == true { "Restore" } else { "Cut" },
                                        A::Word(i, j),
                                    ))
                                    .child(btn(cx, "Correct", A::Prompt(Prompt::Correct(i, j)))),
                            )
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
                        body = body.child(label("Caption and title color")).child(colors);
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
                            let mut r = row();
                            for (id, name) in [
                                ("local", "Local"),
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
                                .child(label("Local editor or Qwen4 on the tailnet"))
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
                    "Space    Play or pause",
                    "←  →    Seek two seconds",
                    "C    Captions",
                    "M    Mute",
                    "F    Studio / Focus / Clean",
                    "J    Safe areas",
                    "Esc    Return to Studio",
                    "Ctrl Z / Y    Undo / Redo",
                    "Ctrl O    Open",
                    "Ctrl E    Export",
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
            if self.output.as_ref().is_some_and(|p| p.is_dir()) {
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
                    let size = first.size;
                    let _ = view.update(cx, |v, cx| {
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
            if self.guides && self.mode != 2 {
                overlay = overlay.child(
                    div()
                        .absolute()
                        .top(relative(0.1))
                        .left(relative(0.1))
                        .size(relative(0.8))
                        .border_1()
                        .border_color(rgba(0xffffff88)),
                )
            }
            if self.caption {
                let style = txt(&self.p["story"]["caption_style"]);
                let key = if style == "words" {
                    "word_cues"
                } else {
                    "cues"
                };
                if let Some(cue) = list(&self.p["story"][key])
                    .iter()
                    .find(|c| num(&c["start"]) <= self.time && num(&c["end"]) > self.time)
                {
                    overlay = overlay.child(
                        div()
                            .absolute()
                            .bottom(relative(0.1))
                            .max_w(relative(0.85))
                            .px_2()
                            .bg(rgba(0x000000cc))
                            .text_size(px(19.))
                            .when(matches!(style, "bold" | "words"), |el| {
                                el.text_color(rgb(0xffd500))
                                    .text_size(px(23.))
                                    .font_weight(FontWeight::BOLD)
                            })
                            .text_color(rgb(match txt(&self.p["story"]["accent"]) {
                                "mint" => 0x8af5b4,
                                "sky" => 0x8de3ff,
                                "gold" => 0xffd500,
                                _ if matches!(style, "bold" | "words") => 0xffd500,
                                _ => 0xffffff,
                            }))
                            .child(txt(&cue["text"]).to_owned()),
                    )
                }
            }
            picture = picture.child(overlay);
        } else if !loaded && idle {
            picture = picture.child(
                col()
                    .items_center()
                    .gap_3()
                    .child(primary(cx, "Open recording", A::Prompt(Prompt::Open)))
                    .child(btn(cx, "Open project", A::Prompt(Prompt::Project)))
                    .child(label("Drop recordings or a BotCut project here"))
                    .child(btn(cx, self.route_label(), A::Panel(P::Settings))),
            )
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
            let mut track = div().relative().w_full().h(px(6.)).bg(rgb(BORDER)).child(
                div()
                    .h_full()
                    .w(relative((self.time / len).min(1.) as f32))
                    .bg(rgb(0x7393ff)),
            );
            for s in list(&self.p["timeline"]) {
                track = track.child(
                    div()
                        .absolute()
                        .top_0()
                        .left(relative((num(&s["timeline_start"]) / len) as f32))
                        .w(px(2.))
                        .h_full()
                        .bg(rgb(BASE)),
                )
            }
            let position = move |x: Pixels| {
                ((f32::from(x) - 12.) / (width - 24.).max(1.)).clamp(0., 1.) as f64 * len
            };
            let scrub = div()
                .px_3()
                .py_2()
                .cursor_pointer()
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
                .child(label(format!("{} / {}", clock(self.time), clock(len))))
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
