use gpui::{Context, Div, FontWeight, Stateful, div, prelude::*, px, rgb};

use super::AppPreview;
use crate::{
    codex::ThreadSummary,
    ui::{components::button, design::Colors},
};

impl AppPreview {
    pub(super) fn sidebar(&self, cx: &mut Context<Self>, colors: Colors) -> Div {
        let theme_label = if self.dark {
            "Light theme"
        } else {
            "Dark theme"
        };
        div()
            .w(px(278.0))
            .h_full()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(rgb(colors.border))
            .bg(rgb(colors.chrome))
            .child(
                div()
                    .px_5()
                    .pt_5()
                    .pb_4()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("OpenCodex"),
                    )
                    .child(
                        div()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(colors.selected))
                            .text_size(px(10.))
                            .text_color(rgb(colors.secondary_text))
                            .child("LIVE"),
                    ),
            )
            .child(
                div().px_4().pb_5().child(
                    button("new-chat", "New chat", colors, true)
                        .w_full()
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.busy {
                                return;
                            }
                            this.selected_thread = None;
                            this.messages.clear();
                            this.selection.clear();
                            this.loading = false;
                            this.loading_older = false;
                            this.older_cursor = None;
                            cx.notify();
                        })),
                ),
            )
            .child(
                div()
                    .px_5()
                    .pb_2()
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(colors.secondary_text))
                    .child("RECENT CHATS"),
            )
            .child(
                div()
                    .id("chat-list-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .px_3()
                    .when(self.threads.is_empty(), |view| {
                        view.child(
                            div()
                                .p_3()
                                .text_size(px(12.))
                                .text_color(rgb(colors.secondary_text))
                                .child(if self.connected {
                                    "No chats found"
                                } else {
                                    "Waiting for Codex…"
                                }),
                        )
                    })
                    .children(
                        self.threads
                            .iter()
                            .enumerate()
                            .map(|(index, chat)| self.chat_row(index, chat, cx, colors)),
                    ),
            )
            .child(
                div()
                    .mt_auto()
                    .px_4()
                    .py_4()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .border_t_1()
                    .border_color(rgb(colors.border))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(colors.secondary_text))
                            .child(self.status.clone()),
                    )
                    .child(
                        button("theme-toggle", theme_label, colors, false)
                            .w_full()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.dark = !this.dark;
                                let colors = this.colors();
                                this.draft
                                    .update(cx, |input, cx| input.set_colors(colors, cx));
                                cx.notify();
                            })),
                    ),
            )
    }

    fn chat_row(
        &self,
        index: usize,
        chat: &ThreadSummary,
        cx: &mut Context<Self>,
        colors: Colors,
    ) -> Stateful<Div> {
        let selected = self.selected_thread.as_deref() == Some(&chat.id);
        let id = chat.id.clone();
        div()
            .id(("chat", index))
            .w_full()
            .p_3()
            .mb_1()
            .flex()
            .flex_col()
            .gap_1()
            .rounded_md()
            .bg(rgb(if selected {
                colors.selected
            } else {
                colors.chrome
            }))
            .hover(move |style| style.bg(rgb(colors.hover)))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.busy {
                    return;
                }
                this.selected_thread = Some(id.clone());
                this.messages.clear();
                this.selection.clear();
                this.loading = true;
                this.loading_older = false;
                this.older_cursor = None;
                this.status = "Loading conversation…".into();
                if let Err(error) = this.client.load(id.clone()) {
                    this.loading = false;
                    this.status = error;
                }
                cx.notify();
            }))
            .child(
                div()
                    .overflow_hidden()
                    .text_size(px(13.))
                    .font_weight(if selected {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .child(chat.title.clone()),
            )
            .child(
                div()
                    .overflow_hidden()
                    .text_size(px(11.))
                    .text_color(rgb(colors.secondary_text))
                    .child(chat.cwd.clone()),
            )
    }
}
