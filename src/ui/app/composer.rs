use gpui::{Div, div, prelude::*, px, rgb};

use super::AppPreview;
use crate::ui::{
    components::{card, inactive_button},
    design::Colors,
};

impl AppPreview {
    pub(super) fn composer(&self, colors: Colors) -> Div {
        div()
            .w_full()
            .px_6()
            .pt_4()
            .pb_5()
            .bg(rgb(colors.content))
            .child(
                div()
                    .w_full()
                    .max_w(px(742.0))
                    .mx_auto()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        card(colors)
                            .p_3()
                            .flex()
                            .flex_col()
                            .justify_between()
                            .h(px(92.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(rgb(colors.secondary_text))
                                    .child("Ask Codex to help with a task…"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(rgb(colors.secondary_text))
                                            .child("Text conversation"),
                                    )
                                    .child(inactive_button("Send", colors)),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgb(colors.secondary_text))
                            .child("Preview mode · messages and approvals are inactive"),
                    ),
            )
    }
}
