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
                        prev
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

pub const KEYS: [&str; 4] = ["brief", "limit", "reference", "ask"];
impl Studio {
    pub fn reset_fields(&mut self) {
        self.fields = [
            Field::multiline(txt(&self.draft["brief"])),
            Field::new(&limit_text(&self.draft["limit"])),
            Field::new(txt(&self.draft["reference"])),
            Field::multiline(txt(&self.draft["ask"])),
        ];
        self.field = None;
    }
    fn active(&mut self) -> Option<&mut Field> {
        if self.panel != Panel::Brief || self.busy() || self.confirm.is_some() {
            return None;
        }
        self.fields.get_mut(self.field?)
    }
    fn sync_field(&mut self) {
        if let Some(n) = self.field {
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
        if e.keystroke.key == "escape" || (e.keystroke.key == "enter" && self.field != Some(0)) {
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
        let f = &self.fields[n];
        let focus = self.inputs[n].clone();
        let active = focus.is_focused(w);
        let mut text = f.text.clone();
        let mut highlights = vec![];
        let caret = active && f.selection().is_empty();
        if caret {
            text.insert(f.cursor, '▏');
            highlights.push((
                f.cursor..f.cursor + '▏'.len_utf8(),
                HighlightStyle {
                    color: Some(gpui::rgb_to_hsla(rgb(0x7393ff))),
                    ..Default::default()
                },
            ));
        } else if active {
            highlights.push((
                f.selection(),
                HighlightStyle {
                    background_color: Some(gpui::rgb_to_hsla(rgb(0x304e91))),
                    ..Default::default()
                },
            ))
        }
        let styled = StyledText::new(text).with_highlights(highlights);
        let layout = styled.layout().clone();
        let scroll_to =
            (active && f.reveal_cursor()).then(|| (f.scroll.clone(), layout.clone(), f.cursor));
        let view = cx.entity();
        let at = f.cursor;
        div()
            .flex()
            .flex_col()
            .relative()
            .id(("field", n))
            .track_focus(&focus)
            .tab_stop(true)
            .cursor_text()
            .bg(rgb(0x121210))
            .text_size(px(16.))
            .p_2()
            .min_h(px(if n == 0 || n == 3 { 64. } else { 38. }))
            .flex_none()
            .border_1()
            .rounded_md()
            .border_color(rgb(if active { 0x7393ff } else { 0x54524b }))
            .when(n == 0 || n == 3, |d| {
                d.max_h(px(116.))
                    .overflow_y_scroll()
                    .track_scroll(&f.scroll)
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                    let mut i = layout.index_for_position(e.position).unwrap_or_else(|i| i);
                    if caret && i > at {
                        i = i.saturating_sub('▏'.len_utf8()).max(at)
                    }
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
                            if let Some((scroll, text, index)) = scroll_to
                                && let Some(point) = text.position_for_index(index)
                            {
                                let lo = scroll.bounds().top() + px(4.);
                                let hi = (scroll.bounds().bottom() - px(32.)).max(lo);
                                let delta = point.y.clamp(lo, hi) - point.y;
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
