use gpui::{Context, Div, div, prelude::*};

use super::AppPreview;
use crate::ui::{
    chat_shell,
    components::{button, inactive_button},
    design::Colors,
};

impl AppPreview {
    pub(super) fn composer(&self, cx: &mut Context<Self>, colors: Colors) -> Div {
        let can_send =
            self.connected && !self.blocked && !self.loading && !self.history_failed && !self.busy;
        let send = if can_send {
            button("send", "Send", colors, true)
                .rounded_full()
                .on_click(cx.listener(|this, _, window, cx| this.send_current(window, cx)))
                .into_any_element()
        } else {
            inactive_button("Send", colors)
                .rounded_full()
                .into_any_element()
        };
        chat_shell::composer_inset().child(
            chat_shell::composer_surface(colors)
                .child(self.draft.clone())
                .child(div().flex().justify_end().child(send)),
        )
    }
}
