use super::{AppPreview, DisplayMessage, markdown};
use crate::{
    codex::Role,
    ui::{chat_shell, components::button, design::Colors},
};
use gpui::{
    ClipboardItem, Context, Div, FollowMode, FontWeight, ListAlignment, ListState, MouseButton,
    div, list, prelude::*, px, rgb,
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
        let state = ListState::new(0, ListAlignment::Bottom, px(240.));
        let view = cx.weak_entity();
        state.set_scroll_handler(move |_, _, cx| {
            let view = view.clone();
            // GPUI holds a mutable list borrow while invoking the handler.
            cx.defer(move |cx| {
                let _ = view.update(cx, |this, cx| {
                    if !this.transcript.is_following_tail()
                        && this.transcript.logical_scroll_top().item_ix == 0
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

    pub(super) fn conversation(&self, cx: &mut Context<Self>, colors: Colors) -> Div {
        let view = cx.weak_entity();
        div()
            .id("transcript")
            .relative()
            .flex_1()
            .min_h(px(0.))
            .track_focus(&self.transcript_focus)
            .on_mouse_up(MouseButton::Left, {
                let selection = self.selection.clone();
                move |_, _, _| selection.finish()
            })
            .on_mouse_up_out(MouseButton::Left, {
                let selection = self.selection.clone();
                move |_, _, _| selection.finish()
            })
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
                            .child(
                                chat_shell::column()
                                    .child(this.message_view(index, message, colors)),
                            )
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
                                .text_size(px(11.))
                                .child("Loading older messages…"),
                        ),
                )
            })
            .when(
                !self.messages.is_empty() && !self.transcript.is_following_tail(),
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
                                    .size(px(34.))
                                    .px_0()
                                    .rounded_full()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.transcript.set_follow_mode(FollowMode::Tail);
                                        cx.notify();
                                    })),
                            ),
                    )
                },
            )
    }

    pub(super) fn reading_controls(&self, cx: &mut Context<Self>, colors: Colors) -> Div {
        div()
            .flex()
            .justify_center()
            .items_center()
            .gap_3()
            .py_2()
            .child(
                button("font-smaller", "A−", colors, false).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.font_size = (this.font_size - 1.).max(10.);
                        cx.notify();
                    },
                )),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .child(format!("{} px", self.font_size)),
            )
            .child(
                button("font-larger", "A+", colors, false).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.font_size = (this.font_size + 1.).min(28.);
                        cx.notify();
                    },
                )),
            )
    }

    fn load_older(&mut self, cx: &mut Context<Self>) {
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
                let selected = markdown::selected_text(&message.blocks, index, &self.selection);
                (!selected.is_empty()).then_some(selected)
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        if !text.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    fn message_view(&self, index: usize, message: &DisplayMessage, colors: Colors) -> Div {
        let render = || {
            markdown::render(
                &message.blocks,
                colors,
                self.font_size,
                index,
                &self.selection,
                &self.transcript_focus,
            )
        };
        match message.role {
            Role::User => chat_shell::user_bubble(colors).child(render()),
            Role::Progress => div()
                .w_full()
                .pl_4()
                .border_l_1()
                .border_color(rgb(colors.border))
                .text_color(rgb(colors.secondary_text))
                .child(div().text_size(px(11.)).child("Activity"))
                .child(render()),
            Role::Agent => div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .size(px(22.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_md()
                                .bg(rgb(colors.action))
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(colors.action_text))
                                .child("C"),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("Codex"),
                        ),
                )
                .child(div().w_full().min_w_0().child(render())),
        }
    }
}
