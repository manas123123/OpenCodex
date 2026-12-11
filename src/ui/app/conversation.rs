use super::{AppPreview, DisplayMessage, markdown};
use crate::{
    codex::Role,
    ui::{
        components::{button, inactive_button},
        design::Colors,
    },
};
use gpui::{ClipboardItem, Context, Div, FontWeight, Stateful, div, prelude::*, px, rgb};

impl AppPreview {
    pub(super) fn top_bar(&self, colors: Colors) -> Div {
        let thread = self
            .selected_thread
            .as_ref()
            .and_then(|id| self.threads.iter().find(|t| &t.id == id));
        let title = thread.map_or("New chat", |t| t.title.as_str());
        let project = thread.map_or_else(|| self.client.workspace.clone(), |t| t.cwd.clone());
        div()
            .h(px(68.))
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
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title.to_owned()),
                    )
                    .child(
                        div()
                            .overflow_hidden()
                            .text_size(px(11.))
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
                            .text_size(px(10.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(colors.secondary_text))
                            .child("READ ONLY"),
                    )
                    .child(inactive_button("Model from Codex", colors)),
            )
    }

    pub(super) fn conversation(&self, cx: &mut Context<Self>, colors: Colors) -> Stateful<Div> {
        let content = if self.messages.is_empty() && self.older_cursor.is_none() {
            div()
                .w_full()
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .child(
                    div()
                        .text_size(px(22.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(if self.loading {
                            "Loading conversation"
                        } else {
                            "Start a conversation"
                        }),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(colors.secondary_text))
                        .child(if self.connected {
                            "Codex is connected. Send a text message to begin."
                        } else {
                            "Waiting for the official Codex App Server."
                        }),
                )
        } else {
            div()
                .w_full()
                .max_w(px(790.))
                .mx_auto()
                .px_6()
                .py_7()
                .flex()
                .flex_col()
                .gap_6()
                .when(self.older_cursor.is_some(), |view| {
                    view.child(
                        div().flex().justify_center().child(
                            button(
                                "load-older",
                                if self.loading_older {
                                    "Loading older messages…"
                                } else {
                                    "Load older messages"
                                },
                                colors,
                                false,
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.load_older(cx))),
                        ),
                    )
                })
                .children(
                    self.messages
                        .iter()
                        .enumerate()
                        .map(|(index, message)| self.message_view(index, message, cx, colors)),
                )
                .when(self.busy, |view| {
                    view.child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(colors.secondary_text))
                            .child("Codex is working…"),
                    )
                })
        };
        div()
            .id("conversation-scroll")
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .track_focus(&self.transcript_focus)
            .child(content)
    }

    pub(super) fn reading_controls(&self, cx: &mut Context<Self>, colors: Colors) -> Div {
        div()
            .flex()
            .justify_center()
            .items_center()
            .gap_3()
            .py_2()
            .child(
                button("font-smaller", "A−", colors, false).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.font_size = (this.font_size - 1.).max(10.);
                        cx.notify();
                    },
                )),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .child(format!("{} px", self.font_size)),
            )
            .child(
                button("font-larger", "A+", colors, false).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.font_size = (this.font_size + 1.).min(28.);
                        cx.notify();
                    },
                )),
            )
            .child(
                button("scroll-bottom", "↓ Latest", colors, false).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.scroll.scroll_to_bottom();
                        cx.notify();
                    },
                )),
            )
    }

    fn load_older(&mut self, cx: &mut Context<Self>) {
        if self.loading_older {
            return;
        }
        let (Some(thread_id), Some(cursor)) =
            (self.selected_thread.clone(), self.older_cursor.clone())
        else {
            return;
        };
        match self.client.load_older(thread_id, cursor) {
            Ok(()) => self.loading_older = true,
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    fn message_view(
        &self,
        index: usize,
        message: &DisplayMessage,
        cx: &mut Context<Self>,
        colors: Colors,
    ) -> Div {
        let text = message.text.clone();
        let copy = button(("copy-message", index), "Copy", colors, false).on_click(cx.listener(
            move |_, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
            },
        ));
        let render = || {
            markdown::render(
                &message.blocks,
                colors,
                self.font_size,
                index,
                &self.selection,
                &self.transcript_focus,
            )
        };
        match message.role {
            Role::User => div()
                .ml_auto()
                .max_w(px(650.))
                .p_4()
                .rounded_lg()
                .bg(rgb(colors.chat_bubble))
                .child(render())
                .child(copy),
            Role::Progress => div()
                .w_full()
                .pl_4()
                .border_l_1()
                .border_color(rgb(colors.border))
                .text_color(rgb(colors.secondary_text))
                .child(div().text_size(px(11.)).child("Activity"))
                .child(render())
                .child(copy),
            Role::Agent => div()
                .w_full()
                .min_w_0()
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
                                .size(px(22.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_md()
                                .bg(rgb(colors.action))
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(colors.action_text))
                                .child("C"),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("Codex"),
                        ),
                )
                .child(div().w_full().min_w_0().child(render()))
                .child(copy),
        }
    }
}
