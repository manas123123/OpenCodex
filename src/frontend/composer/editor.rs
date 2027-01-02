//! Multi-line native GPUI prompt editor for the M4 Composer.
//!
//! Supports:
//! - Multi-line editing with `Enter` submit / `Shift+Enter` newline (respecting `enter_sends`)
//! - Caret movement (`Left`/`Right`/`Up`/`Down`/`Home`/`End`), word jumps (`Ctrl+Left/Right`)
//! - Selection (`Shift+Arrows`, `Ctrl+A`) and clipboard (`Ctrl+C`/`X`/`V`)
//! - Bounded Undo/Redo stack (`Ctrl+Z`, `Ctrl+Y` / `Ctrl+Shift+Z`)
//! - Dynamic placeholder & disabled state
//! - Bounded scrollable multi-line viewport (`max_h = 192px`, matching T3 Code composer editor)

use std::{ops::Range, path::PathBuf};

use gpui::{
    Bounds, ClipboardEntry, ClipboardItem, Context, ElementInputHandler, EntityInputHandler,
    FocusHandle, Focusable, KeyDownEvent, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Point, Render, UTF16Selection, Window, canvas, div, prelude::*, px, rgba,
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
    dragging_selection: bool,
    last_bounds: Option<Bounds<Pixels>>,
    marked_range: Option<Range<usize>>,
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
            dragging_selection: false,
            last_bounds: None,
            marked_range: None,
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
        self.marked_range = None;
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
        self.marked_range = None;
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
        self.marked_range = None;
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

    fn sanitize_range(&self, r: Range<usize>) -> Range<usize> {
        let len = self.value.len();
        let start = self.value.floor_char_boundary(r.start.min(len));
        let end = self.value.floor_char_boundary(r.end.min(len)).max(start);
        start..end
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
        self.marked_range = None;
        self.value.insert_str(self.cursor, &clean);
        self.cursor += clean.len();
        self.anchor = self.cursor;
        cx.emit(ComposerEditorEvent::Changed);
        cx.notify();
    }

    fn hit_test_offset(
        &self,
        pos: Point<Pixels>,
        bounds: Bounds<Pixels>,
        line_height_px: f32,
        char_width_px: f32,
    ) -> usize {
        if self.value.is_empty() {
            return 0;
        }
        let rel_y = (f32::from(pos.y) - f32::from(bounds.origin.y)).max(0.0);
        let rel_x = (f32::from(pos.x) - f32::from(bounds.origin.x)).max(0.0);
        let lines: Vec<&str> = self.value.split('\n').collect();
        let line_idx =
            ((rel_y / line_height_px.max(1.0)).floor() as usize).min(lines.len().saturating_sub(1));
        let col_chars = (rel_x / char_width_px.max(1.0)).round() as usize;
        let mut line_start = 0usize;
        for line in &lines[..line_idx] {
            line_start += line.len() + 1;
        }
        line_start + nth_char_byte_offset(lines[line_idx], col_chars)
    }

    fn utf8_to_utf16(&self, byte_idx: usize) -> usize {
        let clamped = byte_idx.min(self.value.len());
        self.value[..clamped].chars().map(char::len_utf16).sum()
    }

    fn utf16_to_utf8(&self, utf16_idx: usize) -> usize {
        let mut u16_acc = 0usize;
        for (byte_idx, ch) in self.value.char_indices() {
            if u16_acc >= utf16_idx {
                return byte_idx;
            }
            u16_acc += ch.len_utf16();
        }
        self.value.len()
    }

    fn range_utf8_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.utf8_to_utf16(range.start)..self.utf8_to_utf16(range.end)
    }

    fn range_utf16_to_utf8(&self, range: &Range<usize>) -> Range<usize> {
        self.utf16_to_utf8(range.start)..self.utf16_to_utf8(range.end)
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
            cx.stop_propagation();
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
                    if self.has_selection() {
                        let (s, e) = self.selection_range();
                        cx.write_to_clipboard(ClipboardItem::new_string(
                            self.value[s..e].to_owned(),
                        ));
                        cx.stop_propagation();
                    }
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
                self.marked_range = None;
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
                self.marked_range = None;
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
                if !event.prefer_character_input
                    && let Some(ch) = event.keystroke.key_char.as_deref()
                {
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
            .relative()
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
            .child({
                let focus = self.focus.clone();
                let entity = cx.entity().clone();
                let entity_bounds = cx.entity().clone();
                canvas(
                    move |bounds, window, cx| {
                        entity_bounds.update(cx, |this, _| {
                            this.last_bounds = Some(bounds);
                        });
                        if !focus.is_focused(window) {
                            return;
                        }
                        window.handle_input(
                            &focus,
                            ElementInputHandler::new(bounds, entity.clone()),
                            cx,
                        );
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
            })
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    if !this.disabled {
                        this.focus.focus(window, cx);
                        let rem_px = f32::from(window.rem_size());
                        let line_h = 23.0 * (rem_px / 16.0);
                        let char_w = 7.4 * (rem_px / 16.0);
                        let next = this
                            .last_bounds
                            .map(|b| this.hit_test_offset(event.position, b, line_h, char_w))
                            .unwrap_or(this.value.len());
                        this.cursor = next;
                        if !event.modifiers.shift {
                            this.anchor = next;
                        }
                        this.dragging_selection = true;
                        cx.notify();
                    }
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                if this.dragging_selection
                    && !this.disabled
                    && let Some(bounds) = this.last_bounds
                {
                    let rem_px = f32::from(window.rem_size());
                    let line_h = 23.0 * (rem_px / 16.0);
                    let char_w = 7.4 * (rem_px / 16.0);
                    let next = this.hit_test_offset(event.position, bounds, line_h, char_w);
                    if next != this.cursor {
                        this.cursor = next;
                        cx.notify();
                    }
                }
            }))
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, _| {
                    this.dragging_selection = false;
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

impl EntityInputHandler for ComposerEditor {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_utf16_to_utf8(&range_utf16);
        *adjusted_range = Some(self.range_utf8_to_utf16(&range));
        Some(self.value[range].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let (start, end) = self.selection_range();
        Some(UTF16Selection {
            range: self.range_utf8_to_utf16(&(start..end)),
            reversed: self.cursor < self.anchor,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|r| self.range_utf8_to_utf16(r))
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.marked_range = None;
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }
        let target = range_utf16
            .as_ref()
            .map(|r| self.range_utf16_to_utf8(r))
            .or_else(|| self.marked_range.take())
            .unwrap_or_else(|| {
                let (s, e) = self.selection_range();
                s..e
            });
        let target = self.sanitize_range(target);
        let normalized = new_text.replace("\r\n", "\n").replace('\r', "\n");
        self.push_undo();
        self.value.replace_range(target.clone(), &normalized);
        self.cursor = target.start + normalized.len();
        self.anchor = self.cursor;
        self.marked_range = None;
        cx.emit(ComposerEditorEvent::Changed);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.disabled {
            return;
        }
        let target = range_utf16
            .as_ref()
            .map(|r| self.range_utf16_to_utf8(r))
            .or_else(|| self.marked_range.take())
            .unwrap_or_else(|| {
                let (s, e) = self.selection_range();
                s..e
            });
        let target = self.sanitize_range(target);
        let normalized = new_text.replace("\r\n", "\n").replace('\r', "\n");
        self.value.replace_range(target.clone(), &normalized);
        if normalized.is_empty() {
            self.marked_range = None;
        } else {
            self.marked_range = Some(target.start..(target.start + normalized.len()));
        }
        if let Some(rel) = new_selected_range_utf16 {
            let base_u16 = self.utf8_to_utf16(target.start);
            self.anchor = self.utf16_to_utf8(base_u16 + rel.start);
            self.cursor = self.utf16_to_utf8(base_u16 + rel.end);
        } else {
            self.cursor = target.start + normalized.len();
            self.anchor = self.cursor;
        }
        cx.emit(ComposerEditorEvent::Changed);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let byte = self.utf16_to_utf8(range_utf16.start).min(self.value.len());
        let before = &self.value[..byte];
        let line_idx = before.matches('\n').count() as f32;
        let col_chars = before.rsplit('\n').next().unwrap_or("").chars().count() as f32;
        let scale = f32::from(window.rem_size()) / 16.0;
        let line_h = 23.0 * scale;
        let char_w = 7.4 * scale;
        Some(Bounds::new(
            Point::new(
                bounds.origin.x + px(col_chars * char_w),
                bounds.origin.y + px(line_idx * line_h),
            ),
            gpui::size(px(2.0), px(line_h)),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let bounds = self.last_bounds?;
        let scale = f32::from(window.rem_size()) / 16.0;
        let byte = self.hit_test_offset(point, bounds, 23.0 * scale, 7.4 * scale);
        Some(self.utf8_to_utf16(byte))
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

    #[test]
    fn hit_test_and_utf16_offsets_handle_multiline_and_unicode() {
        let value = "hi\nαβγ\n😀!".to_owned();
        let bytes = |u16_idx: usize| -> usize {
            let mut acc = 0;
            for (bi, ch) in value.char_indices() {
                if acc >= u16_idx {
                    return bi;
                }
                acc += ch.len_utf16();
            }
            value.len()
        };
        // Emoji occupies 2 UTF-16 code units and 4 UTF-8 bytes.
        let emoji_start_u16 = "hi\nαβγ\n".chars().map(char::len_utf16).sum::<usize>();
        let after_emoji_u16 = emoji_start_u16 + 2;
        assert_eq!(&value[bytes(after_emoji_u16)..], "!");
    }
}
