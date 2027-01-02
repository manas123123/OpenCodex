//! `ProposedPlanCard` rendered inside the conversation transcript.
//!
//! Reference (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/chat/ProposedPlanCard.tsx`

use gpui::{Context, Div, SharedString, div, linear_color_stop, linear_gradient, prelude::*, rgba};

use crate::frontend::{
    icons::{Icon, icon},
    motion::animated_chevron,
    primitives::{BadgeSize, BadgeVariant, ButtonSize, ButtonVariant, badge, button},
    shell::AppShell,
    theme::{Palette, Radius, TypeScale, rem, with_alpha},
    transcript::markdown,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PlanDecision {
    Pending,
    Approved,
    Dismissed,
}

/// Renders T3 Code's `ProposedPlanCard`: `rounded-2xl border border-border/80 bg-card/70 p-4`,
/// `Plan` badge, title, copy action, collapsible Markdown body, and Implement/Dismiss actions.
pub(crate) fn proposed_plan_card(
    id: &str,
    title: &str,
    body_markdown: &str,
    decision: PlanDecision,
    shell: &AppShell,
    p: &Palette,
    cx: &mut Context<AppShell>,
) -> Div {
    let can_collapse = body_markdown.len() > 520 || body_markdown.lines().count() > 12;
    let expand_key = format!("plan-expand:{id}");
    let expanded = !can_collapse || shell.transcript_view.expanded_ids.contains(&expand_key);
    let copied_key = format!("plan-copy:{id}");
    let is_copied = shell.transcript_view.copied_id.as_deref() == Some(copied_key.as_str());

    let copy_body = body_markdown.to_owned();
    let copy_id = copied_key.clone();
    let plan_id_approve = id.to_owned();
    let plan_id_dismiss = id.to_owned();

    let plan_cache_key = format!("plan:{id}");
    let blocks = shell
        .markdown_cache
        .parse_cached(&plan_cache_key, body_markdown, false);
    let rendered_md = markdown::render_markdown(&plan_cache_key, &blocks, p, shell, cx);

    let card_bg = if p.is_dark {
        with_alpha(p.card, 0xD8)
    } else {
        p.card
    };
    let fade_clear = with_alpha(p.card, 0x00);

    div()
        .my(rem(10.0))
        .p(rem(16.0))
        .rounded(Radius::X2L)
        .bg(rgba(card_bg))
        .border_1()
        .border_color(rgba(p.border))
        .flex()
        .flex_col()
        .gap(rem(12.0))
        // Header row: Plan badge + title + Copy / decision status
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(rem(10.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(rem(8.0))
                        .min_w_0()
                        .child(badge(
                            p,
                            BadgeVariant::Secondary,
                            BadgeSize::Sm,
                            "Plan",
                            None,
                        ))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(TypeScale::SM)
                                .font_weight(TypeScale::WEIGHT_MEDIUM)
                                .text_color(rgba(p.foreground))
                                .child(title.to_owned()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(rem(6.0))
                        .flex_shrink_0()
                        .when(decision == PlanDecision::Approved, |r| {
                            r.child(badge(
                                p,
                                BadgeVariant::Success,
                                BadgeSize::Sm,
                                "Implementing",
                                None,
                            ))
                        })
                        .when(decision == PlanDecision::Dismissed, |r| {
                            r.child(badge(
                                p,
                                BadgeVariant::Outline,
                                BadgeSize::Sm,
                                "Dismissed",
                                None,
                            ))
                        })
                        .child(
                            button(
                                SharedString::from(format!("copy-plan:{id}")),
                                p,
                                ButtonVariant::Outline,
                                ButtonSize::Xs,
                                Some(if is_copied { "Copied" } else { "Copy plan" }),
                                Some(if is_copied { Icon::Check } else { Icon::Copy }),
                                false,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.copy_text_with_feedback(
                                        copy_id.clone(),
                                        copy_body.clone(),
                                        cx,
                                    );
                                },
                            )),
                        ),
                ),
        )
        // Markdown plan content (collapsible when long)
        .child(
            div()
                .relative()
                .when(!expanded, |d| d.max_h(rem(220.0)).overflow_hidden())
                .child(rendered_md)
                .when(!expanded, |d| {
                    d.child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .h(rem(64.0))
                            .bg(linear_gradient(
                                180.0,
                                linear_color_stop(rgba(fade_clear), 0.0),
                                linear_color_stop(rgba(p.card), 1.0),
                            )),
                    )
                }),
        )
        // Expand/collapse button + Implement/Dismiss footer actions
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(rem(8.0))
                .child(div().when(can_collapse, |slot| {
                    let toggle_key = expand_key.clone();
                    let rm = shell.state.prefs.reduced_motion;
                    slot.child(
                        button(
                            SharedString::from(format!("toggle-plan:{id}")),
                            p,
                            ButtonVariant::Outline,
                            ButtonSize::Xs,
                            Some(if expanded {
                                "Collapse plan"
                            } else {
                                "Expand plan"
                            }),
                            None,
                            false,
                        )
                        .child(animated_chevron(
                            SharedString::from(format!("plan-chev:{id}")),
                            icon(Icon::ChevronDown, rem(13.0), p.foreground),
                            expanded,
                            rm,
                        ))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.transcript_view.toggle_expanded(&toggle_key);
                            cx.notify();
                        })),
                    )
                }))
                .when(decision == PlanDecision::Pending, |footer| {
                    footer.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(rem(6.0))
                            .child(
                                button(
                                    SharedString::from(format!("dismiss-plan:{id}")),
                                    p,
                                    ButtonVariant::Outline,
                                    ButtonSize::Xs,
                                    Some("Dismiss"),
                                    None,
                                    false,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.resolve_proposed_plan(
                                            &plan_id_dismiss,
                                            PlanDecision::Dismissed,
                                            cx,
                                        );
                                    },
                                )),
                            )
                            .child(
                                button(
                                    SharedString::from(format!("implement-plan:{id}")),
                                    p,
                                    ButtonVariant::Default,
                                    ButtonSize::Xs,
                                    Some("Implement plan"),
                                    Some(Icon::Check),
                                    false,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.resolve_proposed_plan(
                                            &plan_id_approve,
                                            PlanDecision::Approved,
                                            cx,
                                        );
                                    },
                                )),
                            ),
                    )
                }),
        )
}
