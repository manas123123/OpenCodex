//! Active plan progress and inline review setup composer banners.

use gpui::{AnyElement, Context, div, prelude::*, px, rgba};

use crate::frontend::{
    icons::{Icon, icon},
    motion::{animated_chevron, animated_swap, spring_bg_layer, step_in_block},
    primitives::{
        BadgeSize, BadgeVariant, ButtonSize, ButtonVariant, SpinnerSize, badge, button,
        collapsible_content, icon_button, segmented_track, spinner,
    },
    shell::AppShell,
    theme::{FONT_MONO, Palette, Radius, TypeScale, rem, with_alpha},
};

use super::{
    super::model::{ActivePlanProgress, PlanStepStatus, ReviewTargetKind},
    attached_drawer_shell,
};

/// Active multi-step plan banner (`turn/plan/updated`) tucked above the composer.
pub(crate) fn active_plan_banner(
    thread_key: &str,
    plan: &ActivePlanProgress,
    p: &Palette,
    reduced_motion: bool,
    cx: &mut Context<AppShell>,
) -> AnyElement {
    let completed = plan.completed_count();
    let total = plan.steps.len();
    let key_toggle = thread_key.to_owned();
    let surface = if p.is_dark { 0x1414_14FF } else { p.secondary };

    let mut content = div().flex().flex_col();
    let focus_ring = p.focus_ring_inset();
    content = content.child(
        div()
            .id("active-plan-header")
            .role(gpui::Role::Button)
            .aria_label("Toggle plan progress")
            .cursor_pointer()
            .focus_visible(move |s| s.shadow(focus_ring.clone()))
            .px(rem(14.0))
            .py(rem(7.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(rem(8.0))
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(plan) = this.composer.active_plans.get_mut(&key_toggle) {
                    plan.expanded = !plan.expanded;
                }
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(rem(8.0))
                    .min_w_0()
                    .child(icon(Icon::Sparkles, rem(13.0), p.info_foreground))
                    .child(
                        div()
                            .text_size(TypeScale::XS)
                            .font_weight(TypeScale::WEIGHT_MEDIUM)
                            .text_color(rgba(p.foreground))
                            .child("Plan"),
                    )
                    .when_some(plan.explanation.clone(), |r, expl| {
                        r.child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(TypeScale::XS)
                                .text_color(rgba(p.muted_foreground))
                                .child(expl),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(rem(6.0))
                    .flex_shrink_0()
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .text_size(TypeScale::XS2)
                            .text_color(rgba(p.muted_foreground))
                            .child(format!("{completed}/{total}")),
                    )
                    .child(animated_chevron(
                        "active-plan-chev",
                        icon(Icon::ChevronDown, rem(13.0), p.muted_foreground),
                        plan.expanded,
                        reduced_motion,
                    )),
            ),
    );

    if plan.expanded {
        let mut list = div()
            .px(rem(14.0))
            .pb(rem(10.0))
            .pt(px(2.0))
            .flex()
            .flex_col()
            .gap(rem(5.0));

        for (idx, step) in plan.steps.iter().enumerate() {
            let step_glyph = match step.status {
                PlanStepStatus::Completed => {
                    icon(Icon::CircleCheck, rem(13.0), p.success_foreground).into_any_element()
                }
                PlanStepStatus::InProgress => spinner(
                    ("plan-step-spin", idx),
                    SpinnerSize::Xs,
                    p.primary,
                    reduced_motion,
                )
                .into_any_element(),
                PlanStepStatus::Pending => {
                    icon(Icon::Minus, rem(13.0), p.muted_foreground).into_any_element()
                }
            };
            let text_color = match step.status {
                PlanStepStatus::InProgress => p.foreground,
                PlanStepStatus::Completed | PlanStepStatus::Pending => p.muted_foreground,
            };
            list = list.child(
                div()
                    .id(("plan-step", idx))
                    .flex()
                    .items_center()
                    .gap(rem(8.0))
                    .text_size(TypeScale::XS)
                    .text_color(rgba(text_color))
                    .child(step_glyph)
                    .child(step.label.clone()),
            );
        }
        content = content.child(collapsible_content(
            "active-plan-body",
            list,
            reduced_motion,
        ));
    }

    step_in_block(
        "active-plan-banner-in",
        attached_drawer_shell(p.border, surface, content),
        6.0,
        reduced_motion,
    )
}

/// Inline Review Setup banner (`review/start`) tucked above the composer.
pub(crate) fn review_setup_banner(
    shell: &AppShell,
    p: &Palette,
    cx: &mut Context<AppShell>,
) -> Option<AnyElement> {
    if !shell.composer.review.open {
        return None;
    }
    let active_target = shell.composer.review.target;
    let can_start = shell.composer.review.can_start();
    let surface = if p.is_dark { 0x1316_1CFF } else { p.card };
    let selected_bg = if p.is_dark {
        with_alpha(p.foreground, 0x1A)
    } else {
        p.card
    };

    let rm = shell.state.prefs.reduced_motion;
    let mut targets_row = segmented_track(p);

    for (idx, kind) in ReviewTargetKind::ALL.into_iter().enumerate() {
        let selected = kind == active_target;
        let hover_bg = p.accent;
        let focus_ring = p.focus_ring_inset();
        targets_row = targets_row.child(
            div()
                .id(("review-target", idx))
                .role(gpui::Role::Button)
                .aria_label(kind.label())
                .relative()
                .flex_1()
                .h(rem(24.0))
                .px(rem(8.0))
                .rounded(Radius::MD)
                .cursor_pointer()
                .focus_visible(move |s| s.shadow(focus_ring.clone()))
                .flex()
                .items_center()
                .justify_center()
                .text_size(TypeScale::XS2)
                .font_weight(if selected {
                    TypeScale::WEIGHT_MEDIUM
                } else {
                    TypeScale::WEIGHT_NORMAL
                })
                .text_color(rgba(if selected {
                    p.foreground
                } else {
                    p.muted_foreground
                }))
                .child(spring_bg_layer(
                    ("review-target-bg", idx),
                    Radius::MD,
                    selected,
                    0x0000_0000,
                    selected_bg,
                    rm,
                ))
                .when(!selected, |d| d.hover(move |s| s.bg(rgba(hover_bg))))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.select_review_target(kind, window, cx);
                }))
                .child(kind.label()),
        );
    }

    let body = div()
        .px(rem(14.0))
        .py(rem(10.0))
        .flex()
        .flex_col()
        .gap(rem(8.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(rem(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(rem(8.0))
                        .child(icon(Icon::GitCompare, rem(14.0), p.info_foreground))
                        .child(
                            div()
                                .text_size(TypeScale::XS)
                                .font_weight(TypeScale::WEIGHT_MEDIUM)
                                .text_color(rgba(p.foreground))
                                .child("Inline code review"),
                        )
                        .child(badge(
                            p,
                            BadgeVariant::Info,
                            BadgeSize::Sm,
                            "review/start",
                            None,
                        )),
                )
                .child(
                    icon_button(
                        "close-review-setup",
                        p,
                        ButtonVariant::GhostMuted,
                        ButtonSize::IconXs,
                        Icon::X,
                        "Close review setup",
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.composer.review.open = false;
                        cx.notify();
                    })),
                ),
        )
        .child(targets_row)
        .when(active_target.needs_argument(), |col| {
            col.child(collapsible_content(
                "review-arg-in",
                div()
                    .h(rem(30.0))
                    .px(rem(10.0))
                    .rounded(Radius::LG)
                    .bg(rgba(p.input_surface))
                    .border_1()
                    .border_color(rgba(p.input))
                    .flex()
                    .items_center()
                    .text_size(TypeScale::XS)
                    .child(shell.review_arg_input.clone()),
                rm,
            ))
        })
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(rem(8.0))
                .child(animated_swap(
                    ("review-desc", active_target as usize),
                    div()
                        .text_size(TypeScale::XS2)
                        .text_color(rgba(p.muted_foreground))
                        .child(match active_target {
                            ReviewTargetKind::Uncommitted => {
                                "Reviews staged, unstaged, and untracked changes."
                            }
                            ReviewTargetKind::BaseBranch => {
                                "Compares current HEAD against the specified base branch."
                            }
                            ReviewTargetKind::Commit => "Reviews a single commit by SHA.",
                            ReviewTargetKind::Custom => {
                                "Runs a guided review using your custom focus instructions."
                            }
                        }),
                    rm,
                ))
                .child(
                    button(
                        "start-review-btn",
                        p,
                        ButtonVariant::Default,
                        ButtonSize::Xs,
                        Some("Start review"),
                        Some(Icon::GitCompare),
                        !can_start,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.submit_inline_review(cx);
                    })),
                ),
        );

    Some(step_in_block(
        "review-setup-banner-in",
        attached_drawer_shell(p.info_border, surface, body),
        6.0,
        rm,
    ))
}
