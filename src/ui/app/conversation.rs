use gpui::{Div, FontWeight, Stateful, div, prelude::*, px, rgb};

use super::{AppPreview, sample::CHATS};
use crate::ui::{
    components::{card, inactive_button},
    design::Colors,
};

impl AppPreview {
    pub(super) fn top_bar(&self, colors: Colors) -> Div {
        let chat = self.selected_chat.and_then(|index| CHATS.get(index));
        let title = chat.map_or("New chat", |chat| chat.title);
        let project = chat.map_or("No folder selected", |chat| chat.project);

        div()
            .h(px(68.0))
            .px_7()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .border_b_1()
            .border_color(rgb(colors.border))
            .bg(rgb(colors.content))
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .overflow_hidden()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(colors.secondary_text))
                            .child(project),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(colors.selected))
                            .text_size(px(10.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(colors.secondary_text))
                            .child("SAMPLE CONTENT"),
                    )
                    .child(inactive_button("Model from Codex", colors)),
            )
    }

    pub(super) fn conversation(&self, colors: Colors) -> Stateful<Div> {
        let content = match self.selected_chat.and_then(|index| CHATS.get(index)) {
            Some(chat) => div()
                .w_full()
                .max_w(px(790.0))
                .mx_auto()
                .px_6()
                .py_7()
                .flex()
                .flex_col()
                .gap_6()
                .child(
                    div()
                        .ml_auto()
                        .max_w(px(650.0))
                        .p_4()
                        .rounded_lg()
                        .bg(rgb(colors.chat_bubble))
                        .text_size(px(14.0))
                        .line_height(px(22.0))
                        .child(chat.prompt),
                )
                .child(
                    div()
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
                                        .size(px(22.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded_md()
                                        .bg(rgb(colors.action))
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(colors.action_text))
                                        .child("C"),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child("Codex"),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(14.0))
                                .line_height(px(22.0))
                                .child(chat.response),
                        ),
                )
                .child(
                    card(colors)
                        .p_4()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(colors.secondary_text))
                                        .child("TOOL EXECUTION"),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(rgb(colors.secondary_text))
                                        .child("Completed"),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(chat.tool),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(rgb(colors.secondary_text))
                                .child(chat.detail),
                        ),
                )
                .child(
                    div()
                        .rounded_lg()
                        .bg(rgb(colors.code))
                        .child(
                            div()
                                .px_4()
                                .py_2()
                                .border_b_1()
                                .border_color(rgb(colors.border))
                                .text_size(px(11.0))
                                .text_color(rgb(colors.secondary_text))
                                .child("RUST · EXAMPLE"),
                        )
                        .child(
                            div()
                                .p_4()
                                .font_family("Ioskeley Mono")
                                .text_size(px(12.0))
                                .line_height(px(18.0))
                                .child("mod app_server;\nmod conversations;\nmod ui;"),
                        ),
                )
                .child(
                    card(colors)
                        .p_4()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(colors.secondary_text))
                                .child("APPROVAL REQUEST · VISUAL SAMPLE"),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .child("Run a local command in the selected workspace?"),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(inactive_button("Allow once", colors))
                                .child(inactive_button("Deny", colors)),
                        ),
                ),
            None => div()
                .w_full()
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .child(
                    div()
                        .text_size(px(22.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Start a new conversation"),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(rgb(colors.secondary_text))
                        .child("This is a UI preview. No Codex process is connected."),
                ),
        };

        div()
            .id("conversation-scroll")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .child(content)
    }
}
