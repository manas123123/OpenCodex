//! Editable, wrapped text in the chat composer.

use std::{ops::Range, path::PathBuf, sync::Arc};

use gpui::{
    App, Bounds, ClipboardEntry, ClipboardItem, Context, CursorStyle, ElementInputHandler,
    EntityInputHandler, EventEmitter, FocusHandle, Focusable, HighlightStyle, Image, KeyDownEvent,
    MouseButton, Pixels, Point, ScrollHandle, StyledText, TextLayout, UTF16Selection, Window,
    canvas, div, fill, point, prelude::*, px, rgb, size,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::ui::design::{Colors, ui_size};

mod history;
use history::History;

#[derive(Default)]
pub(in crate::ui) struct Draft {
    text: String,
    anchor: usize,
    cursor: usize,
    history: History,
}

impl Draft {
    pub fn is_pristine(&self) -> bool {
        self.text.is_empty() && self.history.is_empty()
    }
}

#[derive(Clone)]
pub(in crate::ui) enum PastedImages {
    Bitmap(Arc<Image>),
    Files(Vec<PathBuf>),
}

pub(in crate::ui) struct ComposerInput {
    focus: FocusHandle,
    pub text: String,
    anchor: usize,
    cursor: usize,
    marked: Option<Range<usize>>,
    dragging: bool,
    layout: Option<TextLayout>,
    scroll: ScrollHandle,
    follow_caret: bool,
    colors: Colors,
    history: History,
    label: &'static str,
    enter_newline: bool,
}

impl EventEmitter<PastedImages> for ComposerInput {}

impl ComposerInput {
    pub fn new(colors: Colors, cx: &mut Context<Self>) -> Self {
        Self::named(colors, "Message", cx)
    }

    pub fn named(colors: Colors, label: &'static str, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            text: String::new(),
            anchor: 0,
            cursor: 0,
            marked: None,
            dragging: false,
            layout: None,
            scroll: ScrollHandle::new(),
            follow_caret: false,
            colors,
            history: History::default(),
            label,
            enter_newline: false,
        }
    }

    pub fn set_colors(&mut self, colors: Colors, cx: &mut Context<Self>) {
        self.colors = colors;
        cx.notify();
    }

    pub fn set_text(&mut self, value: &str, window: &mut Window, cx: &mut Context<Self>) {
        let end = self.to_utf16(self.text.len());
        self.replace_text_in_range(Some(0..end), value, window, cx);
    }

    pub fn set_enter_newline(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.enter_newline = enabled;
        cx.notify();
    }

    pub fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.swap_draft(Draft::default(), window, cx);
    }

    pub fn can_submit_from(&self, window: &Window) -> bool {
        self.focus.is_focused(window) && self.marked.is_none()
    }

    pub fn swap_draft(
        &mut self,
        draft: Draft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Draft {
        self.history.break_typing();
        let outgoing = Draft {
            text: std::mem::replace(&mut self.text, draft.text),
            anchor: std::mem::replace(&mut self.anchor, draft.anchor),
            cursor: std::mem::replace(&mut self.cursor, draft.cursor),
            history: std::mem::replace(&mut self.history, draft.history),
        };
        self.marked = None;
        self.dragging = false;
        self.follow_caret = true;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
        outgoing
    }

    fn selection(&self) -> Range<usize> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }

    fn move_to(&mut self, index: usize, extend: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.history.break_typing();
        self.cursor = index;
        if !extend {
            self.anchor = index;
        }
        self.follow_caret = true;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn index_at(&self, point: Point<Pixels>) -> usize {
        self.layout.as_ref().map_or(0, |layout| {
            let index = layout
                .index_for_position(point)
                .unwrap_or_else(|index| index);
            self.text.floor_char_boundary(index)
        })
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let modifiers = event.keystroke.modifiers;
        let key = event.keystroke.key.as_str();
        if key == "enter" && self.marked.is_some() {
            cx.stop_propagation();
            return;
        }
        let control = modifiers.control || modifiers.platform;
        match key {
            "z" | "y" if control => {
                if self.marked.is_none()
                    && self.history.restore(
                        key == "y" || modifiers.shift,
                        &mut self.text,
                        &mut self.anchor,
                        &mut self.cursor,
                    )
                {
                    self.follow_caret = true;
                    window.notify_text_input_changed(&self.focus);
                    cx.notify();
                }
            }
            "a" if control => {
                self.anchor = 0;
                self.move_to(self.text.len(), true, window, cx);
            }
            "c" | "x" if control => {
                let selection = self.selection();
                if !selection.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(
                        self.text[selection].to_owned(),
                    ));
                    if key == "x" {
                        self.replace_text_in_range(None, "", window, cx);
                    }
                }
            }
            "v" if control => {
                if let Some(clipboard) = cx.read_from_clipboard() {
                    if let Some(images) = clipboard.entries.iter().find_map(|entry| match entry {
                        ClipboardEntry::ExternalPaths(paths) if !paths.0.is_empty() => {
                            Some(PastedImages::Files(paths.0.to_vec()))
                        }
                        _ => None,
                    }) {
                        cx.emit(images);
                    } else if let Some(index) = clipboard
                        .entries
                        .iter()
                        .position(|entry| matches!(entry, ClipboardEntry::Image(_)))
                    {
                        if let Some(ClipboardEntry::Image(image)) =
                            clipboard.entries.into_iter().nth(index)
                        {
                            cx.emit(PastedImages::Bitmap(Arc::new(image)));
                        }
                    } else if let Some(text) = clipboard.text() {
                        self.history.break_typing();
                        self.replace_text_in_range(None, &text, window, cx);
                        self.history.break_typing();
                    }
                }
            }
            "backspace" | "delete" => {
                let range = self.selection().is_empty().then(|| {
                    let next = edge(&self.text, self.cursor, key == "delete", control);
                    self.to_utf16(self.cursor.min(next))..self.to_utf16(self.cursor.max(next))
                });
                self.replace_text_in_range(range, "", window, cx);
            }
            "left" | "right" => {
                let right = key == "right";
                let selection = self.selection();
                let next = if !modifiers.shift && !selection.is_empty() && !control {
                    if right {
                        selection.end
                    } else {
                        selection.start
                    }
                } else {
                    edge(&self.text, self.cursor, right, control)
                };
                self.move_to(next, modifiers.shift, window, cx);
            }
            "up" | "down" => {
                if let Some(position) = self
                    .layout
                    .as_ref()
                    .and_then(|layout| layout.position_for_index(self.cursor))
                {
                    let step = if key == "down" { 1.5 } else { -0.5 };
                    let next =
                        self.index_at(point(position.x, position.y + window.line_height() * step));
                    self.move_to(next, modifiers.shift, window, cx);
                }
            }
            "home" | "end" => {
                let next = if key == "home" {
                    if control {
                        0
                    } else {
                        self.text[..self.cursor].rfind('\n').map_or(0, |i| i + 1)
                    }
                } else if control {
                    self.text.len()
                } else {
                    self.text[self.cursor..]
                        .find('\n')
                        .map_or(self.text.len(), |i| self.cursor + i)
                };
                self.move_to(next, modifiers.shift, window, cx);
            }
            "enter" if modifiers.shift || (self.enter_newline && !control) => {
                self.replace_text_in_range(None, "\n", window, cx)
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    fn byte_offset(&self, utf16: usize) -> usize {
        utf16_offset(&self.text, utf16)
    }

    fn to_utf16(&self, offset: usize) -> usize {
        self.text[..offset].encode_utf16().count()
    }

    fn replace(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        composing: bool,
    ) -> Option<Range<usize>> {
        let implicit_range = range.is_none();
        let range = range
            .map(|r| self.byte_offset(r.start)..self.byte_offset(r.end))
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.selection());
        if range.start > range.end || (range.is_empty() && text.is_empty()) {
            return None;
        }
        let typing = !composing
            && self.marked.is_none()
            && implicit_range
            && range.is_empty()
            && !text.contains(['\r', '\n'])
            && text.graphemes(true).count() == 1;
        self.history.record(
            &self.text,
            self.anchor,
            self.cursor,
            typing,
            self.marked.is_some(),
        );
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        self.text.replace_range(range.clone(), &text);
        self.cursor = range.start + text.len();
        self.anchor = self.cursor;
        self.follow_caret = true;
        self.marked = None;
        Some(range.start..self.cursor)
    }
}

fn utf16_offset(text: &str, offset: usize) -> usize {
    let mut units = 0;
    for (byte, ch) in text.char_indices() {
        if units >= offset {
            return byte;
        }
        units += ch.len_utf16();
    }
    text.len()
}

fn edge(text: &str, cursor: usize, forward: bool, word: bool) -> usize {
    if word {
        let words = text.unicode_word_indices();
        if forward {
            words
                .map(|(i, word)| i + word.len())
                .find(|&end| end > cursor)
                .unwrap_or(text.len())
        } else {
            words
                .map(|(i, _)| i)
                .take_while(|&start| start < cursor)
                .last()
                .unwrap_or(0)
        }
    } else if forward {
        cursor + text[cursor..].graphemes(true).next().map_or(0, str::len)
    } else {
        text[..cursor]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(index, _)| index)
    }
}

impl Focusable for ComposerInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl EntityInputHandler for ComposerInput {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let start = self.byte_offset(range.start);
        let end = self.byte_offset(range.end);
        actual.replace(self.to_utf16(start)..self.to_utf16(end));
        Some(self.text.get(start..end)?.to_owned())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let range = self.selection();
        Some(UTF16Selection {
            range: self.to_utf16(range.start)..self.to_utf16(range.end),
            reversed: self.cursor < self.anchor,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked
            .as_ref()
            .map(|range| self.to_utf16(range.start)..self.to_utf16(range.end))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.replace(range, text, false).is_some() {
            window.notify_text_input_changed(&self.focus);
            cx.notify();
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(marked) = self.replace(range, text, true) {
            if let Some(selected) = selected {
                let text = &self.text[marked.clone()];
                self.anchor = marked.start + utf16_offset(text, selected.start);
                self.cursor = marked.start + utf16_offset(text, selected.end);
            }
            self.marked = (!marked.is_empty()).then_some(marked);
            window.notify_text_input_changed(&self.focus);
            cx.notify();
        }
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let layout = self.layout.as_ref()?;
        let start = layout.position_for_index(self.byte_offset(range.start))?;
        let end = layout
            .position_for_index(self.byte_offset(range.end))
            .unwrap_or(start);
        Some(Bounds::new(
            start,
            size(
                if start.y == end.y {
                    (end.x - start.x).max(px(1.))
                } else {
                    bounds.size.width
                },
                window.line_height(),
            ),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.to_utf16(self.index_at(point)))
    }

    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.anchor = self.byte_offset(range.start);
        self.move_to(self.byte_offset(range.end), true, window, cx);
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.text.encode_utf16().count())
    }
}

impl gpui::Render for ComposerInput {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let empty = self.text.is_empty();
        let placeholder = if self.label == "Message" {
            "Ask Codex to help with a task…"
        } else {
            self.label
        };
        let text = if empty {
            placeholder.into()
        } else if self.text.ends_with('\n') {
            format!("{}\u{200b}", self.text)
        } else {
            self.text.clone()
        };
        let selection = self.selection();
        let styled = StyledText::new(text).with_highlights((!selection.is_empty()).then_some((
            selection,
            HighlightStyle {
                background_color: Some(rgb(self.colors.focus).opacity(0.32).into()),
                ..Default::default()
            },
        )));
        let layout = styled.layout().clone();
        self.layout = Some(layout.clone());
        let input = cx.entity();
        let semantic_input = input.downgrade();
        let focus = self.focus.clone();
        let cursor = self.cursor;
        let text_color = self.colors.text;
        let scroll = self.scroll.clone();
        let follow = std::mem::take(&mut self.follow_caret);

        div()
            .id(("composer-edit", input.entity_id()))
            .role(gpui::Role::MultilineTextInput)
            .aria_label(self.label)
            .aria_value(self.text.clone())
            .aria_placeholder(placeholder)
            .on_a11y_action(gpui::AccessibleAction::SetValue, move |data, window, cx| {
                if let Some(gpui::accesskit::ActionData::Value(value)) = data {
                    let _ = semantic_input.update(cx, |input, cx| {
                        let end = input.to_utf16(input.text.len());
                        input.replace_text_in_range(Some(0..end), value, window, cx);
                    });
                }
            })
            .relative()
            .w_full()
            .min_h(ui_size(if self.label == "Message" { 53. } else { 25. }))
            .max_h(ui_size(125.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .track_focus(&self.focus)
            .tab_stop(true)
            .cursor(CursorStyle::IBeam)
            .text_size(ui_size(13.))
            .line_height(ui_size(20.))
            .font_weight(gpui::FontWeight::NORMAL)
            .text_color(rgb(if empty {
                self.colors.secondary_text
            } else {
                text_color
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                    window.focus(&this.focus, cx);
                    this.dragging = true;
                    this.move_to(
                        this.index_at(event.position),
                        event.modifiers.shift,
                        window,
                        cx,
                    );
                }),
            )
            .on_mouse_move(
                cx.listener(|this, event: &gpui::MouseMoveEvent, window, cx| {
                    if this.dragging && event.pressed_button == Some(MouseButton::Left) {
                        this.move_to(this.index_at(event.position), true, window, cx);
                    }
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.dragging = false),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.dragging = false),
            )
            .on_key_down(cx.listener(Self::on_key))
            .child(styled)
            .child(
                canvas(
                    |bounds, _, _| bounds,
                    move |bounds, _, window, cx| {
                        window.handle_input(
                            &focus,
                            ElementInputHandler::new(bounds, input.clone()),
                            cx,
                        );
                        if focus.is_focused(window)
                            && let Some(caret) = layout.position_for_index(cursor)
                        {
                            let height = window.line_height();
                            window.paint_quad(fill(
                                Bounds::new(caret, size(px(1.), height)),
                                rgb(text_color),
                            ));
                            if follow {
                                let visible = scroll.bounds();
                                let correction = if caret.y < visible.top() {
                                    visible.top() - caret.y
                                } else if caret.y + height > visible.bottom() {
                                    visible.bottom() - caret.y - height
                                } else {
                                    px(0.)
                                };
                                if correction != px(0.) {
                                    let scroll = scroll.clone();
                                    window.on_next_frame(move |window, _| {
                                        let offset = scroll.offset();
                                        scroll.set_offset(point(offset.x, offset.y + correction));
                                        window.refresh();
                                    });
                                }
                            }
                        }
                    },
                )
                .absolute()
                .inset_0(),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn keyboard_edits_the_draft_and_uses_the_clipboard(cx: &mut gpui::TestAppContext) {
        let window = cx.add_window(|window, cx| {
            let composer = ComposerInput::new(crate::ui::design::DARK, cx);
            window.focus(&composer.focus, cx);
            composer
        });
        let handle: gpui::AnyWindowHandle = window.into();
        cx.run_until_parked();
        cx.write_to_clipboard(ClipboardItem::new_string("first\r\nsecond".into()));
        cx.simulate_keystrokes(handle, "ctrl-v ctrl-end shift-home ctrl-c");
        assert_eq!(
            cx.read_from_clipboard()
                .and_then(|item| item.text())
                .as_deref(),
            Some("second")
        );
        cx.simulate_keystrokes(handle, "ctrl-x");
        window
            .read_with(cx, |editor, _| assert_eq!(editor.text, "first\n"))
            .unwrap();
        cx.simulate_keystrokes(handle, "ctrl-z");
        window
            .read_with(cx, |editor, _| assert_eq!(editor.text, "first\nsecond"))
            .unwrap();
        cx.simulate_keystrokes(handle, "ctrl-y ctrl-a ctrl-v shift-enter");
        window
            .read_with(cx, |editor, _| assert_eq!(editor.text, "second\n"))
            .unwrap();
    }

    #[test]
    fn movement_respects_graphemes_and_utf16_offsets() {
        let text = "a👩‍💻 café";
        let emoji_end = "a👩‍💻".len();
        assert_eq!(edge(text, 1, true, false), emoji_end);
        assert_eq!(edge(text, emoji_end, false, false), 1);
        assert_eq!(edge(text, text.len(), false, true), emoji_end + 1);
        assert_eq!(utf16_offset(text, "a👩‍💻".encode_utf16().count()), emoji_end);
    }
}
