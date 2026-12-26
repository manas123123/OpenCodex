//! Single-line native text input with selection, clipboard, and blur commit.
//!
//! Used by both Sidebar search (`SidebarThreadHeader`) and header inline thread
//! rename (`ChatHeader`). Full multi-line composer editing belongs to M4.

use gpui::{
    ClipboardItem, Context, FocusHandle, Focusable, KeyDownEvent, Render, Window, div, prelude::*,
    px, rgba,
};

use crate::frontend::theme::{Palette, rem, with_alpha};

pub(crate) enum TextInputEvent {
    Changed,
    Submit,
    Cancel,
    Blur,
}

impl gpui::EventEmitter<TextInputEvent> for SingleLineInput {}

pub(crate) struct SingleLineInput {
    id: &'static str,
    focus: FocusHandle,
    value: String,
    anchor: usize,
    cursor: usize,
    placeholder: String,
    palette: Palette,
}

impl Focusable for SingleLineInput {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl SingleLineInput {
    pub(crate) fn new(
        id: &'static str,
        palette: Palette,
        placeholder: impl Into<String>,
        initial: impl Into<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let value = initial.into();
        let cursor = value.len();
        let focus = cx.focus_handle();
        cx.on_blur(&focus, window, |_, _, cx| {
            cx.emit(TextInputEvent::Blur);
        })
        .detach();
        Self {
            id,
            focus,
            value,
            anchor: cursor,
            cursor,
            placeholder: placeholder.into(),
            palette,
        }
    }

    pub(crate) fn value(&self) -> &str {
        &self.value
    }

    pub(crate) fn set_palette(&mut self, palette: Palette) {
        self.palette = palette;
    }

    pub(crate) fn set_placeholder(&mut self, placeholder: impl Into<String>) {
        self.placeholder = placeholder.into();
    }

    pub(crate) fn clear(&mut self, cx: &mut Context<Self>) {
        if !self.value.is_empty() {
            self.value.clear();
            self.anchor = 0;
            self.cursor = 0;
            cx.emit(TextInputEvent::Changed);
            cx.notify();
        }
    }

    pub(crate) fn set_value_selected(&mut self, value: String, cx: &mut Context<Self>) {
        self.anchor = 0;
        self.cursor = value.len();
        self.value = value;
        cx.notify();
    }

    fn selection_range(&self) -> (usize, usize) {
        if self.anchor <= self.cursor {
            (self.anchor, self.cursor)
        } else {
            (self.cursor, self.anchor)
        }
    }

    fn has_selection(&self) -> bool {
        self.anchor != self.cursor
    }

    fn delete_selection(&mut self) -> bool {
        if !self.has_selection() {
            return false;
        }
        let (start, end) = self.selection_range();
        self.value.drain(start..end);
        self.anchor = start;
        self.cursor = start;
        true
    }

    fn prev_boundary(&self) -> usize {
        if self.cursor == 0 {
            return 0;
        }
        self.value[..self.cursor]
            .char_indices()
            .next_back()
            .map_or(0, |(idx, _)| idx)
    }

    fn next_boundary(&self) -> usize {
        if self.cursor >= self.value.len() {
            return self.value.len();
        }
        let mut iter = self.value[self.cursor..].char_indices();
        iter.next();
        iter.next()
            .map_or(self.value.len(), |(off, _)| self.cursor + off)
    }

    fn insert(&mut self, text: &str, cx: &mut Context<Self>) {
        let clean: String = text
            .chars()
            .filter(|ch| !ch.is_control() || *ch == ' ')
            .collect();
        if clean.is_empty() {
            return;
        }
        self.delete_selection();
        self.value.insert_str(self.cursor, &clean);
        self.cursor += clean.len();
        self.anchor = self.cursor;
        cx.emit(TextInputEvent::Changed);
        cx.notify();
    }

    fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mods = event.keystroke.modifiers;
        let key = event.keystroke.key.as_str();

        if mods.control && !mods.alt {
            match key {
                "a" => {
                    self.anchor = 0;
                    self.cursor = self.value.len();
                    cx.notify();
                    cx.stop_propagation();
                    return;
                }
                "c" => {
                    let copied = if self.has_selection() {
                        let (s, e) = self.selection_range();
                        self.value[s..e].to_owned()
                    } else {
                        self.value.clone()
                    };
                    cx.write_to_clipboard(ClipboardItem::new_string(copied));
                    cx.stop_propagation();
                    return;
                }
                "x" => {
                    if self.has_selection() {
                        let (s, e) = self.selection_range();
                        cx.write_to_clipboard(ClipboardItem::new_string(
                            self.value[s..e].to_owned(),
                        ));
                        self.delete_selection();
                        cx.emit(TextInputEvent::Changed);
                        cx.notify();
                    }
                    cx.stop_propagation();
                    return;
                }
                "v" => {
                    if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                        self.insert(&text, cx);
                    }
                    cx.stop_propagation();
                    return;
                }
                _ => return,
            }
        }
        if mods.platform || mods.alt {
            return;
        }

        match key {
            "enter" => {
                cx.emit(TextInputEvent::Submit);
                cx.stop_propagation();
            }
            "escape" => {
                cx.emit(TextInputEvent::Cancel);
                cx.stop_propagation();
            }
            "backspace" => {
                if self.delete_selection() {
                    cx.emit(TextInputEvent::Changed);
                    cx.notify();
                } else {
                    let prev = self.prev_boundary();
                    if prev < self.cursor {
                        self.value.drain(prev..self.cursor);
                        self.cursor = prev;
                        self.anchor = prev;
                        cx.emit(TextInputEvent::Changed);
                        cx.notify();
                    }
                }
                cx.stop_propagation();
            }
            "delete" => {
                if self.delete_selection() {
                    cx.emit(TextInputEvent::Changed);
                    cx.notify();
                } else {
                    let next = self.next_boundary();
                    if next > self.cursor {
                        self.value.drain(self.cursor..next);
                        cx.emit(TextInputEvent::Changed);
                        cx.notify();
                    }
                }
                cx.stop_propagation();
            }
            "left" => {
                if !mods.shift && self.has_selection() {
                    let (start, _) = self.selection_range();
                    self.cursor = start;
                    self.anchor = start;
                } else {
                    self.cursor = self.prev_boundary();
                    if !mods.shift {
                        self.anchor = self.cursor;
                    }
                }
                cx.notify();
                cx.stop_propagation();
            }
            "right" => {
                if !mods.shift && self.has_selection() {
                    let (_, end) = self.selection_range();
                    self.cursor = end;
                    self.anchor = end;
                } else {
                    self.cursor = self.next_boundary();
                    if !mods.shift {
                        self.anchor = self.cursor;
                    }
                }
                cx.notify();
                cx.stop_propagation();
            }
            "home" => {
                self.cursor = 0;
                if !mods.shift {
                    self.anchor = 0;
                }
                cx.notify();
                cx.stop_propagation();
            }
            "end" => {
                self.cursor = self.value.len();
                if !mods.shift {
                    self.anchor = self.cursor;
                }
                cx.notify();
                cx.stop_propagation();
            }
            _ => {
                if let Some(ch) = &event.keystroke.key_char {
                    self.insert(ch, cx);
                    cx.stop_propagation();
                }
            }
        }
    }
}

impl Render for SingleLineInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus.is_focused(window);
        let p = &self.palette;
        let is_empty = self.value.is_empty();
        let (sel_start, sel_end) = self.selection_range();
        let has_sel = sel_start != sel_end;

        let caret = || {
            div()
                .w(px(1.5))
                .h(rem(14.0))
                .flex_shrink_0()
                .bg(rgba(p.ring))
        };

        div()
            .id(self.id)
            .track_focus(&self.focus)
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .overflow_hidden()
            .whitespace_nowrap()
            .on_key_down(cx.listener(Self::handle_key_down))
            .when(is_empty && !focused, |d| {
                d.text_color(rgba(p.placeholder))
                    .child(self.placeholder.clone())
            })
            .when(is_empty && focused, |d| {
                d.child(caret()).child(
                    div()
                        .ml(rem(1.0))
                        .text_color(rgba(p.placeholder))
                        .child(self.placeholder.clone()),
                )
            })
            .when(!is_empty && has_sel && focused, |d| {
                let prefix = self.value[..sel_start].to_owned();
                let selected = self.value[sel_start..sel_end].to_owned();
                let suffix = self.value[sel_end..].to_owned();
                d.text_color(rgba(p.foreground))
                    .child(prefix)
                    .child(
                        div()
                            .rounded(px(2.0))
                            .bg(rgba(with_alpha(p.primary, 0x48)))
                            .text_color(rgba(p.foreground))
                            .child(selected),
                    )
                    .child(suffix)
            })
            .when(!is_empty && (!has_sel || !focused), |d| {
                let before = self.value[..self.cursor].to_owned();
                let after = self.value[self.cursor..].to_owned();
                d.text_color(rgba(p.foreground))
                    .child(before)
                    .when(focused, |d| d.child(caret()))
                    .child(after)
            })
    }
}
