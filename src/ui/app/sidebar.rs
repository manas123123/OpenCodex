use gpui::{Context, Div, FontWeight, Stateful, div, prelude::*, px, rgb};

use super::{AppPreview, sample::CHATS};
use crate::ui::{components::button, design::Colors};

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
                            .text_size(px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("OpenCodex"),
                    )
                    .child(
                        div()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(colors.selected))
                            .text_size(px(10.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(colors.secondary_text))
                            .child("UI PREVIEW"),
                    ),
            )
            .child(
                div().px_4().pb_5().child(
                    button("new-chat", "New chat", colors, true)
                        .w_full()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.selected_chat = None;
                            cx.notify();
                        })),
                ),
            )
            .child(
                div()
                    .px_5()
                    .pb_2()
                    .flex()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(colors.secondary_text))
                            .child("RECENT CHATS"),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(colors.secondary_text))
                            .child("SAMPLE"),
                    ),
            )
            .child(
                div()
                    .id("chat-list-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .px_3()
                    .children(
                        CHATS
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
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .size(px(7.0))
                                    .rounded_full()
                                    .bg(rgb(colors.secondary_text)),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(rgb(colors.secondary_text))
                                    .child("Not connected · UI preview"),
                            ),
                    )
                    .child(
                        button("theme-toggle", theme_label, colors, false)
                            .w_full()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.dark = !this.dark;
                                cx.notify();
                            })),
                    ),
            )
    }

    fn chat_row(
        &self,
        index: usize,
        chat: &super::sample::SampleChat,
        cx: &mut Context<Self>,
        colors: Colors,
    ) -> Stateful<Div> {
        let selected = self.selected_chat == Some(index);
        div()
            .id(chat.id)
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
                this.selected_chat = Some(index);
                cx.notify();
            }))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .text_size(px(13.0))
                            .font_weight(if selected {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .child(chat.title),
                    )
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(rgb(colors.secondary_text))
                            .child(chat.time),
                    ),
            )
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(rgb(colors.secondary_text))
                    .child(chat.project),
            )
    }
}
