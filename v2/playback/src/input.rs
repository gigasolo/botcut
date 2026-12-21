//! GPUI text editing adapted from the GigaMinutes desk. Offsets from
//! platform input methods use UTF-16, internal selections use byte indices.
use super::*;
use gpui::{
    EntityInputHandler, Pixels, Point, UTF16Selection, utf8_to_utf16_offset as units,
    utf16_to_utf8_offset as byte,
};
use std::ops::Range;

#[derive(Default)]
pub(super) struct Field {
    pub text: String,
    undo: Vec<(String, usize, usize)>,
    redo: Vec<(String, usize, usize)>,
    pub cursor: usize,
    anchor: usize,
    marked: Option<Range<usize>>,
    multiline: bool,
    pub(super) scroll: gpui::ScrollHandle,
    last_cursor: std::cell::Cell<Option<usize>>,
}
impl Field {
    pub(super) fn reveal_cursor(&self) -> bool {
        self.multiline && self.last_cursor.replace(Some(self.cursor)) != Some(self.cursor)
    }
    pub fn multiline(s: &str) -> Self {
        Self {
            text: s.to_string(),
            cursor: s.len(),
            anchor: s.len(),
            multiline: true,
            ..Self::default()
        }
    }
    pub fn new(s: &str) -> Self {
        Self {
            text: s.to_owned(),
            cursor: s.len(),
            anchor: s.len(),
            ..Default::default()
        }
    }
    pub fn place_cursor(&mut self, index: usize, extend: bool) {
        self.cursor = self.text.floor_char_boundary(index.min(self.text.len()));
        if !extend {
            self.anchor = self.cursor;
        }
        self.marked = None;
    }
    pub fn selection(&self) -> Range<usize> {
        self.cursor.min(self.anchor)..self.cursor.max(self.anchor)
    }
    fn bytes(&self, r: Range<usize>) -> Range<usize> {
        byte(&self.text, r.start)..byte(&self.text, r.end)
    }
    fn range(&self, r: Range<usize>) -> Range<usize> {
        units(&self.text, r.start)..units(&self.text, r.end)
    }
    fn replace(&mut self, r: Option<Range<usize>>, text: &str) -> usize {
        if self.marked.is_none() {
            if self.undo.len() >= 80 {
                self.undo.remove(0);
            }
            self.undo
                .push((self.text.clone(), self.cursor, self.anchor));
            self.redo.clear();
        }
        let r = r
            .map(|r| self.bytes(r))
            .or(self.marked.take())
            .unwrap_or_else(|| self.selection());
        let text = if self.multiline {
            text.replace("\r\n", "\n").replace('\r', "\n")
        } else {
            text.replace(['\r', '\n', '\t'], " ")
        };
        self.text.replace_range(r.clone(), &text);
        self.cursor = r.start + text.len();
        self.anchor = self.cursor;
        r.start
    }
    fn history(&mut self, redo: bool) {
        let (src, dest) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some((s, c, a)) = src.pop() {
            dest.push((
                std::mem::replace(&mut self.text, s),
                self.cursor,
                self.anchor,
            ));
            self.cursor = c;
            self.anchor = a;
            self.marked = None;
        }
    }
    fn key(&mut self, e: &KeyDownEvent, cx: &mut Context<Studio>) {
        let mods = &e.keystroke.modifiers;
        let prev = self.text[..self.cursor]
            .char_indices()
            .next_back()
            .map_or(0, |(n, _)| n);
        let next = self.text[self.cursor..]
            .chars()
            .next()
            .map_or(self.cursor, |c| self.cursor + c.len_utf8());
        let sel = self.selection();
        match e.keystroke.key.as_str() {
            "z" if mods.control => self.history(mods.shift),
            "y" if mods.control => self.history(true),
            "enter" if self.multiline => {
                self.replace(None, "\n");
            }
            k @ ("up" | "down") if self.multiline => {
                let line = self.text[..self.cursor].rfind('\n').map_or(0, |i| i + 1);
                let col = self.text[line..self.cursor].chars().count();
                let start = if k == "up" {
                    self.text[..line.saturating_sub(1)]
                        .rfind('\n')
                        .map_or(0, |i| i + 1)
                } else {
                    self.text[self.cursor..]
                        .find('\n')
                        .map_or(self.text.len(), |i| self.cursor + i + 1)
                };
                let delta = self.text[start..]
                    .chars()
                    .take_while(|c| *c != '\n')
                    .take(col)
                    .map(char::len_utf8)
                    .sum::<usize>();
                self.place_cursor(start + delta, mods.shift)
            }
            "a" if mods.control => {
                self.anchor = 0;
                self.cursor = self.text.len();
            }
            "c" | "x" if mods.control => {
                if !sel.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(self.text[sel].to_string()));
                    if e.keystroke.key == "x" {
                        self.replace(None, "");
                    }
                }
            }
            "v" if mods.control => {
                if let Some(t) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    self.replace(None, &t);
                }
            }
            "backspace" | "delete" => {
                if sel.is_empty() {
                    self.anchor = if e.keystroke.key == "backspace" {
                        if mods.control {
                            word_prev(&self.text, self.cursor)
                        } else {
                            prev
                        }
                    } else if mods.control {
                        word_next(&self.text, self.cursor)
                    } else {
                        next
                    }
                }
                self.replace(None, "");
            }
            k @ ("home" | "end" | "left" | "right") => {
                self.cursor = match k {
                    "home" if self.multiline && !mods.control => {
                        self.text[..self.cursor].rfind('\n').map_or(0, |i| i + 1)
                    }
                    "end" if self.multiline && !mods.control => self.text[self.cursor..]
                        .find('\n')
                        .map_or(self.text.len(), |i| self.cursor + i),
                    "home" => 0,
                    "end" => self.text.len(),
                    "left" if !mods.shift && !sel.is_empty() => sel.start,
                    "right" if !mods.shift && !sel.is_empty() => sel.end,
                    "left" if mods.control => word_prev(&self.text, self.cursor),
                    "right" if mods.control => word_next(&self.text, self.cursor),
                    "left" => prev,
                    _ => next,
                };
                if !mods.shift {
                    self.anchor = self.cursor
                }
                self.marked = None;
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}
impl EntityInputHandler for Studio {
    fn text_for_range(
        &mut self,
        r: Range<usize>,
        adj: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let f = self.active()?;
        let b = f.bytes(r);
        *adj = Some(f.range(b.clone()));
        f.text.get(b).map(str::to_string)
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let f = self.active()?;
        Some(UTF16Selection {
            range: f.range(f.selection()),
            reversed: f.cursor < f.anchor,
        })
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let f = self.fields.get(self.field?)?;
        Some(f.range(f.marked.clone()?))
    }
    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        if let Some(f) = self.active() {
            f.marked = None;
        }
    }
    fn replace_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(f) = self.active() {
            f.replace(r, s);
            self.sync_field();
            cx.notify()
        }
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        sel: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(f) = self.active() {
            let start = f.replace(r, s);
            f.marked = Some(start..f.cursor);
            if let Some(sel) = sel {
                let inserted = &f.text[start..f.cursor];
                f.anchor = start + byte(inserted, sel.start);
                f.cursor = start + byte(inserted, sel.end)
            }
            self.sync_field();
            cx.notify()
        }
    }
    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(bounds)
    }
    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let f = self.active()?;
        Some(units(&f.text, f.cursor))
    }
}

#[cfg(test)]
mod tests {
    use super::Field;
    #[test]
    fn composition_and_field_history_stay_local() {
        let mut f = Field::multiline("Film ");
        let start = f.replace(None, "東");
        f.marked = Some(start..f.cursor);
        f.replace(None, "東京");
        assert_eq!(f.text, "Film 東京");
        f.history(false);
        assert_eq!(f.text, "Film ");
        f.history(true);
        assert_eq!(f.selection(), f.text.len()..f.text.len());
    }
    #[test]
    fn replacement_tracks_utf16_and_multibyte_selections() {
        let mut field = Field::new("Ada 💬 東京");
        assert_eq!(field.range(field.selection()), 9..9);
        field.replace(Some(4..6), "Å");
        assert_eq!(field.text, "Ada Å 東京");
        assert_eq!(field.range(field.selection()), 5..5);
        field.marked = Some(4..6);
        field.replace(None, "㊙");
        assert_eq!(field.text, "Ada ㊙ 東京");
        assert!(field.marked.is_none());
    }
}

pub const KEYS: [&str; 7] = [
    "brief",
    "limit",
    "reference",
    "ask",
    "headline",
    "brand_name",
    "inline",
];

fn word_prev(s: &str, cursor: usize) -> usize {
    let before = &s[..cursor.min(s.len())];
    let trimmed = before.trim_end_matches(|c: char| !c.is_alphanumeric());
    trimmed
        .rfind(|c: char| !c.is_alphanumeric())
        .map_or(0, |i| i + trimmed[i..].chars().next().map_or(1, char::len_utf8))
}

fn word_next(s: &str, cursor: usize) -> usize {
    let mut i = cursor.min(s.len());
    let rest = &s[i..];
    let mut iter = rest.char_indices().peekable();
    while let Some((_, c)) = iter.peek() {
        if c.is_alphanumeric() {
            break;
        }
        iter.next();
    }
    while let Some((off, c)) = iter.peek() {
        if !c.is_alphanumeric() {
            return i + *off;
        }
        i = cursor.min(s.len());
        iter.next();
    }
    s.len()
}

impl Studio {
    pub fn reset_fields(&mut self) {
        self.fields = [
            Field::multiline(txt(&self.draft["brief"])),
            Field::new(&limit_text(&self.draft["limit"])),
            Field::new(txt(&self.draft["reference"])),
            Field::multiline(txt(&self.draft["ask"])),
            Field::new(txt(&self.draft["headline"])),
            Field::new(txt(&self.draft["brand_name"])),
            Field::new(""),
        ];
        self.field = None;
    }
    fn active(&mut self) -> Option<&mut Field> {
        if self.inline_prompt.is_some() {
            return self.fields.get_mut(6);
        }
        if !matches!(self.panel, Panel::Brief | Panel::Moments)
            || self.busy()
            || self.confirm.is_some()
        {
            return None;
        }
        self.fields.get_mut(self.field?)
    }
    fn sync_field(&mut self) {
        if let Some(n) = self.field {
            if n >= 6 {
                return;
            }
            let text = self.fields[n].text.clone();
            self.draft[KEYS[n]] = if n == 1 {
                text.trim()
                    .parse::<u32>()
                    .map(Value::from)
                    .unwrap_or(Value::String(text))
            } else {
                Value::String(text)
            };
        }
    }
    pub fn input_key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.inline_prompt.is_some() {
            self.field = Some(6);
            if e.keystroke.key == "escape" {
                cx.stop_propagation();
                self.act(Intent::InlineCancel, cx);
                return true;
            }
            if e.keystroke.key == "enter" {
                cx.stop_propagation();
                self.act(Intent::InlineSubmit, cx);
                return true;
            }
            self.fields[6].key(e, cx);
            return true;
        }
        if e.keystroke.key == "tab" {
            if e.keystroke.modifiers.shift {
                w.focus_prev(cx)
            } else {
                w.focus_next(cx)
            }
            cx.stop_propagation();
            cx.notify();
            return true;
        }
        self.field = self.inputs.iter().position(|h| h.is_focused(w));
        if self.active().is_none() {
            return false;
        }
        let field_idx = self.field.unwrap();
        let is_enter = e.keystroke.key == "enter";
        // Quick Ask bar on Moments (or Ctrl+Enter in Ask): submit instruction immediately!
        if is_enter
            && field_idx == 3
            && (self.panel == Panel::Moments || e.keystroke.modifiers.control)
            && !self.fields[3].text.trim().is_empty()
        {
            self.sync_field();
            w.focus(self.focus.as_ref().unwrap(), cx);
            self.field = None;
            self.asking = true;
            cx.stop_propagation();
            self.act(Intent::Create, cx);
            return true;
        }
        if e.keystroke.key == "escape"
            || (is_enter && !matches!(field_idx, 0 | 3))
        {
            w.focus(self.focus.as_ref().unwrap(), cx);
            self.field = None;
            cx.stop_propagation();
            cx.notify()
        } else {
            self.active().unwrap().key(e, cx);
            self.sync_field()
        }
        true
    }
}
fn limit_text(v: &Value) -> String {
    v.as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| v.to_string())
}

impl Studio {
    pub fn field_view(&self, n: usize, w: &Window, cx: &Context<Self>) -> impl IntoElement + use<> {
        let placeholder = match n {
            0 => "Describe what this cut should show…",
            1 => "30",
            2 => "e.g. GigaStreamer v0.8.0",
            3 => {
                if self.panel == Panel::Moments {
                    "Ask BotCut to edit… (Enter)"
                } else {
                    "Ask BotCut… e.g. Remove fillers, Cut pricing"
                }
            }
            4 => "Top bar headline (optional)…",
            5 => "Brand name (optional)…",
            6 => "Type value and press Enter…",
            _ => "",
        };
        let f = &self.fields[n];
        let focus = self.inputs[n].clone();
        let active = focus.is_focused(w);
        let empty = f.text.is_empty();
        let display_text = if empty {
            placeholder.to_string()
        } else {
            f.text.clone()
        };
        let mut highlights = vec![];
        if empty {
            highlights.push((
                0..display_text.len(),
                HighlightStyle {
                    color: Some(gpui::rgb_to_hsla(rgb(0x7e7b74))),
                    ..Default::default()
                },
            ));
        } else if active && !f.selection().is_empty() {
            highlights.push((
                f.selection(),
                HighlightStyle {
                    background_color: Some(gpui::rgb_to_hsla(rgb(0x304e91))),
                    ..Default::default()
                },
            ));
        }
        let styled = StyledText::new(display_text).with_highlights(highlights);
        let layout = styled.layout().clone();
        let paint_layout = layout.clone();
        let scroll_to =
            (active && !empty && f.reveal_cursor()).then(|| (f.scroll.clone(), layout.clone(), f.cursor));
        let show_caret = active && f.selection().is_empty();
        let caret_index = if empty { 0 } else { f.cursor };
        let view = cx.entity();
        let multiline_box = (n == 0 || n == 3) && self.panel == Panel::Brief;
        div()
            .flex()
            .flex_col()
            .relative()
            .id(("field", n))
            .track_focus(&focus)
            .tab_stop(true)
            .cursor_text()
            .bg(rgb(0x121210))
            .text_size(px(14.))
            .px_2p5()
            .py_1p5()
            .min_h(px(if multiline_box { 60. } else { 36. }))
            .flex_none()
            .border_1()
            .rounded_md()
            .border_color(rgb(if active { 0x7393ff } else { 0x3a3934 }))
            .when(multiline_box, |d| {
                d.max_h(px(112.))
                    .overflow_y_scroll()
                    .track_scroll(&f.scroll)
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                    let i = if s.fields[n].text.is_empty() {
                        0
                    } else {
                        layout
                            .index_for_position(e.position)
                            .unwrap_or_else(|i| i)
                            .min(s.fields[n].text.len())
                    };
                    s.fields[n].place_cursor(i, e.modifiers.shift);
                    s.field = Some(n);
                    w.focus(&s.inputs[n], cx);
                    cx.notify()
                }),
            )
            .child(styled)
            .when(active, |d| {
                d.child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, window, cx| {
                            if show_caret {
                                let pos = paint_layout
                                    .position_for_index(caret_index)
                                    .unwrap_or_else(|| {
                                        point(bounds.origin.x + px(10.), bounds.origin.y + px(6.))
                                    });
                                #[allow(deprecated)]
                                window.paint_quad(fill(
                                    Bounds::new(pos, size(px(2.), px(18.))),
                                    rgb(0x7393ff),
                                ));
                            }
                            if let Some((scroll, text, index)) = scroll_to
                                && let Some(pt) = text.position_for_index(index)
                            {
                                let lo = scroll.bounds().top() + px(4.);
                                let hi = (scroll.bounds().bottom() - px(32.)).max(lo);
                                let delta = pt.y.clamp(lo, hi) - pt.y;
                                if delta != px(0.) {
                                    let mut offset = scroll.offset();
                                    offset.y += delta;
                                    scroll.set_offset(offset);
                                    window.request_animation_frame()
                                }
                            }
                            window.handle_input(&focus, ElementInputHandler::new(bounds, view), cx);
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
            })
    }
}
