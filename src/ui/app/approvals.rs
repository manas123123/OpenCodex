use std::collections::VecDeque;

use gpui::{Context, Div, Entity, div, prelude::*, rgb};

use crate::{
    codex::{Access, Approval, ApprovalAnswer},
    ui::{
        components::{button, on_activate},
        composer_input::ComposerInput,
        design::{Colors, ui_size},
    },
};

use super::AppPreview;

#[derive(Default)]
pub(super) struct Approvals {
    requests: VecDeque<Approval>,
    answers: Vec<String>,
    input: Option<Entity<ComposerInput>>,
    waiting: bool,
    error: Option<String>,
    pub access: Access,
    show_access: bool,
}

impl AppPreview {
    pub(super) fn awaiting_approval(&self) -> bool {
        self.approvals
            .requests
            .iter()
            .any(|request| self.approval_matches(request))
    }

    pub(super) fn receive_approval(&mut self, approval: Approval, cx: &mut Context<Self>) {
        let anticipated = self.turn.is_busy() && self.turn.id().is_none();
        if anticipated || self.approval_matches(&approval) {
            self.approvals.requests.push_back(approval);
            self.prepare_approval(cx);
        } else {
            let _ = self
                .client
                .answer_approval(approval.key, ApprovalAnswer::Cancel);
        }
    }

    fn approval_matches(&self, approval: &Approval) -> bool {
        self.selected_thread.as_deref() == Some(approval.thread_id.as_str())
            && approval
                .turn_id
                .as_deref()
                .is_none_or(|id| self.turn.id() == Some(id))
    }

    pub(super) fn clear_unowned_approvals(&mut self, cx: &mut Context<Self>) {
        let obsolete = self
            .approvals
            .requests
            .iter()
            .filter(|approval| !self.approval_matches(approval))
            .map(|approval| approval.key)
            .collect::<Vec<_>>();
        for key in obsolete {
            let _ = self.client.answer_approval(key, ApprovalAnswer::Cancel);
            self.resolve_approval(key, cx);
        }
    }

    pub(super) fn resolve_approval(&mut self, key: u64, cx: &mut Context<Self>) {
        if self
            .approvals
            .requests
            .front()
            .is_some_and(|item| item.key == key)
        {
            self.approvals.answers.clear();
            self.approvals.input = None;
            self.approvals.waiting = false;
            self.approvals.error = None;
        }
        self.approvals.requests.retain(|item| item.key != key);
        self.prepare_approval(cx);
    }

    pub(super) fn approval_rejected(&mut self, key: u64) {
        if self
            .approvals
            .requests
            .front()
            .is_some_and(|item| item.key == key)
        {
            self.approvals.waiting = false;
            self.approvals.error =
                Some("Invalid approval response. Review the request and try again.".into());
        }
    }

    fn prepare_approval(&mut self, cx: &mut Context<Self>) {
        if self.approvals.input.is_none()
            && self
                .approvals
                .requests
                .front()
                .is_some_and(|request| request.questions.iter().any(|question| question.free_text))
        {
            let colors = self.colors();
            self.approvals.input = Some(cx.new(|cx| ComposerInput::named(colors, "Answer", cx)));
        }
    }

    fn answer_approval(&mut self, key: u64, answer: ApprovalAnswer, cx: &mut Context<Self>) {
        if !self.approvals.waiting
            && let Some(request) = self.approvals.requests.front()
            && request.key == key
            && self.approval_matches(request)
        {
            match self.client.answer_approval(key, answer) {
                Ok(()) => {
                    self.approvals.waiting = true;
                    self.approvals.error = None;
                }
                Err(error) => self.approvals.error = Some(error),
            }
            cx.notify();
        }
    }

    fn answer_question(
        &mut self,
        key: u64,
        answer: String,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        if self.approvals.waiting {
            return;
        }
        let Some(request) = self
            .approvals
            .requests
            .front()
            .filter(|request| request.key == key)
        else {
            return;
        };
        if !self.approval_matches(request)
            || self.approvals.answers.len() >= request.questions.len()
        {
            return;
        }
        if !request.questions[self.approvals.answers.len()].accepts(&answer) {
            self.approvals.error = Some("Enter a valid answer for this question.".into());
            cx.notify();
            return;
        }
        if self.approvals.answers.len() + 1 == request.questions.len() {
            let mut answers = self.approvals.answers.clone();
            answers.push(answer);
            self.answer_approval(key, ApprovalAnswer::Answers(answers), cx);
        } else {
            self.approvals.answers.push(answer);
            self.approvals.error = None;
            if let Some(input) = &self.approvals.input {
                input.update(cx, |text, cx| text.clear(window, cx));
            }
            cx.notify();
        }
    }

    pub(super) fn approval_panel(&self, cx: &mut Context<Self>, colors: Colors) -> Option<Div> {
        let request = self
            .approvals
            .requests
            .front()
            .filter(|request| self.approval_matches(request))?;
        let key = request.key;
        let question = request.questions.get(self.approvals.answers.len());
        let file_details = request
            .item_id
            .as_deref()
            .filter(|_| request.requires_file_details)
            .and_then(|item| self.approval_file_details(item));
        let is_mcp = request.title == "MCP request";
        let action = |id, text, answer: fn() -> ApprovalAnswer, cx: &mut Context<Self>| {
            on_activate(
                button(id, text, colors, false),
                cx.listener(move |this, _, _, cx| this.answer_approval(key, answer(), cx)),
            )
        };
        Some(
            div()
                .mb_2()
                .p_2()
                .rounded_md()
                .border_1()
                .border_color(rgb(colors.border))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .id("approval-heading")
                        .role(gpui::Role::Heading)
                        .aria_label(request.title)
                        .child(request.title),
                )
                .when(
                    !request.detail.is_empty() || file_details.is_some(),
                    |panel| {
                        let detail = match file_details {
                            Some(detail) => format!("{}\n{detail}", request.detail),
                            None => request.detail.clone(),
                        };
                        panel.child(
                            div()
                                .id("approval-details")
                                .role(gpui::Role::Label)
                                .aria_value(detail.clone())
                                .max_h(ui_size(112.))
                                .overflow_y_scroll()
                                .text_size(ui_size(12.))
                                .child(detail),
                        )
                    },
                )
                .when(self.approvals.waiting, |panel| {
                    panel.child("Sending your response…")
                })
                .children(self.approvals.error.as_ref().map(|error| {
                    div()
                        .id("approval-error")
                        .role(gpui::Role::Status)
                        .aria_label(error.clone())
                        .child(error.clone())
                }))
                .when(!self.approvals.waiting, |panel| {
                    let body = if let Some(question) = question {
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .id("approval-question")
                                    .role(gpui::Role::Label)
                                    .aria_value(question.prompt.clone())
                                    .child(question.prompt.clone()),
                            )
                            .children(question.options.iter().enumerate().map(
                                |(index, (label, description))| {
                                    let answer = label.clone();
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(on_activate(
                                            button(("approval-option", index), "", colors, false)
                                                .aria_label(label.clone())
                                                .child(label.clone()),
                                            cx.listener(move |this, _, window, cx| {
                                                this.answer_question(
                                                    key,
                                                    answer.clone(),
                                                    window,
                                                    cx,
                                                )
                                            }),
                                        ))
                                        .when(!description.is_empty(), |row| {
                                            row.child(
                                                div()
                                                    .text_size(ui_size(11.))
                                                    .child(description.clone()),
                                            )
                                        })
                                },
                            ))
                            .when(question.free_text, |body| {
                                body.children(self.approvals.input.clone())
                                    .child(on_activate(
                                        button("answer-question", "Submit answer", colors, false),
                                        cx.listener(move |this, _, window, cx| {
                                            if let Some(input) = &this.approvals.input {
                                                let answer = input.read(cx).text.clone();
                                                this.answer_question(key, answer, window, cx);
                                            }
                                        }),
                                    ))
                            })
                            .when(question.optional, |body| {
                                body.child(on_activate(
                                    button("skip-question", "Skip optional answer", colors, false),
                                    cx.listener(move |this, _, window, cx| {
                                        this.answer_question(key, String::new(), window, cx)
                                    }),
                                ))
                            })
                    } else {
                        div()
                            .flex()
                            .gap_2()
                            .when(
                                !is_mcp
                                    && (!request.requires_file_details || file_details.is_some()),
                                |row| {
                                    row.child(action(
                                        "allow-request",
                                        "Allow once",
                                        || ApprovalAnswer::Allow,
                                        cx,
                                    ))
                                },
                            )
                            .child(action(
                                "decline-request",
                                "Decline",
                                || ApprovalAnswer::Decline,
                                cx,
                            ))
                    };
                    panel.child(body).child(action(
                        "cancel-request",
                        "Cancel request",
                        || ApprovalAnswer::Cancel,
                        cx,
                    ))
                }),
        )
    }

    pub(super) fn access_picker(&self, cx: &mut Context<Self>, colors: Colors) -> Div {
        let picker = div().flex().flex_col().gap_1().min_w_0();
        if !self.can_send() {
            return picker;
        }
        picker
            .child(on_activate(
                button(
                    "access-picker",
                    self.approvals.access.label(),
                    colors,
                    false,
                )
                .h(ui_size(25.))
                .text_size(ui_size(11.))
                .aria_label("Sandbox permissions")
                .aria_description(self.approvals.access.label()),
                cx.listener(|this, _, _, cx| {
                    this.approvals.show_access = !this.approvals.show_access;
                    cx.notify();
                }),
            ))
            .when(self.approvals.show_access, |picker| {
                picker.children(
                    [Access::ReadOnly, Access::Ask, Access::Workspace]
                        .into_iter()
                        .enumerate()
                        .map(|(index, access)| {
                            on_activate(
                                button(("access-choice", index), access.label(), colors, false),
                                cx.listener(move |this, _, _, cx| {
                                    this.approvals.access = access;
                                    this.approvals.show_access = false;
                                    cx.notify();
                                }),
                            )
                        }),
                )
            })
    }
}
