use gpui::{Context, Div, div, prelude::*, px, rgb};

use super::AppPreview;
use crate::ui::{
    components::{button, card, inactive_button},
    design::Colors,
};

impl AppPreview {
    pub(super) fn composer(&self, cx: &mut Context<Self>, colors: Colors) -> Div {
        let can_send = self.connected && !self.blocked && !self.loading && !self.busy;
        div()
            .w_full()
            .px_6()
            .pt_4()
            .pb_5()
            .bg(rgb(colors.content))
            .child(
                div()
                    .w_full()
                    .max_w(px(742.))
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
                            .h(px(92.))
                            .child(self.draft.clone())
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(11.))
                                            .text_color(rgb(colors.secondary_text))
                                            .child("Text · read-only sandbox"),
                                    )
                                    .child(if can_send {
                                        button("send", "Send", colors, true)
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.send_current(window, cx)
                                            }))
                                            .into_any_element()
                                    } else {
                                        inactive_button("Send", colors).into_any_element()
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(colors.secondary_text))
                            .child("This first slice cannot approve commands or change files."),
                    ),
            )
    }
}
