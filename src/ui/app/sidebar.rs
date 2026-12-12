use crate::ui::design::ui_size;

use gpui::{Context, Div, SharedString, Window, div, prelude::*, rgb};

use super::AppPreview;
use crate::ui::{
    chat_sidebar,
    components::{button, on_activate},
    design::Colors,
};

impl AppPreview {
    pub(super) fn sidebar(&self, cx: &mut Context<Self>, colors: Colors) -> Div {
        let can_navigate = !self.turn.is_busy() && !self.loading && !self.loading_older;
        let theme_label = if self.dark {
            "Light theme"
        } else {
            "Dark theme"
        };
        chat_sidebar::frame(colors)
            .child(
                chat_sidebar::row("new-chat", "+  New chat", false, can_navigate, colors).when(
                    can_navigate,
                    |row| {
                        on_activate(
                            row,
                            cx.listener(|this, _, window, cx| this.select_chat(None, window, cx)),
                        )
                    },
                ),
            )
            .child(chat_sidebar::heading(colors))
            .child(
                div()
                    .id("chat-list-scroll")
                    .min_h(ui_size(0.))
                    .flex_1()
                    .overflow_y_scroll()
                    .when(self.threads.is_empty() && self.connected, |view| {
                        view.child(
                            div()
                                .px_2()
                                .py_2()
                                .text_size(ui_size(12.))
                                .text_color(rgb(colors.secondary_text))
                                .child("No recent chats"),
                        )
                    })
                    .children(self.threads.iter().map(|chat| {
                        let id = chat.id.clone();
                        chat_sidebar::row(
                            SharedString::from(format!("chat-{id}")),
                            chat.title.clone(),
                            self.selected_thread.as_deref() == Some(&id),
                            can_navigate && self.connected,
                            colors,
                        )
                        .when(can_navigate && self.connected, |row| {
                            on_activate(
                                row,
                                cx.listener(move |this, _, window, cx| {
                                    this.select_chat(Some(id.clone()), window, cx);
                                }),
                            )
                        })
                    })),
            )
            .child(self.usage_panel(cx, colors))
            .child(
                div()
                    .flex_shrink_0()
                    .py_3()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .border_t_1()
                    .border_color(rgb(colors.border))
                    .child(
                        div()
                            .id("chat-status")
                            .role(gpui::Role::Status)
                            .aria_label(self.status.clone())
                            .px_2()
                            .text_size(ui_size(11.))
                            .text_color(rgb(colors.secondary_text))
                            .child(self.status.clone()),
                    )
                    .child(on_activate(
                        button("theme-toggle", theme_label, colors, false),
                        cx.listener(|this, _, _, cx| {
                            this.dark = !this.dark;
                            let colors = this.colors();
                            this.draft
                                .update(cx, |input, cx| input.set_colors(colors, cx));
                            cx.notify();
                        }),
                    )),
            )
    }

    pub(super) fn select_chat(
        &mut self,
        target: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.turn.is_busy()
            || self.loading
            || self.loading_older
            || (self.selected_thread == target && !self.history_failed)
        {
            return;
        }

        if let Some(id) = &target {
            if !self.connected {
                return;
            }
            if let Err(error) = self.client.load(id.clone()) {
                self.status = error;
                cx.notify();
                return;
            }
        }

        if self.selected_thread != target {
            self.model_picker.choice = Default::default();
            self.approvals.access = Default::default();
            self.review = Default::default();
            self.model_picker.dismiss();
            let outgoing = self.selected_thread.take();
            let incoming_draft = self.chat_drafts.remove(&target).unwrap_or_default();
            let outgoing_draft = self
                .draft
                .update(cx, |draft, cx| draft.swap_draft(incoming_draft, window, cx));
            if !outgoing_draft.is_pristine() {
                self.chat_drafts.insert(outgoing, outgoing_draft);
            }
        }
        self.selected_thread = target;
        self.clear_unowned_approvals(cx);
        self.messages.clear();
        self.formatted.clear();
        self.reset_navigation();
        self.transcript.reset(0);
        self.transcript.set_follow_mode(gpui::FollowMode::Tail);
        self.selection.clear();
        self.older_cursor = None;
        self.loading = self.selected_thread.is_some();
        self.history_failed = false;
        if self.loading {
            self.status = "Loading conversation…".into();
        } else if self.connected {
            self.status = "Connected".into();
        }
        cx.notify();
    }
}
