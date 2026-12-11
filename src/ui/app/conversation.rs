use crate::ui::design::ui_size;

use super::{AppPreview, DisplayMessage, markdown};
use crate::{
    codex::Role,
    ui::{chat_shell, components::button, design::Colors},
};
use gpui::{
    ClipboardItem, Context, Div, FollowMode, ListAlignment, ListState, MouseButton, Stateful, div,
    list, prelude::*, rgb,
};

impl AppPreview {
    pub(super) fn top_bar(&self, colors: Colors) -> Div {
        let thread = self
            .selected_thread
            .as_ref()
            .and_then(|id| self.threads.iter().find(|t| &t.id == id));
        let title = thread.map_or("New chat", |t| t.title.as_str());
        chat_shell::header(title.to_owned(), "Read only", colors)
    }

    pub(super) fn transcript_state(cx: &Context<Self>) -> ListState {
        let state = ListState::new(0, ListAlignment::Bottom, gpui::px(240.));
        let view = cx.weak_entity();
        state.set_scroll_handler(move |_, _, cx| {
            let view = view.clone();
            // GPUI holds a mutable list borrow while invoking the handler.
            cx.defer(move |cx| {
                let _ = view.update(cx, |this, cx| {
                    this.navigation.cancel_jump();
                    let top = this.transcript.logical_scroll_top();
                    if top.item_ix == 0
                        && top.offset_in_item <= gpui::px(2.)
                        && !this.transcript.is_following_tail()
                    {
                        this.load_older(cx);
                    }
                    cx.notify();
                });
            });
        });
        state.set_follow_mode(FollowMode::Tail);
        state
    }

    pub(super) fn conversation(&self, cx: &mut Context<Self>, colors: Colors) -> Stateful<Div> {
        let view = cx.weak_entity();
        div()
            .id("transcript")
            .relative()
            .flex_1()
            .min_h(ui_size(0.))
            .track_focus(&self.transcript_focus)
            .on_mouse_move(cx.listener(|this, event, _, cx| this.drag_scrollbar(event, cx)))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.selection.finish();
                    this.finish_scrollbar(cx);
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.selection.finish();
                    this.finish_scrollbar(cx);
                }),
            )
            .when(self.messages.is_empty(), |panel| {
                panel.child(
                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(rgb(colors.secondary_text))
                        .child(if self.loading {
                            "Loading conversation…"
                        } else {
                            "Start a conversation"
                        }),
                )
            })
            .when(!self.messages.is_empty(), |panel| {
                panel.child(
                    list(self.transcript.clone(), move |index, _, cx| {
                        let Some(view) = view.upgrade() else {
                            return div().into_any_element();
                        };
                        let this = view.read(cx);
                        let Some(message) = this.messages.get(index) else {
                            return div().into_any_element();
                        };
                        div()
                            .w_full()
                            .px_6()
                            .py_3()
                            .child(chat_shell::column().child(this.message_view(
                                index,
                                message,
                                view.downgrade(),
                                colors,
                            )))
                            .into_any_element()
                    })
                    .size_full()
                    .py_5(),
                )
            })
            .when(self.loading_older, |panel| {
                panel.child(
                    div()
                        .absolute()
                        .top_1()
                        .w_full()
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .px_3()
                                .py_1()
                                .rounded_full()
                                .bg(rgb(colors.raised))
                                .text_size(ui_size(11.))
                                .child("Loading older messages…"),
                        ),
                )
            })
            .when(
                !self.transcript.is_following_tail()
                    && self.transcript.max_offset_for_scrollbar().y
                        + self.transcript.scroll_px_offset_for_scrollbar().y
                        > gpui::px(2.),
                |panel| {
                    panel.child(
                        div()
                            .absolute()
                            .bottom_2()
                            .w_full()
                            .flex()
                            .justify_center()
                            .child(
                                button("scroll-bottom", "↓", colors, false)
                                    .size(ui_size(34.))
                                    .px_0()
                                    .rounded_full()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.jump_to_latest(window, cx);
                                    })),
                            ),
                    )
                },
            )
            .when(!self.messages.is_empty(), |panel| {
                panel
                    .child(self.turn_map(colors, cx))
                    .child(self.transcript_scrollbar(colors, cx))
            })
    }

    pub(super) fn load_older(&mut self, cx: &mut Context<Self>) {
        if self.loading_older {
            return;
        }
        let (Some(thread_id), Some(cursor)) =
            (self.selected_thread.clone(), self.older_cursor.clone())
        else {
            return;
        };
        match self.client.load_older(thread_id, cursor) {
            Ok(()) => self.loading_older = true,
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    pub(super) fn copy_transcript_selection(&self, cx: &mut gpui::App) {
        let Some(indices) = self.selection.messages() else {
            return;
        };
        let text = indices
            .filter_map(|index| {
                let message = self.messages.get(index)?;
                if matches!(message.role, Role::Work { .. }) && !message.work_expanded {
                    return None;
                }
                let blocks =
                    self.formatted
                        .get(index, &message.text, message.role, message.streaming);
                let selected = markdown::selected_text(&blocks, index, &self.selection);
                (!selected.is_empty()).then_some(selected)
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        if !text.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    pub(super) fn summarize_finished_turn(&mut self, duration_ms: Option<u64>, interrupted: bool) {
        let Some(user) = self
            .messages
            .iter()
            .rposition(|message| message.role == Role::User)
        else {
            return;
        };
        let start = user + 1;
        let end = self.messages.len();
        if !interrupted
            && !self.messages[start..]
                .iter()
                .any(|message| message.role == Role::Progress)
        {
            return;
        }
        let messages = self
            .messages
            .drain(start..)
            .map(|message| crate::codex::Message {
                role: message.role,
                text: message.text,
            });
        let summarized = crate::codex::summarize_work(messages, duration_ms, interrupted);
        self.messages
            .extend(summarized.into_iter().map(DisplayMessage::from));
        self.formatted.clear();
        self.selection.clear();
        self.transcript
            .splice(start..end, self.messages.len() - start);
    }

    fn message_view(
        &self,
        index: usize,
        message: &DisplayMessage,
        view: gpui::WeakEntity<Self>,
        colors: Colors,
    ) -> Div {
        let render = || {
            let blocks = self
                .formatted
                .get(index, &message.text, message.role, message.streaming);
            div()
                .child(markdown::render(
                    &blocks,
                    colors,
                    index,
                    &self.selection,
                    &self.transcript_focus,
                    view.clone(),
                ))
                .when(message.text.len() > markdown::MAX_PREVIEW_BYTES, |block| {
                    let owner = view.clone();
                    block.child(
                        div()
                            .id(("copy-long-message", index))
                            .mt_2()
                            .text_size(ui_size(12.))
                            .text_color(rgb(colors.secondary_text))
                            .cursor_pointer()
                            .hover(move |style| style.text_color(rgb(colors.text)))
                            .child(if message.streaming {
                                "Copy received text"
                            } else {
                                "Copy full text"
                            })
                            .on_click(move |_, _, cx| {
                                let _ = owner.update(cx, |this, cx| {
                                    if let Some(message) = this.messages.get(index) {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            message.text.clone(),
                                        ));
                                    }
                                });
                            }),
                    )
                })
        };
        match message.role {
            Role::User => chat_shell::user_bubble(colors).child(render()),
            Role::Progress | Role::Agent => div().w_full().min_w_0().child(render()),
            Role::Interrupted => div()
                .text_size(ui_size(12.))
                .text_color(rgb(colors.secondary_text))
                .py_2()
                .border_t_1()
                .border_color(rgb(colors.border))
                .child(message.text.clone()),
            Role::Work { duration_ms } => {
                let toggle_view = view.clone();
                let label = match duration_ms.map(|ms| ms / 1_000) {
                    Some(seconds) if seconds >= 60 => {
                        format!("Worked for {}m {}s", seconds / 60, seconds % 60)
                    }
                    Some(seconds) => format!("Worked for {seconds}s"),
                    None => "Work details".into(),
                };
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .id(("work-details", index))
                            .text_size(ui_size(13.))
                            .text_color(rgb(colors.secondary_text))
                            .cursor_pointer()
                            .child(format!(
                                "{label} {}",
                                if message.work_expanded { "⌄" } else { "›" }
                            ))
                            .on_click(move |_, _, cx| {
                                let _ = toggle_view.update(cx, |this, cx| {
                                    if let Some(message) = this.messages.get_mut(index) {
                                        message.work_expanded = !message.work_expanded;
                                        this.selection.clear();
                                        this.transcript.remeasure_items(index..index + 1);
                                        cx.notify();
                                    }
                                });
                            }),
                    )
                    .when(message.work_expanded, |view| view.child(render()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{ListAlignment, ListOffset, ListState, px};

    #[test]
    fn prepending_keeps_the_same_visible_message_and_offset() {
        let list = ListState::new(8, ListAlignment::Bottom, px(240.));
        list.scroll_to(ListOffset {
            item_ix: 2,
            offset_in_item: px(9.),
        });
        list.splice(0..0, 4);
        let anchor = list.logical_scroll_top();
        assert_eq!((anchor.item_ix, anchor.offset_in_item), (6, px(9.)));
    }
}
