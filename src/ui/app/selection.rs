use std::{cell::RefCell, ops::Range, rc::Rc};

use gpui::{CursorStyle, Div, FocusHandle, MouseButton, StyledText, div, prelude::*};

pub(super) type TextKey = (usize, usize);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Position {
    key: TextKey,
    byte: usize,
}

struct Gesture {
    anchor: Position,
    end: Position,
    dragging: bool,
}

/// Owns the gesture. The transcript owns the text and resolves the selection when copying.
#[derive(Clone, Default)]
pub(super) struct Selection(Rc<RefCell<Option<Gesture>>>);

impl Selection {
    pub fn clear(&self) {
        self.0.borrow_mut().take();
    }

    pub fn finish(&self) {
        if let Some(gesture) = self.0.borrow_mut().as_mut() {
            gesture.dragging = false;
        }
    }

    fn endpoints(&self) -> Option<(Position, Position)> {
        let state = self.0.borrow();
        let gesture = state.as_ref()?;
        (gesture.anchor != gesture.end).then(|| {
            (
                gesture.anchor.min(gesture.end),
                gesture.anchor.max(gesture.end),
            )
        })
    }

    pub fn messages(&self) -> Option<std::ops::RangeInclusive<usize>> {
        let (start, end) = self.endpoints()?;
        Some(start.key.0..=end.key.0)
    }

    pub fn range(&self, key: TextKey) -> Range<usize> {
        let Some((start, end)) = self.endpoints() else {
            return 0..0;
        };
        if key < start.key || key > end.key {
            return 0..0;
        }
        let low = if key == start.key { start.byte } else { 0 };
        let high = if key == end.key { end.byte } else { usize::MAX };
        low..high
    }

    pub fn render(&self, key: TextKey, styled: StyledText, focus: &FocusHandle) -> Div {
        let layout = styled.layout().clone();
        let drag_layout = layout.clone();
        let down = self.clone();
        let drag = self.clone();
        let focus = focus.clone();
        div()
            .debug_selector(move || format!("transcript-selectable-{}-{}", key.0, key.1))
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                let byte = layout
                    .index_for_position(event.position)
                    .unwrap_or_else(|index| index);
                let position = Position { key, byte };
                *down.0.borrow_mut() = Some(Gesture {
                    anchor: position,
                    end: position,
                    dragging: true,
                });
                focus.focus(window, cx);
                window.refresh();
            })
            .on_mouse_move(move |event, window, _| {
                if let Some(gesture) = drag
                    .0
                    .borrow_mut()
                    .as_mut()
                    .filter(|gesture| gesture.dragging)
                {
                    let byte = drag_layout
                        .index_for_position(event.position)
                        .unwrap_or_else(|index| index);
                    let position = Position { key, byte };
                    if gesture.end != position {
                        gesture.end = position;
                        window.refresh();
                    }
                }
            })
            .child(styled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codex::{Client, Event, HistoryTurn, Message, Role, TurnStatus};
    use crate::ui::app::AppPreview;
    use crate::ui::app::markdown::{parse, selected_text};

    #[test]
    fn copies_a_backward_selection_across_blocks_and_messages_in_reading_order() {
        let selection = Selection::default();
        *selection.0.borrow_mut() = Some(Gesture {
            anchor: Position {
                key: (1, 0),
                byte: 4,
            },
            end: Position {
                key: (0, 0),
                byte: "Café ".len(),
            },
            dragging: false,
        });
        let first = parse("Café one\n\n**Two**");
        let second = parse("Next line");
        assert_eq!(selection.messages(), Some(0..=1));
        assert_eq!(selected_text(&first, 0, &selection), "one\n\nTwo");
        assert_eq!(selected_text(&second, 1, &selection), "Next");
    }

    #[gpui::test]
    fn dragging_across_messages_copies_only_selected_text(cx: &mut gpui::TestAppContext) {
        let (_, cx) = cx.add_window_view(|window, cx| {
            let mut app = AppPreview::with_client(window, Client::disconnected(), cx);
            app.selected_thread = Some("fixture".into());
            app.on_event(
                Event::History {
                    thread_id: "fixture".into(),
                    turns: vec![HistoryTurn {
                        messages: vec![
                            Message {
                                role: Role::User,
                                text: "First line".into(),
                            },
                            Message {
                                role: Role::Agent,
                                text: "Second line".into(),
                            },
                        ],
                        status: Some(TurnStatus::Completed),
                        duration_ms: None,
                    }],
                    older_cursor: None,
                    prepend: false,
                },
                window,
                cx,
            );
            app
        });
        let first = cx.debug_bounds("transcript-selectable-0-0").unwrap();
        let last = cx.debug_bounds("transcript-selectable-1-0").unwrap();
        let start = gpui::point(first.left() + gpui::px(1.), first.center().y);
        let end = gpui::point(last.right() - gpui::px(1.), last.center().y);
        let modifiers = gpui::Modifiers::default();
        cx.simulate_mouse_down(start, MouseButton::Left, modifiers);
        cx.simulate_mouse_move(end, MouseButton::Left, modifiers);
        cx.simulate_mouse_up(end, MouseButton::Left, modifiers);
        cx.simulate_keystrokes("ctrl-c");
        assert_eq!(
            cx.read_from_clipboard()
                .and_then(|item| item.text())
                .as_deref(),
            Some("First line\n\nSecond line")
        );
    }
}
