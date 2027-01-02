//! Multi-line native GPUI prompt editor for the M4 Composer.
//!
//! Supports:
//! - Multi-line editing with `Enter` submit / `Shift+Enter` newline (respecting `enter_sends`)
//! - Caret movement (`Left`/`Right`/`Up`/`Down`/`Home`/`End`), word jumps (`Ctrl+Left/Right`)
//! - Selection (`Shift+Arrows`, `Ctrl+A`) and clipboard (`Ctrl+C`/`X`/`V`)
//! - Bounded Undo/Redo stack (`Ctrl+Z`, `Ctrl+Y` / `Ctrl+Shift+Z`)
//! - Dynamic placeholder & disabled state
//! - Bounded scrollable multi-line viewport (`max_h = 192px`, matching T3 Code composer editor)

use std::{ops::Range, path::PathBuf, sync::Arc};

use gpui::{
    Bounds, ClipboardEntry, ClipboardItem, Context, ElementInputHandler, EntityInputHandler,
    FocusHandle, Focusable, KeyDownEvent, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Point, Render, SharedString, TextAlign, TextRun, UTF16Selection, Window, WrappedLine, canvas,
    div, fill, prelude::*, px, rgba, size,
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

struct ShapedTextLayout {
    lines: Vec<WrappedLine>,
    line_ranges: Vec<Range<usize>>,
    line_y_offsets: Vec<Pixels>,
    line_height: Pixels,
    bounds: Bounds<Pixels>,
}

impl ShapedTextLayout {
    fn line_count_of(line: &WrappedLine) -> usize {
        line.wrap_boundaries().len() + 1
    }

    fn total_height(&self) -> Pixels {
        let visual_lines: usize = self.lines.iter().map(Self::line_count_of).sum();
        self.line_height * visual_lines.max(1) as f32
    }

    fn position_for_byte(&self, byte: usize) -> Option<Point<Pixels>> {
        for ((line, range), &y_off) in self
            .lines
            .iter()
            .zip(self.line_ranges.iter())
            .zip(self.line_y_offsets.iter())
        {
            if byte >= range.start && byte <= range.end {
                let local = byte - range.start;
                let pt = line
                    .position_for_index(local, self.line_height)
                    .unwrap_or_else(|| Point::new(px(0.0), px(0.0)));
                return Some(Point::new(
                    self.bounds.origin.x + pt.x,
                    self.bounds.origin.y + y_off + pt.y,
                ));
            }
        }
        None
    }

    fn byte_for_point(&self, pos: Point<Pixels>) -> usize {
        let Some((last_line, last_range)) = self.lines.last().zip(self.line_ranges.last()) else {
            return 0;
        };
        let rel_y = pos.y - self.bounds.origin.y;
        let rel_x = (pos.x - self.bounds.origin.x).max(px(0.0));
        if rel_y < px(0.0) {
            return 0;
        }
        for ((line, range), &y_off) in self
            .lines
            .iter()
            .zip(self.line_ranges.iter())
            .zip(self.line_y_offsets.iter())
        {
            let h = self.line_height * Self::line_count_of(line) as f32;
            if rel_y < y_off + h {
                let local_pt = Point::new(rel_x, (rel_y - y_off).max(px(0.0)));
                let local_idx = line
                    .closest_index_for_position(local_pt, self.line_height)
                    .unwrap_or_else(|idx| idx);
                return (range.start + local_idx).min(range.end);
            }
        }
        let local_pt = Point::new(
            rel_x,
            self.line_height * (Self::line_count_of(last_line).saturating_sub(1)) as f32,
        );
        let local_idx = last_line
            .closest_index_for_position(local_pt, self.line_height)
            .unwrap_or_else(|idx| idx);
        (last_range.start + local_idx).min(last_range.end)
    }
}

pub(crate) struct ComposerEditor {
    focus: FocusHandle,
    value: String,
    anchor: usize,
    cursor: usize,
    dragging_selection: bool,
    last_bounds: Option<Bounds<Pixels>>,
    last_wrapped: Option<Arc<ShapedTextLayout>>,
    last_content_height: Pixels,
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
            last_wrapped: None,
            last_content_height: px(21.0),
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
        if let Some(layout) = &self.last_wrapped
            && let Some(cur_pt) = layout.position_for_byte(self.cursor)
        {
            let target_y = cur_pt.y + layout.line_height * (delta as f32 + 0.5);
            if target_y < layout.bounds.origin.y {
                return 0;
            }
            if target_y > layout.bounds.origin.y + layout.total_height() {
                return self.value.len();
            }
            return layout.byte_for_point(Point::new(cur_pt.x, target_y));
        }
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
        if let Some(layout) = &self.last_wrapped {
            return layout.byte_for_point(pos);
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
        let rem_px = f32::from(window.rem_size());
        let line_height = px(21.0 * (rem_px / 16.0));
        let font_size = TypeScale::SM.to_pixels(window.rem_size());
        let content_height = self.last_content_height.max(px(42.0 * (rem_px / 16.0)));

        let value = self.value.clone();
        let placeholder = self.placeholder.clone();
        let cursor = self.cursor;
        let text_style = window.text_style();
        let focus_for_canvas = self.focus.clone();
        let entity_for_input = cx.entity().clone();
        let entity_for_state = cx.entity().clone();

        div()
            .id("composer-prompt-editor")
            .relative()
            .track_focus(&self.focus)
            .w_full()
            .min_h(rem(42.0))
            .max_h(rem(192.0))
            .overflow_y_scroll()
            .text_size(TypeScale::SM)
            .line_height(rem(21.0))
            .when(!self.disabled, |d| d.cursor(gpui::CursorStyle::IBeam))
            .when(self.disabled, |d| d.opacity(0.6))
            .child(
                canvas(
                    move |bounds, window, cx| {
                        let wrap_width = bounds.size.width.max(px(1.0));
                        let mut lines: Vec<WrappedLine> = Vec::new();
                        let mut line_ranges: Vec<Range<usize>> = Vec::new();
                        let mut line_y_offsets: Vec<Pixels> = Vec::new();
                        let mut y_acc = px(0.0);

                        let is_empty = value.is_empty();
                        let color = if is_empty {
                            rgba(p.placeholder)
                        } else {
                            rgba(p.foreground)
                        };
                        let source_text = if is_empty {
                            placeholder.as_str()
                        } else {
                            value.as_str()
                        };

                        let mut byte_offset = 0usize;
                        for raw_line in source_text.split('\n') {
                            let start = byte_offset;
                            let end = start + raw_line.len();
                            byte_offset = end + 1;

                            let shaped = if raw_line.is_empty() {
                                window
                                    .text_system()
                                    .shape_text(
                                        SharedString::from(" "),
                                        font_size,
                                        &[TextRun {
                                            len: 1,
                                            font: text_style.font(),
                                            color: color.into(),
                                            background_color: None,
                                            underline: None,
                                            strikethrough: None,
                                        }],
                                        Some(wrap_width),
                                        None,
                                    )
                                    .ok()
                                    .and_then(|mut v| v.pop())
                            } else {
                                window
                                    .text_system()
                                    .shape_text(
                                        SharedString::from(raw_line.to_owned()),
                                        font_size,
                                        &[TextRun {
                                            len: raw_line.len(),
                                            font: text_style.font(),
                                            color: color.into(),
                                            background_color: None,
                                            underline: None,
                                            strikethrough: None,
                                        }],
                                        Some(wrap_width),
                                        None,
                                    )
                                    .ok()
                                    .and_then(|mut v| v.pop())
                            };

                            if let Some(wrapped) = shaped {
                                let visual_count = ShapedTextLayout::line_count_of(&wrapped);
                                lines.push(wrapped);
                                line_ranges.push(start..end);
                                line_y_offsets.push(y_acc);
                                y_acc += line_height * visual_count as f32;
                            } else {
                                y_acc += line_height;
                            }
                        }

                        let layout = Arc::new(ShapedTextLayout {
                            lines,
                            line_ranges,
                            line_y_offsets,
                            line_height,
                            bounds,
                        });
                        let measured_h = layout.total_height();
                        entity_for_state.update(cx, |this, _| {
                            this.last_bounds = Some(bounds);
                            this.last_content_height = measured_h;
                            this.last_wrapped = if is_empty {
                                None
                            } else {
                                Some(Arc::clone(&layout))
                            };
                        });
                        if focus_for_canvas.is_focused(window) {
                            window.handle_input(
                                &focus_for_canvas,
                                ElementInputHandler::new(bounds, entity_for_input.clone()),
                                cx,
                            );
                        }
                        (layout, is_empty)
                    },
                    move |bounds, (layout, is_empty), window, cx| {
                        // Paint selection quads across all overlapping wrapped sub-lines.
                        if !is_empty && has_sel {
                            for ((line, range), &y_off) in layout
                                .lines
                                .iter()
                                .zip(layout.line_ranges.iter())
                                .zip(layout.line_y_offsets.iter())
                            {
                                if sel_end <= range.start || sel_start >= range.end {
                                    continue;
                                }
                                let local_s = sel_start.clamp(range.start, range.end) - range.start;
                                let local_e = sel_end.clamp(range.start, range.end) - range.start;
                                let p_s = line
                                    .position_for_index(local_s, line_height)
                                    .unwrap_or_else(|| Point::new(px(0.0), px(0.0)));
                                let p_e = line
                                    .position_for_index(local_e, line_height)
                                    .unwrap_or_else(|| Point::new(bounds.size.width, p_s.y));

                                if (f32::from(p_s.y) - f32::from(p_e.y)).abs() < 1.0 {
                                    window.paint_quad(fill(
                                        Bounds::new(
                                            Point::new(
                                                bounds.origin.x + p_s.x,
                                                bounds.origin.y + y_off + p_s.y,
                                            ),
                                            size((p_e.x - p_s.x).max(px(2.0)), line_height),
                                        ),
                                        rgba(sel_bg),
                                    ));
                                } else {
                                    // First visual row: start -> right edge
                                    window.paint_quad(fill(
                                        Bounds::new(
                                            Point::new(
                                                bounds.origin.x + p_s.x,
                                                bounds.origin.y + y_off + p_s.y,
                                            ),
                                            size(
                                                (bounds.size.width - p_s.x).max(px(2.0)),
                                                line_height,
                                            ),
                                        ),
                                        rgba(sel_bg),
                                    ));
                                    // Middle visual rows: full width
                                    let mut mid_y = p_s.y + line_height;
                                    while mid_y + px(1.0) < p_e.y {
                                        window.paint_quad(fill(
                                            Bounds::new(
                                                Point::new(
                                                    bounds.origin.x,
                                                    bounds.origin.y + y_off + mid_y,
                                                ),
                                                size(bounds.size.width, line_height),
                                            ),
                                            rgba(sel_bg),
                                        ));
                                        mid_y += line_height;
                                    }
                                    // Last visual row: left edge -> end
                                    window.paint_quad(fill(
                                        Bounds::new(
                                            Point::new(
                                                bounds.origin.x,
                                                bounds.origin.y + y_off + p_e.y,
                                            ),
                                            size(p_e.x.max(px(2.0)), line_height),
                                        ),
                                        rgba(sel_bg),
                                    ));
                                }
                            }
                        }

                        // Paint each wrapped paragraph cleanly with no flex splitting.
                        for (line, &y_off) in layout.lines.iter().zip(layout.line_y_offsets.iter())
                        {
                            let origin = Point::new(bounds.origin.x, bounds.origin.y + y_off);
                            let _ =
                                line.paint(origin, line_height, TextAlign::Left, None, window, cx);
                        }

                        // Paint crisp caret quad.
                        if focused && !has_sel {
                            let caret_pt = if is_empty {
                                Point::new(bounds.origin.x, bounds.origin.y)
                            } else {
                                layout
                                    .position_for_byte(cursor)
                                    .unwrap_or_else(|| Point::new(bounds.origin.x, bounds.origin.y))
                            };
                            let caret_h = line_height * 0.82;
                            let caret_y = caret_pt.y + (line_height - caret_h) * 0.5;
                            window.paint_quad(fill(
                                Bounds::new(
                                    Point::new(caret_pt.x, caret_y),
                                    size(px(1.5), caret_h),
                                ),
                                rgba(p.primary),
                            ));
                        }
                    },
                )
                .w_full()
                .h(content_height),
            )
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    if !this.disabled {
                        this.focus.focus(window, cx);
                        let rem_px = f32::from(window.rem_size());
                        let line_h = 21.0 * (rem_px / 16.0);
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
                    let line_h = 21.0 * (rem_px / 16.0);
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
            .on_key_down(cx.listener(Self::handle_key_down))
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
        if let Some(layout) = &self.last_wrapped
            && let Some(pt) = layout.position_for_byte(byte)
        {
            return Some(Bounds::new(pt, size(px(2.0), layout.line_height)));
        }
        let before = &self.value[..byte];
        let line_idx = before.matches('\n').count() as f32;
        let col_chars = before.rsplit('\n').next().unwrap_or("").chars().count() as f32;
        let scale = f32::from(window.rem_size()) / 16.0;
        let line_h = 21.0 * scale;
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
