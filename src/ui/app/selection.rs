//! Selection within a rendered Markdown block or table cell.

use std::{cell::RefCell, ops::Range, rc::Rc};

use gpui::{
    App, ClipboardItem, CursorStyle, Div, FocusHandle, MouseButton, SharedString, StyledText, div,
    prelude::*,
};

type TextKey = (usize, usize);

#[derive(Clone, Default)]
pub(super) struct Selection(Rc<RefCell<Option<SelectedText>>>);

struct SelectedText {
    key: TextKey,
    text: SharedString,
    anchor: usize,
    end: usize,
    dragging: bool,
}

impl SelectedText {
    fn range(&self) -> Range<usize> {
        self.anchor.min(self.end)..self.anchor.max(self.end)
    }
}

impl Selection {
    pub fn clear(&self) {
        self.0.borrow_mut().take();
    }

    pub fn copy(&self, cx: &mut App) {
        if let Some(selected) = self.0.borrow().as_ref()
            && let Some(text) = selected
                .text
                .get(selected.range())
                .filter(|text| !text.is_empty())
        {
            cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
        }
    }

    pub fn range(&self, key: TextKey) -> Range<usize> {
        self.0
            .borrow()
            .as_ref()
            .filter(|selected| selected.key == key)
            .map_or(0..0, SelectedText::range)
    }

    pub fn render(
        &self,
        key: TextKey,
        text: String,
        styled: StyledText,
        focus: &FocusHandle,
    ) -> Div {
        let text = SharedString::from(text);
        let layout = styled.layout().clone();
        let drag_layout = layout.clone();
        let down = self.clone();
        let drag = self.clone();
        let up = self.clone();
        let outside = self.clone();
        let focus = focus.clone();
        div()
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                let index = layout
                    .index_for_position(event.position)
                    .unwrap_or_else(|index| index);
                *down.0.borrow_mut() = Some(SelectedText {
                    key,
                    text: text.clone(),
                    anchor: index,
                    end: index,
                    dragging: true,
                });
                focus.focus(window, cx);
                window.refresh();
            })
            .on_mouse_move(move |event, window, _| {
                if let Some(selected) = drag
                    .0
                    .borrow_mut()
                    .as_mut()
                    .filter(|selected| selected.key == key && selected.dragging)
                {
                    let end = drag_layout
                        .index_for_position(event.position)
                        .unwrap_or_else(|index| index);
                    if selected.end != end {
                        selected.end = end;
                        window.refresh();
                    }
                }
            })
            .on_mouse_up(MouseButton::Left, move |_, _, _| up.finish(key))
            .on_mouse_up_out(MouseButton::Left, move |_, _, _| outside.finish(key))
            .child(styled)
    }

    fn finish(&self, key: TextKey) {
        if let Some(selected) = self
            .0
            .borrow_mut()
            .as_mut()
            .filter(|selected| selected.key == key)
        {
            selected.dragging = false;
        }
    }
}
