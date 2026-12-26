//! Attached top composer banners (`ComposerBanner` dock) for:
//! - Pending approvals (Command, FileChange, Permissions)
//! - Pending tool user-input & MCP primitive forms (multi-question, radio/check, `Kbd` shortcuts)
//! - Inline Review setup (`Uncommitted`, `Base branch`, `Commit`, `Custom`)
//! - Active Plan progress (`turn/plan/updated`)
//! - Thread error / warning alert (`ThreadErrorBanner`)
//!
//! References (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/chat/ComposerBanner.tsx`
//! - `apps/web/src/components/chat/ComposerPendingApprovalActions.tsx`
//! - `apps/web/src/components/chat/ComposerPendingUserInputPanel.tsx`
//! - `apps/web/src/components/chat/ThreadErrorBanner.tsx`

use gpui::{AnimationExt, AnyElement, Context, Div, SharedString, div, prelude::*, px, rgba};

use crate::frontend::{
    icons::{Icon, icon},
    motion::{
        Springs, animated_chevron, animated_swap, spring_bg_layer, spring_bool, step_in_block,
    },
    primitives::{
        BadgeSize, BadgeVariant, ButtonSize, ButtonVariant, KbdVariant, SpinnerSize,
        animated_overlay, badge, button, collapsible_content, icon_button, kbd, spinner,
    },
    shell::AppShell,
    theme::{FONT_MONO, Palette, Radius, TypeScale, rem, with_alpha},
};

use super::model::{
    ActivePlanProgress, ApprovalKind, BannerTone, ComposerPopover, PendingApprovalRequest,
    PlanStepStatus, ReviewTargetKind, ThreadErrorAlert,
};

/// Floating alert banner above the composer matching `ThreadErrorBanner.tsx`.
pub(crate) fn thread_error_banner(
    thread_key: &str,
    alert: &ThreadErrorAlert,
    p: &Palette,
    reduced_motion: bool,
    cx: &mut Context<AppShell>,
) -> AnyElement {
    let (bg, border, fg) = match alert.tone {
        BannerTone::Error => (p.error_surface, p.error_border, p.error_foreground),
        BannerTone::Warning => (p.warning_surface, p.warning_border, p.warning_foreground),
    };
    let key = thread_key.to_owned();
    let el = div()
        .id("thread-error-banner")
        .mb(rem(8.0))
        .px(rem(12.0))
        .py(rem(9.0))
        .rounded(Radius::XL)
        .bg(rgba(bg))
        .border_1()
        .border_color(rgba(border))
        .flex()
        .flex_row()
        .items_start()
        .gap(rem(10.0))
        .child(
            div()
                .pt(px(2.0))
                .child(icon(Icon::CircleAlert, rem(15.0), fg)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(TypeScale::XS)
                        .font_weight(TypeScale::WEIGHT_MEDIUM)
                        .text_color(rgba(fg))
                        .child(alert.title.clone()),
                )
                .child(
                    div()
                        .text_size(TypeScale::XS)
                        .text_color(rgba(p.foreground))
                        .child(alert.message.clone()),
                ),
        )
        .child(
            icon_button(
                "dismiss-thread-error",
                p,
                ButtonVariant::GhostMuted,
                ButtonSize::IconXs,
                Icon::X,
                "Dismiss error",
                false,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.composer.thread_errors.remove(&key);
                cx.notify();
            })),
        );

    animated_overlay("anim-thread-error", el, reduced_motion)
}

/// Wraps attached top drawer content in T3 Code's tucked `ComposerBanner.Attachment` shell.
fn attached_drawer_shell(border_tint: u32, surface_tint: u32, body: Div) -> Div {
    div()
        .mx(rem(10.0))
        .rounded_t(rem(14.0))
        .border_1()
        .border_b_0()
        .border_color(rgba(border_tint))
        .bg(rgba(surface_tint))
        .child(body)
}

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
    let track_bg = with_alpha(p.input, if p.is_dark { 0x2E } else { 0x66 });
    let selected_bg = if p.is_dark {
        with_alpha(p.foreground, 0x1A)
    } else {
        p.card
    };

    let rm = shell.state.prefs.reduced_motion;
    let mut targets_row = div()
        .p(px(2.0))
        .rounded(Radius::LG)
        .bg(rgba(track_bg))
        .flex()
        .flex_row()
        .gap(px(2.0));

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

/// Renders either the Pending Approval card or the Pending User-Input / MCP Form panel.
pub(crate) fn pending_approval_banner(
    shell: &AppShell,
    thread_key: &str,
    approval: &PendingApprovalRequest,
    p: &Palette,
    cx: &mut Context<AppShell>,
) -> AnyElement {
    if approval.is_question_flow() {
        pending_user_input_panel(shell, thread_key, approval, p, cx)
    } else {
        pending_decision_panel(shell, thread_key, approval, p, cx)
    }
}

/// Command / FileChange / Permissions approval banner matching
/// `ComposerBanner.tsx` + `ComposerPendingApprovalActions.tsx`.
fn pending_decision_panel(
    shell: &AppShell,
    thread_key: &str,
    approval: &PendingApprovalRequest,
    p: &Palette,
    cx: &mut Context<AppShell>,
) -> AnyElement {
    let rm = shell.state.prefs.reduced_motion;
    let key_toggle = thread_key.to_owned();
    let key_approve = thread_key.to_owned();
    let key_decline = thread_key.to_owned();
    let badge_text = match approval.kind {
        ApprovalKind::Command => "Command approval",
        ApprovalKind::FileChange => "File edit approval",
        ApprovalKind::Permissions => "Permission request",
        ApprovalKind::ToolQuestion => "Question",
        ApprovalKind::McpForm => "MCP input",
    };

    let surface = if p.is_dark { 0x1814_0FFF } else { p.card };
    let border_tint = p.warning_border;

    let mut content = div().flex().flex_col();

    let focus_ring = p.focus_ring_inset();
    // Header row
    content = content.child(
        div()
            .id("approval-banner-header")
            .role(gpui::Role::Button)
            .aria_label("Toggle approval details")
            .cursor_pointer()
            .focus_visible(move |s| s.shadow(focus_ring.clone()))
            .px(rem(14.0))
            .py(rem(9.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(rem(10.0))
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(req) = this.composer.approvals.get_mut(&key_toggle) {
                    req.expanded = !req.expanded;
                }
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(rem(8.0))
                    .min_w_0()
                    .child(icon(Icon::TriangleAlert, rem(14.0), p.warning_foreground))
                    .child(badge(
                        p,
                        BadgeVariant::Warning,
                        BadgeSize::Sm,
                        badge_text,
                        None,
                    ))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(TypeScale::XS)
                            .font_weight(TypeScale::WEIGHT_MEDIUM)
                            .text_color(rgba(p.foreground))
                            .child(approval.title.clone()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(rem(6.0))
                    .flex_shrink_0()
                    .child(animated_chevron(
                        "approval-banner-chev",
                        icon(Icon::ChevronDown, rem(13.0), p.muted_foreground),
                        approval.expanded,
                        rm,
                    )),
            ),
    );

    if approval.expanded {
        content = content.child(collapsible_content(
            "approval-banner-body",
            div()
                .px(rem(14.0))
                .pb(rem(10.0))
                .flex()
                .flex_col()
                .gap(rem(8.0))
                .when(!approval.summary.is_empty(), |col| {
                    col.child(
                        div()
                            .text_size(TypeScale::XS)
                            .text_color(rgba(p.muted_foreground))
                            .child(approval.summary.clone()),
                    )
                })
                .when(!approval.detail.is_empty(), |col| {
                    col.child(
                        div()
                            .id("approval-detail-scroll")
                            .w_full()
                            .max_h(rem(132.0))
                            .overflow_y_scroll()
                            .px(rem(10.0))
                            .py(rem(8.0))
                            .rounded(Radius::LG)
                            .bg(rgba(p.code_background))
                            .border_1()
                            .border_color(rgba(p.border))
                            .font_family(FONT_MONO)
                            .text_size(TypeScale::XS2)
                            .line_height(rem(17.0))
                            .text_color(rgba(p.code_foreground))
                            .child(approval.detail.clone()),
                    )
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(rem(8.0))
                        .child(
                            div()
                                .text_size(TypeScale::XS2)
                                .text_color(rgba(p.muted_foreground))
                                .child("Or type feedback below to decline and redirect."),
                        )
                        .child(
                            div()
                                .relative()
                                .flex()
                                .items_center()
                                .gap(rem(6.0))
                                .child(
                                    button(
                                        "approval-decline",
                                        p,
                                        ButtonVariant::Outline,
                                        ButtonSize::Xs,
                                        Some("Decline"),
                                        None,
                                        approval.responding,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            this.respond_to_approval(&key_decline, "decline", cx);
                                        },
                                    )),
                                )
                                .child(
                                    button(
                                        "approval-approve",
                                        p,
                                        ButtonVariant::Default,
                                        ButtonSize::Xs,
                                        Some("Approve"),
                                        Some(Icon::Check),
                                        approval.responding,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            this.respond_to_approval(&key_approve, "accept", cx);
                                        },
                                    )),
                                )
                                .child(
                                    icon_button(
                                        "approval-more",
                                        p,
                                        ButtonVariant::Outline,
                                        ButtonSize::IconXs,
                                        Icon::Ellipsis,
                                        "More approval options",
                                        approval.responding,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            this.toggle_composer_popover(
                                                ComposerPopover::ApprovalMore,
                                                cx,
                                            );
                                        },
                                    )),
                                ),
                        ),
                ),
            rm,
        ));
    }

    step_in_block(
        "pending-decision-banner-in",
        attached_drawer_shell(border_tint, surface, content),
        6.0,
        rm,
    )
}

/// Multi-question Tool User-Input / MCP Primitive Form banner matching
/// `ComposerPendingUserInputPanel.tsx` (`OptionRadio`, `Kbd` `Alt+1..9`, `1/N` step counter).
fn pending_user_input_panel(
    shell: &AppShell,
    thread_key: &str,
    approval: &PendingApprovalRequest,
    p: &Palette,
    cx: &mut Context<AppShell>,
) -> AnyElement {
    let Some(question) = approval.active_question() else {
        return div().into_any_element();
    };
    let draft = approval.active_draft();
    let custom_active = draft.is_some_and(|d| !d.custom_text.trim().is_empty());
    let rm = shell.state.prefs.reduced_motion;
    let total = approval.questions.len();
    let step = approval.question_index + 1;

    let key_toggle = thread_key.to_owned();
    let key_dismiss = thread_key.to_owned();
    let surface = if p.is_dark { 0x1215_1CFF } else { p.card };
    let border_tint = p.info_border;

    let mut content = div().flex().flex_col();

    let focus_ring = p.focus_ring_inset();
    // Collapsible header row
    content = content.child(
        div()
            .id("pending-question-header")
            .role(gpui::Role::Button)
            .aria_label("Toggle question panel")
            .cursor_pointer()
            .focus_visible(move |s| s.shadow(focus_ring.clone()))
            .px(rem(14.0))
            .py(rem(7.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(rem(8.0))
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(req) = this.composer.approvals.get_mut(&key_toggle) {
                    req.expanded = !req.expanded;
                }
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(rem(8.0))
                    .min_w_0()
                    .child(badge(
                        p,
                        BadgeVariant::Info,
                        BadgeSize::Sm,
                        if approval.kind == ApprovalKind::McpForm {
                            "MCP form"
                        } else {
                            "Question"
                        },
                        None,
                    ))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(TypeScale::XS)
                            .font_weight(TypeScale::WEIGHT_MEDIUM)
                            .text_color(rgba(p.foreground))
                            .child(question.header.clone()),
                    )
                    .when(!approval.expanded, |r| {
                        r.child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(TypeScale::XS)
                                .text_color(rgba(p.muted_foreground))
                                .child(format!("· {}", question.prompt)),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(rem(6.0))
                    .flex_shrink_0()
                    .when(total > 1, |r| {
                        r.child(
                            div()
                                .font_family(FONT_MONO)
                                .text_size(TypeScale::XS2)
                                .text_color(rgba(p.muted_foreground))
                                .child(format!("{step}/{total}")),
                        )
                    })
                    .child(animated_chevron(
                        "pending-question-chev",
                        icon(Icon::ChevronDown, rem(13.0), p.muted_foreground),
                        approval.expanded,
                        rm,
                    ))
                    .child(
                        icon_button(
                            "dismiss-question",
                            p,
                            ButtonVariant::GhostMuted,
                            ButtonSize::IconXs,
                            Icon::X,
                            "Dismiss without answering",
                            approval.responding,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.respond_to_approval(&key_dismiss, "decline", cx);
                        })),
                    ),
            ),
    );

    if approval.expanded {
        let mut options_col = div().flex().flex_col().gap(px(2.0)).mt(rem(6.0));
        let hover_bg = with_alpha(p.muted, if p.is_dark { 0xFF } else { 0xCC });

        for (idx, opt) in question.options.iter().enumerate() {
            let selected =
                !custom_active && draft.is_some_and(|d| d.selected.iter().any(|v| v == &opt.value));
            let t_key = thread_key.to_owned();
            let q_id = question.id.clone();
            let opt_val = opt.value.clone();
            let multi = question.multi_select;

            let focus_ring = p.focus_ring_inset();
            options_col = options_col.child(
                div()
                    .id(("q-opt", idx))
                    .role(gpui::Role::Button)
                    .aria_label(opt.label.clone())
                    .w_full()
                    .px(rem(8.0))
                    .py(rem(6.0))
                    .rounded(Radius::MD)
                    .focus_visible(move |s| s.shadow(focus_ring.clone()))
                    .cursor_pointer()
                    .flex()
                    .items_start()
                    .gap(rem(10.0))
                    .when(selected, |r| {
                        r.bg(rgba(with_alpha(
                            p.primary,
                            if p.is_dark { 0x1E } else { 0x14 },
                        )))
                    })
                    .when(!selected, |r| r.hover(move |s| s.bg(rgba(hover_bg))))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.select_pending_question_option(&t_key, &q_id, &opt_val, cx);
                    }))
                    .child(div().pt(px(2.0)).child(option_indicator(
                        SharedString::from(format!("q-ind-{}-{}", approval.question_index, idx)),
                        multi,
                        selected,
                        p,
                        rm,
                    )))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(TypeScale::SM)
                                    .font_weight(TypeScale::WEIGHT_MEDIUM)
                                    .text_color(rgba(if selected {
                                        p.foreground
                                    } else {
                                        with_alpha(p.foreground, 0xD9)
                                    }))
                                    .child(opt.label.clone()),
                            )
                            .when_some(opt.description.clone(), |c, desc| {
                                c.child(
                                    div()
                                        .text_size(TypeScale::XS2)
                                        .text_color(rgba(p.muted_foreground))
                                        .child(desc),
                                )
                            }),
                    )
                    .when(idx < 9, |r| {
                        r.child(kbd(p, KbdVariant::Default, format!("Alt+{}", idx + 1)))
                    }),
            );
        }

        let question_body = div()
            .id("pending-question-scroll")
            .px(rem(16.0))
            .pb(rem(10.0))
            .max_h(rem(220.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .child(step_in_block(
                ("q-step", approval.question_index),
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(TypeScale::SM)
                            .line_height(rem(20.0))
                            .text_color(rgba(p.foreground))
                            .child(question.prompt.clone()),
                    )
                    .when(!question.options.is_empty(), |col| col.child(options_col))
                    .when_some(approval.validation_error.clone(), |col, err| {
                        col.child(
                            div()
                                .mt(rem(6.0))
                                .flex()
                                .items_center()
                                .gap(rem(6.0))
                                .text_size(TypeScale::XS)
                                .text_color(rgba(p.error_foreground))
                                .child(icon(Icon::CircleAlert, rem(13.0), p.error_foreground))
                                .child(err),
                        )
                    }),
                4.0,
                rm,
            ));
        content = content.child(collapsible_content(
            "pending-question-body",
            div().child(question_body),
            rm,
        ));
    }

    step_in_block(
        "pending-question-banner-in",
        attached_drawer_shell(border_tint, surface, content),
        6.0,
        rm,
    )
}

/// Custom `OptionRadio` / checkbox indicator matching `ComposerPendingUserInputPanel.tsx:419-435`.
fn option_indicator(
    id: impl Into<gpui::ElementId>,
    multi: bool,
    checked: bool,
    p: &Palette,
    reduced_motion: bool,
) -> impl IntoElement {
    let off_border = rgba(p.input);
    let on_border = rgba(p.primary);
    let off_bg = rgba(p.input_surface);
    let on_bg = rgba(p.primary);

    let base = div()
        .size(rem(16.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .border_1();

    let shaped = if multi {
        base.rounded(Radius::SM).when(checked, |b| {
            b.child(icon(Icon::Check, rem(11.0), p.primary_foreground))
        })
    } else {
        base.rounded(Radius::FULL).when(checked, |b| {
            b.child(
                div()
                    .size(rem(6.0))
                    .rounded(Radius::FULL)
                    .bg(rgba(p.primary_foreground)),
            )
        })
    };

    shaped.with_spring(
        id,
        spring_bool(Springs::SNAPPY, checked, reduced_motion),
        move |el, phase| {
            el.border_color(phase.interpolate_clamped(off_border, on_border))
                .bg(phase.interpolate_clamped(off_bg, on_bg))
        },
    )
}
