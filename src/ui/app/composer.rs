use gpui::{Context, Div, KeyDownEvent, div, prelude::*};

use super::AppPreview;
use crate::ui::{
    chat_shell,
    components::{button, inactive_button},
    design::Colors,
};

impl AppPreview {
    pub(super) fn composer(&self, cx: &mut Context<Self>, colors: Colors) -> Div {
        let action = if self.turn.is_stopping() {
            inactive_button("Stopping…", colors)
                .rounded_full()
                .into_any_element()
        } else if self.turn.is_busy() {
            button("stop", "Stop", colors, true)
                .rounded_full()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.turn.request_stop();
                    this.status = "Stopping…".into();
                    this.interrupt_active();
                    cx.notify();
                }))
                .into_any_element()
        } else if self.can_send() {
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
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "enter" && !event.keystroke.modifiers.shift {
                        this.send_current(window, cx);
                        cx.stop_propagation();
                    }
                }))
                .child(self.draft.clone())
                .child(div().flex().justify_end().child(action)),
        )
    }

    pub(super) fn can_send(&self) -> bool {
        self.connected
            && !self.blocked
            && !self.loading
            && !self.history_failed
            && !self.turn.is_busy()
    }

    pub(super) fn interrupt_active(&mut self) {
        if let (Some(thread), Some(turn)) = (&self.selected_thread, self.turn.id())
            && let Err(error) = self.client.interrupt(thread.clone(), turn.to_owned())
        {
            self.turn.stop_failed();
            self.status = error;
        }
    }
}
