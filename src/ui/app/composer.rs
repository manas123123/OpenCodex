use gpui::{Context, Div, KeyDownEvent, div, prelude::*};

mod attachments;
mod model_picker;
pub(super) use attachments::Attachments;
pub(super) use model_picker::ModelPicker;

use super::AppPreview;
use crate::ui::{
    chat_shell, components::on_activate, composer_controls::ComposerIcon, design::Colors,
};

impl AppPreview {
    pub(super) fn composer(&self, cx: &mut Context<Self>, colors: Colors) -> Div {
        let action = if self.turn.is_stopping() {
            ComposerIcon::Stop.button(colors, false).into_any_element()
        } else if self.turn.is_busy() {
            on_activate(
                ComposerIcon::Stop.button(colors, true),
                cx.listener(|this, _, _, cx| {
                    this.turn.request_stop();
                    this.status = "Stopping…".into();
                    this.interrupt_active();
                    cx.notify();
                }),
            )
            .into_any_element()
        } else if self.can_send() {
            on_activate(
                ComposerIcon::Send.button(colors, true),
                cx.listener(|this, _, _, cx| this.send_current(cx)),
            )
            .into_any_element()
        } else {
            ComposerIcon::Send.button(colors, false).into_any_element()
        };
        chat_shell::composer_inset().child(
            chat_shell::composer_surface(colors)
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "enter"
                        && !event.keystroke.modifiers.shift
                        && this.draft.read(cx).is_focused(window)
                    {
                        this.send_current(cx);
                        cx.stop_propagation();
                    }
                }))
                .when(
                    !self.attachments.draft(&self.selected_thread).is_empty(),
                    |surface| surface.child(self.attachment_chips(colors, cx)),
                )
                .children(self.approval_panel(cx, colors))
                .children(self.review_panel(cx, colors))
                .child(self.draft.clone())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .child(self.attach_button(colors, cx))
                        .children(self.review_picker(cx, colors))
                        .child(self.access_picker(cx, colors))
                        .child(div().flex_1())
                        .child(self.model_picker.view(
                            self.selected_thread.as_deref(),
                            self.can_send(),
                            colors,
                            cx,
                        ))
                        .child(action),
                ),
        )
    }

    pub(super) fn can_send(&self) -> bool {
        self.connected
            && !self.loading
            && !self.history_failed
            && !self.turn.is_busy()
            && !self.awaiting_approval()
            && !self.attachments.loading
    }

    pub(super) fn interrupt_active(&mut self) {
        if let (Some(thread), Some(turn)) = (&self.selected_thread, self.turn.id())
            && let Err(error) = self.client.interrupt(thread.clone(), turn.to_owned())
        {
            self.turn.stop_failed();
            self.status = error;
        }
    }

    pub(super) fn is_stopping_turn(&self, thread_id: &str, turn_id: &str) -> bool {
        self.turn.is_stopping()
            && self.selected_thread.as_deref() == Some(thread_id)
            && self.turn.id() == Some(turn_id)
    }

    pub(super) fn check_stop_after_grace_period(
        &self,
        thread_id: String,
        turn_id: String,
        cx: &mut Context<Self>,
    ) {
        let timer = cx
            .background_executor()
            .timer(std::time::Duration::from_secs(2));
        cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |this, cx| {
                if this.is_stopping_turn(&thread_id, &turn_id)
                    && let Err(error) = this.client.check_interrupted_turn(thread_id, turn_id)
                {
                    this.turn.stop_failed();
                    this.status = format!("Could not confirm stop: {error}");
                    cx.notify();
                }
            });
        })
        .detach();
    }
}
