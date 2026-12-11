use gpui::{Context, Div, KeyDownEvent, div, prelude::*};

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
        let action = if self.stopping {
            inactive_button("Stopping…", colors)
                .rounded_full()
                .into_any_element()
        } else if self.busy {
            button("stop", "Stop", colors, true)
                .rounded_full()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.stopping = true;
                    this.status = "Stopping…".into();
                    if this.active_turn.is_some() {
                        this.interrupt_active();
                    }
                    cx.notify();
                }))
                .into_any_element()
        } else if can_send {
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

    pub(super) fn interrupt_active(&mut self) {
        if let (Some(thread), Some(turn)) = (&self.selected_thread, &self.active_turn)
            && let Err(error) = self.client.interrupt(thread.clone(), turn.clone())
        {
            self.stopping = false;
            self.status = error;
        }
    }
}
