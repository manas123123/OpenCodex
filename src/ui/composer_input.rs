//! Small single-line GPUI text field for the first text-only pipeline.

use crate::ui::design::ui_size;

use std::ops::Range;

use gpui::{
    App, Bounds, Context, CursorStyle, Element, ElementId, ElementInputHandler, Entity,
    EntityInputHandler, FocusHandle, Focusable, GlobalElementId, KeyDownEvent, LayoutId,
    MouseButton, PaintQuad, Pixels, ShapedLine, Style, TextRun, UTF16Selection, Window, div, fill,
    point, prelude::*, relative, rgb, size,
};

use crate::ui::design::Colors;

pub(in crate::ui) struct ComposerInput {
    focus: FocusHandle,
    pub text: String,
    selection: Range<usize>,
    colors: Colors,
}

impl ComposerInput {
    pub fn new(colors: Colors, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            text: String::new(),
            selection: 0..0,
            colors,
        }
    }

    pub fn set_colors(&mut self, colors: Colors, cx: &mut Context<Self>) {
        self.colors = colors;
        cx.notify();
    }

    pub fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_text(String::new(), window, cx);
    }

    pub fn set_text(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.text = text;
        let end = self.text.len();
        self.selection = end..end;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "backspace" => {
                if self.selection.is_empty() && self.selection.start > 0 {
                    let previous = self.text[..self.selection.start]
                        .char_indices()
                        .last()
                        .map_or(0, |(i, _)| i);
                    self.selection.start = previous;
                }
                self.replace_text_in_range(None, "", window, cx);
            }
            "delete" => {
                if self.selection.is_empty() && self.selection.end < self.text.len() {
                    let next = self.text[self.selection.end..]
                        .chars()
                        .next()
                        .map_or(0, char::len_utf8);
                    self.selection.end += next;
                }
                self.replace_text_in_range(None, "", window, cx);
            }
            "left" => {
                let pos = self.selection.start;
                let previous = self.text[..pos].char_indices().last().map_or(0, |(i, _)| i);
                self.selection = previous..previous;
                window.notify_text_selection_changed(&self.focus);
                cx.notify();
            }
            "right" => {
                let pos = self.selection.end;
                let next = pos + self.text[pos..].chars().next().map_or(0, char::len_utf8);
                self.selection = next..next;
                window.notify_text_selection_changed(&self.focus);
                cx.notify();
            }
            "a" if event.keystroke.modifiers.control => {
                self.selection = 0..self.text.len();
                window.notify_text_selection_changed(&self.focus);
                cx.notify();
            }
            _ => {}
        }
    }

    fn byte_offset_from_utf16(&self, offset: usize) -> usize {
        let mut units = 0;
        for (byte, ch) in self.text.char_indices() {
            if units >= offset {
                return byte;
            }
            units += ch.len_utf16();
        }
        self.text.len()
    }

    fn to_utf16(&self, offset: usize) -> usize {
        self.text[..offset.min(self.text.len())]
            .encode_utf16()
            .count()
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
        let start = self.byte_offset_from_utf16(range.start);
        let end = self.byte_offset_from_utf16(range.end);
        actual.replace(self.to_utf16(start)..self.to_utf16(end));
        Some(self.text.get(start..end)?.to_owned())
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.to_utf16(self.selection.start)..self.to_utf16(self.selection.end),
            reversed: false,
        })
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        None
    }
    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {}
    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range
            .map(|r| self.byte_offset_from_utf16(r.start)..self.byte_offset_from_utf16(r.end))
            .unwrap_or(self.selection.clone());
        if range.start > range.end || range.end > self.text.len() {
            return;
        }
        let clean = new_text.replace(['\r', '\n'], " ");
        self.text.replace_range(range.clone(), &clean);
        let cursor = range.start + clean.len();
        self.selection = cursor..cursor;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace_text_in_range(range, text, window, cx);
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
        _: gpui::Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.to_utf16(self.text.len()))
    }
    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selection =
            self.byte_offset_from_utf16(range.start)..self.byte_offset_from_utf16(range.end);
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }
    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.text.encode_utf16().count())
    }
}

struct TextElement {
    input: Entity<ComposerInput>,
}
struct Prepaint {
    line: ShapedLine,
    cursor: Option<PaintQuad>,
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = Prepaint;
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Prepaint {
        let input = self.input.read(cx);
        let (text, color) = if input.text.is_empty() {
            (
                "Ask Codex to help with a task…",
                rgb(input.colors.secondary_text).into(),
            )
        } else {
            (input.text.as_str(), rgb(input.colors.text).into())
        };
        let style = window.text_style();
        let run = TextRun {
            len: text.len(),
            font: style.font(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = window.text_system().shape_line(
            text.into(),
            style.font_size.to_pixels(window.rem_size()),
            &[run],
            None,
        );
        let cursor = if input.focus.is_focused(window) {
            let x = if input.text.is_empty() {
                gpui::px(0.)
            } else {
                line.x_for_index(input.selection.end)
            };
            Some(fill(
                Bounds::new(
                    point(bounds.left() + x, bounds.top()),
                    size(gpui::px(1.), bounds.bottom() - bounds.top()),
                ),
                rgb(input.colors.text),
            ))
        } else {
            None
        };
        Prepaint { line, cursor }
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        prepaint: &mut Prepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.input.read(cx).focus.clone();
        window.handle_input(
            &focus,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        let _ = prepaint.line.paint(
            bounds.origin,
            window.line_height(),
            gpui::TextAlign::Left,
            None,
            window,
            cx,
        );
        if let Some(cursor) = prepaint.cursor.take() {
            window.paint_quad(cursor);
        }
    }
}

impl gpui::Render for ComposerInput {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w_full()
            .h(ui_size(30.))
            .flex()
            .items_center()
            .track_focus(&self.focus)
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| window.focus(&this.focus, cx)),
            )
            .on_key_down(cx.listener(Self::on_key))
            .text_size(ui_size(13.))
            .font_weight(gpui::FontWeight::NORMAL)
            .child(TextElement { input: cx.entity() })
    }
}
