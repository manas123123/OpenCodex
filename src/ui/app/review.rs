use gpui::{Context, Div, Entity, div, prelude::*, rgb};

use crate::{
    codex::ReviewTarget,
    ui::{
        components::{button, on_activate},
        composer_input::ComposerInput,
        design::{Colors, ui_size},
    },
};

use super::AppPreview;

#[derive(Clone, Copy, Default, Eq, PartialEq)]
enum TargetKind {
    #[default]
    Uncommitted,
    Branch,
    Commit,
    Custom,
}

impl TargetKind {
    fn label(self) -> &'static str {
        match self {
            Self::Uncommitted => "Uncommitted changes",
            Self::Branch => "Base branch",
            Self::Commit => "Commit",
            Self::Custom => "Custom instructions",
        }
    }

    fn target(self, input: &str) -> Option<ReviewTarget> {
        if self != Self::Uncommitted && (input.is_empty() || input.len() > 4096) {
            return None;
        }
        match self {
            Self::Uncommitted => Some(ReviewTarget::Uncommitted),
            Self::Branch if !input.starts_with('-') && !input.chars().any(char::is_whitespace) => {
                Some(ReviewTarget::Branch(input.into()))
            }
            Self::Commit
                if (7..=64).contains(&input.len())
                    && input.bytes().all(|c| c.is_ascii_hexdigit()) =>
            {
                Some(ReviewTarget::Commit(input.into()))
            }
            Self::Custom => Some(ReviewTarget::Custom(input.into())),
            _ => None,
        }
    }
}

#[derive(Default)]
pub(super) struct Review {
    target: TargetKind,
    input: Option<Entity<ComposerInput>>,
    error: Option<&'static str>,
}

impl AppPreview {
    pub(super) fn review_picker(&self, cx: &mut Context<Self>, colors: Colors) -> Option<Div> {
        if !self.can_send() || self.selected_thread.is_none() {
            return None;
        }
        Some(div().flex().flex_col().gap_1().child(on_activate(
            button(
                "review-picker",
                if self.review.input.is_some() {
                    "Close review setup"
                } else {
                    "Review changes"
                },
                colors,
                false,
            ),
            cx.listener(move |this, _, _, cx| {
                if this.review.input.is_some() {
                    this.review = Review::default();
                } else {
                    this.review.input =
                        Some(cx.new(|cx| ComposerInput::named(colors, "Review target", cx)));
                }
                cx.notify();
            }),
        )))
    }

    pub(super) fn review_panel(&self, cx: &mut Context<Self>, colors: Colors) -> Option<Div> {
        let input = self.review.input.clone()?;
        Some(
            div()
                .mb_2()
                .p_2()
                .border_1()
                .border_color(rgb(colors.border))
                .rounded_md()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div().flex().flex_wrap().gap_2().children(
                        [
                            TargetKind::Uncommitted,
                            TargetKind::Branch,
                            TargetKind::Commit,
                            TargetKind::Custom,
                        ]
                        .into_iter()
                        .enumerate()
                        .map(|(index, target)| {
                            on_activate(
                                button(
                                    ("review-target", index),
                                    target.label(),
                                    colors,
                                    target == self.review.target,
                                ),
                                cx.listener(move |this, _, window, cx| {
                                    if this.review.target != target {
                                        this.review.target = target;
                                        this.review.error = None;
                                        if let Some(input) = &this.review.input {
                                            input.update(cx, |editor, cx| editor.clear(window, cx));
                                        }
                                        cx.notify();
                                    }
                                }),
                            )
                        }),
                    ),
                )
                .when(self.review.target != TargetKind::Uncommitted, |panel| {
                    panel.child(input)
                })
                .children(self.review.error.map(|error| {
                    div()
                        .id("review-error")
                        .role(gpui::Role::Status)
                        .aria_label(error)
                        .text_size(ui_size(12.))
                        .child(error)
                }))
                .child(on_activate(
                    button("start-review", "Start review", colors, true),
                    cx.listener(|this, _, _, cx| {
                        if !this.can_send() {
                            return;
                        }
                        let Some(thread) = this.selected_thread.clone() else {
                            return;
                        };
                        let input = this
                            .review
                            .input
                            .as_ref()
                            .map_or("", |input| input.read(cx).text.trim());
                        let Some(target) = this.review.target.target(input) else {
                            this.review.error =
                                Some("Enter a valid branch, commit ID, or review instructions.");
                            cx.notify();
                            return;
                        };
                        match this.client.review(thread, target) {
                            Ok(()) => {
                                this.review = Review::default();
                                this.turn.begin(String::new());
                                this.status = "Starting review…".into();
                            }
                            Err(error) => this.status = error,
                        }
                        cx.notify();
                    }),
                )),
        )
    }
}
