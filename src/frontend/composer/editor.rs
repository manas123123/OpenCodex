//! Multi-line native GPUI prompt editor for the M4 Composer.
//!
//! Supports:
//! - Multi-line editing with `Enter` submit / `Shift+Enter` newline (respecting `enter_sends`)
//! - Caret movement (`Left`/`Right`/`Up`/`Down`/`Home`/`End`), word jumps (`Ctrl+Left/Right`)
//! - Selection (`Shift+Arrows`, `Ctrl+A`) and clipboard (`Ctrl+C`/`X`/`V`)
//! - Bounded Undo/Redo stack (`Ctrl+Z`, `Ctrl+Y` / `Ctrl+Shift+Z`)
//! - Dynamic placeholder & disabled state
//! - Bounded scrollable multi-line viewport (`max_h = 192px`, matching T3 Code composer editor)

use std::path::PathBuf;

use gpui::{
    ClipboardEntry, ClipboardItem, Context, FocusHandle, Focusable, KeyDownEvent, Render, Window,
    div, prelude::*, px, rgba,
};

use crate::frontend::theme::{Palette, TypeScale, rem, with_alpha};

const MAX_UNDO_SNAPSHOTS: usize = 64;

pub(crate) enum ComposerEditorEvent {
    Changed,
    Submit,
    Escape,
    /// User pressed `Alt+1`..`Alt+9` while focused during a pending user-input question.
    OptionShortcut(usize),
    /// User pasted raw image bytes directly from the clipboard (`Ctrl+V`).
    PasteImage(Vec<u8>),
    /// User pasted image file paths copied from the OS file manager (`Ctrl+V`).
    PastePaths(Vec<PathBuf>),
}

impl gpui::EventEmitter<ComposerEditorEvent> for ComposerEditor {}

#[derive(Clone, Debug, Eq, PartialEq)]
struct EditorSnapshot {
    value: String,
    anchor: usize,
    cursor: usize,
}

pub(crate) struct ComposerEditor {
    focus: FocusHandle,
    value: String,
    anchor: usize,
    cursor: usize,
    placeholder: String,
    disabled: bool,
    enter_sends: bool,
    palette: Palette,
    undo_stack: Vec<EditorSnapshot>,
    redo_stack: Vec<EditorSnapshot>,
}

impl Focusable for ComposerEditor {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ComposerEditor {
    pub(crate) fn new(palette: Palette, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            value: String::new(),
            anchor: 0,
            cursor: 0,
            placeholder: "Ask anything...".into(),
            disabled: false,
            enter_sends: true,
            palette,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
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

    pub(crate) fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
    }

    pub(crate) fn set_enter_sends(&mut self, enter_sends: bool) {
        self.enter_sends = enter_sends;
    }

    pub(crate) fn set_value(&mut self, next: String, cx: &mut Context<Self>) {
        if self.value == next {
            return;
        }
        self.value = next;
        self.cursor = self.value.len();
        self.anchor = self.cursor;
        self.undo_stack.clear();
        self.redo_stack.clear();
        cx.notify();
    }

    fn snapshot(&self) -> EditorSnapshot {
        EditorSnapshot {
            value: self.value.clone(),
            anchor: self.anchor,
            cursor: self.cursor,
        }
    }

    fn push_undo(&mut self) {
        if self
            .undo_stack
            .last()
            .is_some_and(|s| s.value == self.value)
        {
            return;
        }
        self.undo_stack.push(self.snapshot());
        if self.undo_stack.len() > MAX_UNDO_SNAPSHOTS {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    fn undo(&mut self, cx: &mut Context<Self>) {
        let Some(prev) = self.undo_stack.pop() else {
            return;
        };
        self.redo_stack.push(self.snapshot());
        self.value = prev.value;
        self.anchor = prev.anchor.min(self.value.len());
        self.cursor = prev.cursor.min(self.value.len());
        cx.emit(ComposerEditorEvent::Changed);
        cx.notify();
    }

    fn redo(&mut self, cx: &mut Context<Self>) {
        let Some(next) = self.redo_stack.pop() else {
            return;
        };
        self.undo_stack.push(self.snapshot());
        self.value = next.value;
        self.anchor = next.anchor.min(self.value.len());
        self.cursor = next.cursor.min(self.value.len());
        cx.emit(ComposerEditorEvent::Changed);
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

    fn prev_char_boundary(&self, pos: usize) -> usize {
        if pos == 0 {
            return 0;
        }
        self.value[..pos]
            .char_indices()
            .next_back()
            .map_or(0, |(idx, _)| idx)
    }

    fn next_char_boundary(&self, pos: usize) -> usize {
        if pos >= self.value.len() {
            return self.value.len();
        }
        let mut iter = self.value[pos..].char_indices();
        iter.next();
        iter.next().map_or(self.value.len(), |(off, _)| pos + off)
    }

    fn prev_word_boundary(&self, pos: usize) -> usize {
        let mut idx = pos;
        while idx > 0 {
            let prev = self.prev_char_boundary(idx);
            let ch = self.value[prev..idx].chars().next().unwrap_or(' ');
            if !ch.is_whitespace() {
                break;
            }
            idx = prev;
        }
        while idx > 0 {
            let prev = self.prev_char_boundary(idx);
            let ch = self.value[prev..idx].chars().next().unwrap_or(' ');
            if ch.is_whitespace() {
                break;
            }
            idx = prev;
        }
        idx
    }

    fn next_word_boundary(&self, pos: usize) -> usize {
        let len = self.value.len();
        let mut idx = pos;
        while idx < len {
            let next = self.next_char_boundary(idx);
            let ch = self.value[idx..next].chars().next().unwrap_or(' ');
            if !ch.is_whitespace() {
                break;
            }
            idx = next;
        }
        while idx < len {
            let next = self.next_char_boundary(idx);
            let ch = self.value[idx..next].chars().next().unwrap_or(' ');
            if ch.is_whitespace() {
                break;
            }
            idx = next;
        }
        idx
    }

    fn line_start(&self, pos: usize) -> usize {
        self.value[..pos].rfind('\n').map_or(0, |idx| idx + 1)
    }

    fn line_end(&self, pos: usize) -> usize {
        self.value[pos..]
            .find('\n')
            .map_or(self.value.len(), |off| pos + off)
    }

    fn move_vertical(&self, delta: isize) -> usize {
        let cur_start = self.line_start(self.cursor);
        let col_chars = self.value[cur_start..self.cursor].chars().count();
        if delta < 0 {
            if cur_start == 0 {
                return 0;
            }
            let prev_end = cur_start - 1;
            let prev_start = self.line_start(prev_end);
            nth_char_byte_offset(&self.value[prev_start..prev_end], col_chars) + prev_start
        } else {
            let cur_end = self.line_end(self.cursor);
            if cur_end >= self.value.len() {
                return self.value.len();
            }
            let next_start = cur_end + 1;
            let next_end = self.line_end(next_start);
            nth_char_byte_offset(&self.value[next_start..next_end], col_chars) + next_start
        }
    }

    fn insert(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        let clean: String = normalized
            .chars()
            .filter(|ch| !ch.is_control() || *ch == '\n' || *ch == '\t')
            .collect();
        if clean.is_empty() {
            return;
        }
        self.push_undo();
        self.delete_selection();
        self.value.insert_str(self.cursor, &clean);
        self.cursor += clean.len();
        self.anchor = self.cursor;
        cx.emit(ComposerEditorEvent::Changed);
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

        if key == "escape" {
            cx.emit(ComposerEditorEvent::Escape);
            return;
        }

        // Alt+1..9 selects an option in an active pending user-input banner.
        if mods.alt && !mods.control && !mods.shift && !mods.platform {
            if let Ok(digit) = key.parse::<usize>()
                && (1..=9).contains(&digit)
            {
                cx.emit(ComposerEditorEvent::OptionShortcut(digit - 1));
                cx.stop_propagation();
            }
            return;
        }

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
                "x" if !self.disabled => {
                    if self.has_selection() {
                        self.push_undo();
                        let (s, e) = self.selection_range();
                        cx.write_to_clipboard(ClipboardItem::new_string(
                            self.value[s..e].to_owned(),
                        ));
                        self.delete_selection();
                        cx.emit(ComposerEditorEvent::Changed);
                        cx.notify();
                    }
                    cx.stop_propagation();
                    return;
                }
                "v" if !self.disabled => {
                    if let Some(item) = cx.read_from_clipboard() {
                        for entry in item.entries() {
                            if let ClipboardEntry::Image(img) = entry {
                                cx.emit(ComposerEditorEvent::PasteImage(img.bytes.clone()));
                                cx.stop_propagation();
                                return;
                            }
                        }
                        for entry in item.entries() {
                            if let ClipboardEntry::ExternalPaths(ext) = entry {
                                let imgs: Vec<PathBuf> = ext
                                    .paths()
                                    .iter()
                                    .filter(|p| is_image_path(p))
                                    .cloned()
                                    .collect();
                                if !imgs.is_empty() {
                                    cx.emit(ComposerEditorEvent::PastePaths(imgs));
                                    cx.stop_propagation();
                                    return;
                                }
                            }
                        }
                        if let Some(text) = item.text() {
                            self.insert(&text, cx);
                        }
                    }
                    cx.stop_propagation();
                    return;
                }
                "z" if !self.disabled => {
                    if mods.shift {
                        self.redo(cx);
                    } else {
                        self.undo(cx);
                    }
                    cx.stop_propagation();
                    return;
                }
                "y" if !self.disabled => {
                    self.redo(cx);
                    cx.stop_propagation();
                    return;
                }
                "enter" => {
                    if !self.disabled {
                        cx.emit(ComposerEditorEvent::Submit);
                    }
                    cx.stop_propagation();
                    return;
                }
                "left" => {
                    self.cursor = self.prev_word_boundary(self.cursor);
                    if !mods.shift {
                        self.anchor = self.cursor;
                    }
                    cx.notify();
                    cx.stop_propagation();
                    return;
                }
                "right" => {
                    self.cursor = self.next_word_boundary(self.cursor);
                    if !mods.shift {
                        self.anchor = self.cursor;
                    }
                    cx.notify();
                    cx.stop_propagation();
                    return;
                }
                _ => return,
            }
        }

        if mods.platform || mods.alt {
            return;
        }

        if self.disabled {
            return;
        }

        match key {
            "enter" => {
                if self.enter_sends && !mods.shift {
                    cx.emit(ComposerEditorEvent::Submit);
                } else {
                    self.insert("\n", cx);
                }
                cx.stop_propagation();
            }
            "tab" => {
                self.insert("  ", cx);
                cx.stop_propagation();
            }
            "backspace" => {
                if self.has_selection() {
                    self.push_undo();
                    self.delete_selection();
                    cx.emit(ComposerEditorEvent::Changed);
                    cx.notify();
                } else {
                    let prev = self.prev_char_boundary(self.cursor);
                    if prev < self.cursor {
                        self.push_undo();
                        self.value.drain(prev..self.cursor);
                        self.cursor = prev;
                        self.anchor = prev;
                        cx.emit(ComposerEditorEvent::Changed);
                        cx.notify();
                    }
                }
                cx.stop_propagation();
            }
            "delete" => {
                if self.has_selection() {
                    self.push_undo();
                    self.delete_selection();
                    cx.emit(ComposerEditorEvent::Changed);
                    cx.notify();
                } else {
                    let next = self.next_char_boundary(self.cursor);
                    if next > self.cursor {
                        self.push_undo();
                        self.value.drain(self.cursor..next);
                        cx.emit(ComposerEditorEvent::Changed);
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
                    self.cursor = self.prev_char_boundary(self.cursor);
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
                    self.cursor = self.next_char_boundary(self.cursor);
                    if !mods.shift {
                        self.anchor = self.cursor;
                    }
                }
                cx.notify();
                cx.stop_propagation();
            }
            "up" => {
                self.cursor = self.move_vertical(-1);
                if !mods.shift {
                    self.anchor = self.cursor;
                }
                cx.notify();
                cx.stop_propagation();
            }
            "down" => {
                self.cursor = self.move_vertical(1);
                if !mods.shift {
                    self.anchor = self.cursor;
                }
                cx.notify();
                cx.stop_propagation();
            }
            "home" => {
                self.cursor = self.line_start(self.cursor);
                if !mods.shift {
                    self.anchor = self.cursor;
                }
                cx.notify();
                cx.stop_propagation();
            }
            "end" => {
                self.cursor = self.line_end(self.cursor);
                if !mods.shift {
                    self.anchor = self.cursor;
                }
                cx.notify();
                cx.stop_propagation();
            }
            _ => {
                if let Some(ch) = event.keystroke.key_char.as_deref() {
                    self.insert(ch, cx);
                    cx.stop_propagation();
                }
            }
        }
    }
}

fn nth_char_byte_offset(line: &str, target_char: usize) -> usize {
    line.char_indices()
        .nth(target_char)
        .map_or(line.len(), |(idx, _)| idx)
}

impl Render for ComposerEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let focused = self.focus.is_focused(window) && !self.disabled;
        let (sel_start, sel_end) = self.selection_range();
        let has_sel = sel_start != sel_end;
        let sel_bg = with_alpha(p.primary, if p.is_dark { 0x55 } else { 0x38 });

        let mut container = div()
            .id("composer-prompt-editor")
            .track_focus(&self.focus)
            .w_full()
            .min_h(rem(42.0))
            .max_h(rem(192.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .text_size(TypeScale::SM)
            .line_height(rem(21.0))
            .when(!self.disabled, |d| d.cursor(gpui::CursorStyle::IBeam))
            .when(self.disabled, |d| d.opacity(0.6))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    if !this.disabled {
                        this.focus.focus(window, cx);
                        this.cursor = this.value.len();
                        this.anchor = this.cursor;
                        cx.notify();
                    }
                }),
            )
            .on_key_down(cx.listener(Self::handle_key_down));

        if self.value.is_empty() {
            container = container.child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .when(focused, |row| {
                        row.child(div().w(px(1.5)).h(rem(17.0)).bg(rgba(p.primary)))
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(rgba(p.placeholder))
                            .child(self.placeholder.clone()),
                    ),
            );
            return container;
        }

        // Render line-by-line preserving empty lines, selection range, and live caret.
        let mut offset = 0usize;
        for (line_idx, raw_line) in self.value.split('\n').enumerate() {
            let line_start = offset;
            let line_end = line_start + raw_line.len();
            offset = line_end + 1;

            let mut row = div()
                .id(("composer-line", line_idx))
                .w_full()
                .min_h(rem(21.0))
                .flex()
                .flex_wrap()
                .items_center()
                .text_color(rgba(p.foreground));

            let line_has_sel = has_sel && sel_end > line_start && sel_start < line_end;
            let line_has_caret =
                focused && !has_sel && self.cursor >= line_start && self.cursor <= line_end;

            if line_has_sel {
                let s = sel_start.clamp(line_start, line_end) - line_start;
                let e = sel_end.clamp(line_start, line_end) - line_start;
                let before = &raw_line[..s];
                let selected = &raw_line[s..e];
                let after = &raw_line[e..];
                if !before.is_empty() {
                    row = row.child(before.to_owned());
                }
                if !selected.is_empty() {
                    row = row.child(
                        div()
                            .bg(rgba(sel_bg))
                            .rounded(px(2.0))
                            .child(selected.to_owned()),
                    );
                }
                if !after.is_empty() {
                    row = row.child(after.to_owned());
                }
            } else if line_has_caret {
                let c = self.cursor - line_start;
                let before = &raw_line[..c];
                let after = &raw_line[c..];
                if !before.is_empty() {
                    row = row.child(before.to_owned());
                }
                row = row.child(div().w(px(1.5)).h(rem(17.0)).bg(rgba(p.primary)));
                if !after.is_empty() {
                    row = row.child(after.to_owned());
                }
            } else if raw_line.is_empty() {
                row = row.child(" ");
            } else {
                row = row.child(raw_line.to_owned());
            }

            container = container.child(row);
        }

        container
    }
}

fn is_image_path(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp"
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nth_char_offset_handles_multibyte_utf8_and_clamps() {
        assert_eq!(nth_char_byte_offset("hello", 2), 2);
        assert_eq!(nth_char_byte_offset("αβγ", 2), "αβ".len());
        assert_eq!(nth_char_byte_offset("hi", 99), 2);
    }
}
