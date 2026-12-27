//! T3 Code `ComposerSurface`, `ComposerAttachmentStrip`, `ComposerControlsBar`,
//! `ComposerPrimaryActions`, and centered `DraftHero` for blank new threads.
//!
//! References (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/chat/ComposerSurface.tsx`
//! - `apps/web/src/components/chat/ComposerAttachmentStrip.tsx`
//! - `apps/web/src/components/chat/ComposerControlsBar.tsx`
//! - `apps/web/src/components/chat/ComposerPrimaryActions.tsx`
//! - `apps/web/src/components/chat/ChatComposer.tsx`

use gpui::{
    AnimationExt, AnyElement, Context, Div, Focusable, SharedString, Window, div, prelude::*, rgba,
};

use crate::frontend::{
    icons::{Icon, brand_mark, icon},
    motion::{Springs, spring_bool, step_in, step_in_block},
    primitives::{BadgeSize, BadgeVariant, ButtonSize, ButtonVariant, badge, button, icon_button},
    shell::AppShell,
    state::project_display_name,
    theme::{FONT_MONO, Layout, Palette, Radius, TypeScale, rem, with_alpha},
};

use super::{
    banners::{
        active_plan_banner, pending_approval_banner, review_setup_banner, thread_error_banner,
    },
    model::{
        AttachmentKind, ComposerState, DraftAttachment, MAX_ATTACHMENTS, MAX_PROMPT_BYTES,
        PrimaryActionMode,
    },
    pickers::{composer_control_chip, model_effort_trigger, permissions_trigger},
};

/// Starter prompts shown on the blank Draft Hero (preview & new-thread convenience).
const HERO_SUGGESTIONS: [(&str, &str); 3] = [
    (
        "Audit focus & keyboard flow",
        "Audit keyboard navigation, Escape priority, and focus rings across the native GPUI shell.",
    ),
    (
        "Review uncommitted changes",
        "Review uncommitted changes in src/frontend/ for layout consistency and memory bounds.",
    ),
    (
        "Draft an implementation plan",
        "Propose a step-by-step plan to wire the native composer to codex app-server turn/start.",
    ),
];

/// Bottom-docked composer lane (`max-w-[46rem]`, `px-5 pb-3`) matching T3 Code.
pub(crate) fn composer_dock(
    shell: &AppShell,
    window: &Window,
    cx: &mut Context<AppShell>,
    p: &Palette,
) -> Div {
    div()
        .w_full()
        .flex_shrink_0()
        .px(Layout::WORKSPACE_GUTTER)
        .pt(rem(4.0))
        .pb(rem(14.0))
        .bg(rgba(p.background))
        .child(composer_column(shell, window, cx, p))
}

/// Centered Draft Hero view for a blank new thread (`selected().is_none()`).
pub(crate) fn draft_hero(
    shell: &AppShell,
    window: &Window,
    cx: &mut Context<AppShell>,
    p: &Palette,
) -> Div {
    let workspace = shell
        .state
        .active_project_path()
        .map(project_display_name)
        .unwrap_or_else(|| "No workspace selected".into());

    let rm = shell.state.prefs.reduced_motion;
    let mut chips = div()
        .mt(rem(14.0))
        .flex()
        .flex_wrap()
        .justify_center()
        .gap(rem(8.0));

    for (idx, (label, prompt)) in HERO_SUGGESTIONS.into_iter().enumerate() {
        let prompt_owned = prompt.to_owned();
        chips = chips.child(step_in(
            ("hero-chip-in", idx),
            button(
                ("hero-suggestion", idx),
                p,
                ButtonVariant::Outline,
                ButtonSize::XsPill,
                Some(label),
                Some(Icon::Sparkles),
                !shell.state.connection.is_connected(),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.apply_hero_suggestion(prompt_owned.clone(), window, cx);
            })),
            10.0,
            rm,
        ));
    }

    div()
        .flex_1()
        .min_h_0()
        .w_full()
        .px(Layout::WORKSPACE_GUTTER)
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .bg(rgba(p.background))
        .child(
            div()
                .w_full()
                .max_w(Layout::CHAT_CONTENT_MAX_WIDTH)
                .flex()
                .flex_col()
                .items_center()
                .child(
                    div()
                        .mb(rem(18.0))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(rem(8.0))
                        .child(step_in(
                            "hero-brand-in",
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(rem(8.0))
                                .child(brand_mark(36.0, p))
                                .child(
                                    div()
                                        .text_size(TypeScale::X2L)
                                        .font_weight(TypeScale::WEIGHT_SEMIBOLD)
                                        .text_color(rgba(p.foreground))
                                        .child("Open Codex"),
                                ),
                            4.0,
                            rm,
                        ))
                        .child(step_in(
                            "hero-badges-in",
                            div()
                                .flex()
                                .items_center()
                                .gap(rem(6.0))
                                .child(badge(
                                    p,
                                    BadgeVariant::Outline,
                                    BadgeSize::Default,
                                    workspace,
                                    Some(Icon::Folder),
                                ))
                                .when(!shell.state.connection.is_connected(), |row| {
                                    row.child(badge(
                                        p,
                                        BadgeVariant::Error,
                                        BadgeSize::Default,
                                        "Disconnected",
                                        None,
                                    ))
                                }),
                            6.0,
                            rm,
                        )),
                )
                .child(step_in_block(
                    "hero-composer-in",
                    composer_column(shell, window, cx, p),
                    8.0,
                    rm,
                ))
                .child(chips),
        )
}

/// Shared `max-w-[46rem]` column containing floating alerts, attached top banners,
/// floating pickers, and the main `rounded-2xl` composer card.
fn composer_column(
    shell: &AppShell,
    window: &Window,
    cx: &mut Context<AppShell>,
    p: &Palette,
) -> Div {
    let thread_key = ComposerState::draft_key(shell.state.selected_thread.as_deref());
    let draft = shell.composer.draft(&thread_key);
    let connected = shell.state.connection.is_connected();
    let turn_running = shell.is_active_turn_running();
    let mode = shell
        .composer
        .primary_action_mode(&thread_key, connected, turn_running);

    let pending_approval = shell.composer.approvals.get(&thread_key);
    let active_plan = shell.composer.active_plans.get(&thread_key);
    let error_alert = shell.composer.thread_errors.get(&thread_key);
    let editor_focused = shell.composer_editor.focus_handle(cx).is_focused(window);
    let rm = shell.state.prefs.reduced_motion;

    // Only one top attached drawer displays at a time (Priority: Approval/Question > Review > Plan).
    let attached_banner: Option<AnyElement> = if let Some(approval) = pending_approval {
        Some(pending_approval_banner(shell, &thread_key, approval, p, cx))
    } else if let Some(review_el) = review_setup_banner(shell, p, cx) {
        Some(review_el)
    } else {
        active_plan.map(|plan| {
            active_plan_banner(&thread_key, plan, p, shell.effective_reduced_motion(), cx)
        })
    };

    let bytes = draft.prompt_bytes();
    let over_limit = draft.exceeds_prompt_limit();
    let near_limit = bytes > (MAX_PROMPT_BYTES * 85) / 100;

    let rest_border = rgba(if over_limit { p.error_border } else { p.border });
    let focus_border = rgba(if over_limit {
        p.error_border
    } else {
        with_alpha(p.ring, if p.is_dark { 0x99 } else { 0x80 })
    });

    let card = div()
        .id("composer-main-surface")
        .w_full()
        .rounded(Radius::X2L)
        .bg(rgba(p.card))
        .border_1()
        .on_click(cx.listener(|this, _, window, cx| {
            this.composer_editor.focus_handle(cx).focus(window, cx);
        }))
        .shadow(if editor_focused {
            let mut shadows = p.composer_shadows();
            shadows.extend(p.input_focus_ring());
            shadows
        } else {
            p.composer_shadows()
        })
        .flex()
        .flex_col()
        // Attachment strip + Editor body (`px-4 pt-3.5 pb-2`)
        .child(
            div()
                .px(rem(16.0))
                .pt(rem(14.0))
                .pb(rem(8.0))
                .flex()
                .flex_col()
                .gap(rem(8.0))
                .when(!draft.attachments.is_empty(), |body| {
                    body.child(attachment_strip(&thread_key, &draft.attachments, p, rm, cx))
                })
                .child(shell.composer_editor.clone()),
        )
        // Prompt byte limit validation (`ComposerPromptLengthValidation`)
        .when(near_limit || shell.composer.inline_notice.is_some(), |c| {
            let msg = if over_limit {
                format!(
                    "Prompt exceeds {MAX_PROMPT_BYTES} byte limit ({bytes} / {MAX_PROMPT_BYTES} B)."
                )
            } else if let Some(note) = shell.composer.inline_notice.clone() {
                note
            } else {
                format!("{bytes} / {MAX_PROMPT_BYTES} bytes")
            };
            c.child(step_in_block(
                "composer-inline-note",
                div()
                    .px(rem(16.0))
                    .pb(rem(6.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(TypeScale::XS2)
                    .font_family(FONT_MONO)
                    .text_color(rgba(if over_limit {
                        p.error_foreground
                    } else {
                        p.muted_foreground
                    }))
                    .child(msg)
                    .when(shell.composer.inline_notice.is_some() && !over_limit, |r| {
                        r.child(
                            div()
                                .id("clear-composer-inline-note")
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.composer.inline_notice = None;
                                    cx.notify();
                                }))
                                .child(icon(Icon::X, rem(11.0), p.muted_foreground)),
                        )
                    }),
                3.0,
                rm,
            ))
        })
        // Footer controls bar (`px-2 pb-2`) matching `ComposerControlsBar.tsx` + `ComposerPrimaryActions.tsx`
        .child(composer_footer_bar(
            shell,
            &thread_key,
            &draft.attachments,
            pending_approval,
            mode,
            turn_running,
            connected,
            p,
            cx,
        ))
        .with_spring(
            "composer-focus-ring",
            spring_bool(Springs::SNAPPY, editor_focused, rm),
            move |el, phase| el.border_color(phase.interpolate_clamped(rest_border, focus_border)),
        );

    div()
        .relative()
        .mx_auto()
        .w_full()
        .max_w(Layout::CHAT_CONTENT_MAX_WIDTH)
        .flex()
        .flex_col()
        .when_some(error_alert, |col, alert| {
            col.child(thread_error_banner(&thread_key, alert, p, rm, cx))
        })
        .children(attached_banner)
        .child(card)
}

/// Compact attachment strip above the editor (`ComposerAttachmentStrip.tsx`).
fn attachment_strip(
    thread_key: &str,
    attachments: &[DraftAttachment],
    p: &Palette,
    reduced_motion: bool,
    cx: &mut Context<AppShell>,
) -> Div {
    let mut row = div().flex().flex_wrap().items_center().gap(rem(6.0));
    for (idx, att) in attachments.iter().enumerate() {
        let key = thread_key.to_owned();
        let id = att.id.clone();
        let anim_id = SharedString::from(format!("att-in:{id}"));
        let kind_icon = match att.kind {
            AttachmentKind::Image => Icon::Image,
            AttachmentKind::File => Icon::FileText,
        };
        let chip = div()
            .id(("composer-att", idx))
            .h(rem(32.0))
            .pl(rem(8.0))
            .pr(rem(4.0))
            .rounded(Radius::LG)
            .bg(rgba(p.secondary))
            .border_1()
            .border_color(rgba(p.border))
            .flex()
            .items_center()
            .gap(rem(6.0))
            .child(icon(kind_icon, rem(13.0), p.muted_foreground))
            .child(
                div()
                    .max_w(rem(160.0))
                    .truncate()
                    .text_size(TypeScale::XS)
                    .font_weight(TypeScale::WEIGHT_MEDIUM)
                    .text_color(rgba(p.foreground))
                    .child(att.name.clone()),
            )
            .child(
                div()
                    .font_family(FONT_MONO)
                    .text_size(TypeScale::XS3)
                    .text_color(rgba(p.muted_foreground))
                    .child(att.formatted_size()),
            )
            .child(
                icon_button(
                    ("remove-att", idx),
                    p,
                    ButtonVariant::GhostMuted,
                    ButtonSize::IconXs,
                    Icon::X,
                    "Remove attachment",
                    false,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.composer.draft_mut(&key).remove_attachment(&id);
                    this.composer.inline_notice = None;
                    cx.notify();
                })),
            );
        row = row.child(step_in(anim_id, chip, 4.0, reduced_motion));
    }
    row
}

#[allow(clippy::too_many_arguments)]
fn composer_footer_bar(
    shell: &AppShell,
    thread_key: &str,
    attachments: &[DraftAttachment],
    pending_approval: Option<&super::model::PendingApprovalRequest>,
    mode: PrimaryActionMode,
    turn_running: bool,
    connected: bool,
    p: &Palette,
    cx: &mut Context<AppShell>,
) -> Div {
    let at_att_limit = attachments.len() >= MAX_ATTACHMENTS;
    let question_flow = pending_approval.filter(|a| a.is_question_flow());

    let rm = shell.state.prefs.reduced_motion;
    // Left controls: Attach + Inline Review toggle
    let left_controls = div()
        .flex()
        .items_center()
        .gap(rem(4.0))
        .child(
            composer_control_chip(
                "composer-attach-btn",
                p,
                false,
                !connected || at_att_limit,
                "Attach files",
                rm,
            )
            .child(icon(Icon::Paperclip, rem(14.0), p.muted_foreground))
            .when(!attachments.is_empty(), |chip| {
                chip.child(
                    div()
                        .font_family(FONT_MONO)
                        .text_size(TypeScale::XS2)
                        .text_color(rgba(p.foreground))
                        .child(format!("{}/{MAX_ATTACHMENTS}", attachments.len())),
                )
            })
            .on_click(cx.listener(|this, _, window, cx| {
                this.trigger_attach_file(window, cx);
            })),
        )
        .child(
            composer_control_chip(
                "composer-review-btn",
                p,
                shell.composer.review.open,
                !connected || pending_approval.is_some(),
                "Inline code review",
                rm,
            )
            .child(icon(Icon::GitCompare, rem(13.0), p.muted_foreground))
            .child("Review")
            .on_click(cx.listener(|this, _, window, cx| {
                this.toggle_review_setup(window, cx);
            })),
        );

    // Right controls: Model+Effort + Permissions + Primary Action(s)
    let mut right_controls = div()
        .flex()
        .items_center()
        .gap(rem(4.0))
        .child(model_effort_trigger(shell, p, cx))
        .child(permissions_trigger(shell, p, cx));

    // Pending multi-question navigation (`Back` + `Next` / `Submit`)
    if let Some(req) = question_flow {
        let can_back = req.question_index > 0;
        let can_advance = req.can_advance_current();
        let is_last = req.is_last_question();
        let key_prev = thread_key.to_owned();
        let key_next = thread_key.to_owned();

        if can_back {
            right_controls = right_controls.child(
                button(
                    "question-prev-btn",
                    p,
                    ButtonVariant::Outline,
                    ButtonSize::Xs,
                    Some("Back"),
                    Some(Icon::ArrowLeft),
                    req.responding,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.step_pending_question(&key_prev, -1, cx);
                })),
            );
        }

        let q_mode_tag = usize::from(is_last);
        right_controls = right_controls.child(step_in(
            ("primary-q-mode", q_mode_tag),
            button(
                "question-next-submit-btn",
                p,
                ButtonVariant::Default,
                ButtonSize::XsPill,
                Some(if is_last { "Submit" } else { "Next" }),
                Some(if is_last {
                    Icon::Check
                } else {
                    Icon::ArrowRight
                }),
                req.responding || (!can_advance && !is_last),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                if is_last {
                    this.submit_pending_questions(&key_next, cx);
                } else {
                    this.step_pending_question(&key_next, 1, cx);
                }
            })),
            3.0,
            rm,
        ));
    } else {
        // When a turn is running AND user typed a follow-up, show both Stop and Steer.
        if turn_running && mode == PrimaryActionMode::Steer {
            right_controls = right_controls.child(step_in(
                "primary-stop-split",
                stop_circle_button(p, cx),
                3.0,
                rm,
            ));
        }

        right_controls = right_controls.child(primary_circle_button(mode, p, rm, cx));
    }

    div()
        .w_full()
        .px(rem(10.0))
        .pb(rem(8.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(rem(8.0))
        .child(left_controls)
        .child(right_controls)
}

/// Circular `32px` Stop button matching `ComposerPrimaryActions.tsx`.
fn stop_circle_button(p: &Palette, cx: &mut Context<AppShell>) -> AnyElement {
    let stop_bg = p.error_surface;
    let stop_hover = p.error;
    let focus_ring = p.focus_ring_inset();
    div()
        .id("composer-stop-btn")
        .role(gpui::Role::Button)
        .aria_label("Stop active turn")
        .size(rem(32.0))
        .rounded(Radius::FULL)
        .cursor_pointer()
        .focus_visible(move |s| s.shadow(focus_ring.clone()))
        .bg(rgba(stop_bg))
        .border_1()
        .border_color(rgba(p.error_border))
        .flex()
        .items_center()
        .justify_center()
        .hover(move |s| s.bg(rgba(stop_hover)))
        .on_click(cx.listener(|this, _, _, cx| {
            this.interrupt_active_turn(cx);
        }))
        .child(icon(Icon::Square, rem(12.0), p.error_foreground))
        .into_any_element()
}

/// Circular `32px` Send / Steer / Stop primary action button matching `ComposerPrimaryActions.tsx`.
fn primary_circle_button(
    mode: PrimaryActionMode,
    p: &Palette,
    reduced_motion: bool,
    cx: &mut Context<AppShell>,
) -> AnyElement {
    match mode {
        PrimaryActionMode::Stop => step_in(
            "primary-mode-stop",
            stop_circle_button(p, cx),
            3.0,
            reduced_motion,
        ),
        PrimaryActionMode::Steer => {
            let bg = p.primary;
            let hover = p.primary_hover;
            let focus_ring = p.focus_ring_inset();
            let btn = div()
                .id("composer-steer-btn")
                .role(gpui::Role::Button)
                .aria_label("Steer active turn")
                .h(rem(32.0))
                .px(rem(12.0))
                .rounded(Radius::FULL)
                .cursor_pointer()
                .focus_visible(move |s| s.shadow(focus_ring.clone()))
                .bg(rgba(bg))
                .shadow(p.filled_button_shadows(bg))
                .flex()
                .items_center()
                .justify_center()
                .gap(rem(5.0))
                .text_size(TypeScale::XS)
                .font_weight(TypeScale::WEIGHT_MEDIUM)
                .text_color(rgba(p.primary_foreground))
                .hover(move |s| s.bg(rgba(hover)))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.submit_composer(cx);
                }))
                .child(icon(Icon::CornerDownLeft, rem(13.0), p.primary_foreground))
                .child("Steer");
            step_in("primary-mode-steer", btn, 3.0, reduced_motion)
        }
        PrimaryActionMode::Send | PrimaryActionMode::SendDisabled => {
            let ready = mode == PrimaryActionMode::Send;
            let disabled_bg = rgba(p.muted);
            let ready_bg = rgba(p.primary);
            let fg = if ready {
                p.primary_foreground
            } else {
                p.muted_foreground
            };
            let hover = p.primary_hover;

            let focus_ring = p.focus_ring_inset();
            let mut btn = div()
                .id("composer-send-btn")
                .role(gpui::Role::Button)
                .aria_label("Send message")
                .size(rem(32.0))
                .rounded(Radius::FULL)
                .flex()
                .items_center()
                .justify_center()
                .child(icon(Icon::ArrowUp, rem(16.0), fg));

            if ready {
                btn = btn
                    .cursor_pointer()
                    .focus_visible(move |s| s.shadow(focus_ring.clone()))
                    .shadow(p.filled_button_shadows(p.primary))
                    .hover(move |s| s.bg(rgba(hover)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.submit_composer(cx);
                    }));
            }
            btn.with_spring(
                "composer-send-ready",
                spring_bool(Springs::SNAPPY, ready, reduced_motion),
                move |el, phase| {
                    el.bg(phase.interpolate_clamped(disabled_bg, ready_bg))
                        .opacity(phase.interpolate_clamped(0.64, 1.0))
                },
            )
            .into_any_element()
        }
        PrimaryActionMode::NextQuestion | PrimaryActionMode::SubmitAnswers => {
            div().into_any_element()
        }
    }
}
