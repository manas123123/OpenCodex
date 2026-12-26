//! Shared Usage & Context views powering both:
//! - Right Panel `Usage` tab (`usage_compact_panel`)
//! - Full `ShellRoute::Usage` screen (`usage_full_view`)
//!
//! References (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/chat/ThreadDetailsUsage.tsx`

pub(crate) mod model;

use gpui::{AnimationExt, Context, Div, SharedString, Stateful, div, prelude::*, px, rgba};

use crate::frontend::{
    icons::{Icon, icon},
    motion::{Springs, spring_bg_layer, spring_f32},
    primitives::{BadgeSize, BadgeVariant, ButtonSize, ButtonVariant, badge, button},
    shell::AppShell,
    theme::{FONT_MONO, Palette, Radius, TypeScale, rem, with_alpha},
};

use model::{
    RateLimitGroup, ThreadTokenSnapshot, UsageTone, format_tokens, format_window_duration,
};

/// Compact Usage & Context view rendered inside the Right Panel `Usage` tab.
pub(crate) fn usage_compact_panel(
    shell: &AppShell,
    cx: &mut Context<AppShell>,
    p: &Palette,
) -> Div {
    let thread_tokens = shell
        .state
        .selected_thread
        .as_deref()
        .and_then(|id| shell.usage.per_thread_tokens.get(id));

    let rm = shell.state.prefs.reduced_motion;
    div()
        .flex()
        .flex_col()
        .gap(rem(12.0))
        .child(context_window_card("rp", thread_tokens, p, rm))
        .child(rate_limits_card("rp", shell, cx, p, rm))
        .child(account_summary_card(shell, cx, p))
}

/// Full-page Usage & Context screen rendered for `ShellRoute::Usage`.
pub(crate) fn usage_full_view(
    shell: &AppShell,
    cx: &mut Context<AppShell>,
    p: &Palette,
) -> Stateful<Div> {
    let thread_tokens = shell
        .state
        .selected_thread
        .as_deref()
        .and_then(|id| shell.usage.per_thread_tokens.get(id));
    let thread_title = shell
        .state
        .selected()
        .map(|t| t.title.clone())
        .unwrap_or_else(|| "No active thread".into());

    let rm = shell.state.prefs.reduced_motion;
    div()
        .id("usage-full-scroll")
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .bg(rgba(p.background))
        .px(rem(24.0))
        .py(rem(24.0))
        .child(
            div()
                .mx_auto()
                .w_full()
                .max_w(rem(760.0))
                .flex()
                .flex_col()
                .gap(rem(18.0))
                // Header row
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(rem(12.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(rem(3.0))
                                .child(
                                    div()
                                        .text_size(TypeScale::XL)
                                        .font_weight(TypeScale::WEIGHT_SEMIBOLD)
                                        .text_color(rgba(p.foreground))
                                        .child("Usage & Context"),
                                )
                                .child(
                                    div()
                                        .text_size(TypeScale::XS)
                                        .text_color(rgba(p.muted_foreground))
                                        .child(format!(
                                            "Active thread: {thread_title} · Updated {}",
                                            shell.usage.last_refreshed
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(rem(8.0))
                                .child(used_remaining_toggle(shell, cx, p))
                                .child(
                                    button(
                                        "usage-refresh-btn",
                                        p,
                                        ButtonVariant::Outline,
                                        ButtonSize::Xs,
                                        Some("Refresh"),
                                        Some(Icon::RefreshCw),
                                        false,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            this.refresh_usage_view(cx);
                                        },
                                    )),
                                ),
                        ),
                )
                .child(account_summary_card(shell, cx, p))
                .child(context_window_card("full", thread_tokens, p, rm))
                .child(rate_limits_card("full", shell, cx, p, rm)),
        )
}

fn surface_card(p: &Palette, child: Div) -> Div {
    div()
        .w_full()
        .rounded(Radius::XL)
        .border_1()
        .border_color(rgba(p.border))
        .bg(rgba(if p.is_dark {
            with_alpha(p.card, 0xCC)
        } else {
            p.card
        }))
        .p(rem(14.0))
        .flex()
        .flex_col()
        .gap(rem(10.0))
        .child(child)
}

fn tone_color(tone: UsageTone, p: &Palette) -> u32 {
    match tone {
        UsageTone::Normal => p.primary,
        UsageTone::Warning => p.warning,
        UsageTone::Error => p.error,
    }
}

fn tone_text_color(tone: UsageTone, p: &Palette) -> u32 {
    match tone {
        UsageTone::Normal => p.foreground,
        UsageTone::Warning => p.warning_foreground,
        UsageTone::Error => p.error_foreground,
    }
}

fn used_remaining_toggle(shell: &AppShell, cx: &mut Context<AppShell>, p: &Palette) -> Div {
    let rm = shell.state.prefs.reduced_motion;
    let show_used = shell.usage.show_used_percent;
    let track = with_alpha(p.input, if p.is_dark { 0x2E } else { 0x66 });
    let active_bg = if p.is_dark {
        with_alpha(p.foreground, 0x1A)
    } else {
        p.card
    };

    let focus_ring_used = p.focus_ring_inset();
    let focus_ring_left = p.focus_ring_inset();

    div()
        .p(px(2.0))
        .rounded(Radius::LG)
        .bg(rgba(track))
        .flex()
        .items_center()
        .gap(px(2.0))
        .child(
            div()
                .id("usage-mode-used")
                .role(gpui::Role::Button)
                .aria_label("Show percent used")
                .relative()
                .cursor_pointer()
                .focus_visible(move |s| s.shadow(focus_ring_used.clone()))
                .h(rem(22.0))
                .px(rem(8.0))
                .rounded(Radius::MD)
                .flex()
                .items_center()
                .text_size(TypeScale::XS2)
                .font_weight(if show_used {
                    TypeScale::WEIGHT_MEDIUM
                } else {
                    TypeScale::WEIGHT_NORMAL
                })
                .text_color(rgba(if show_used {
                    p.foreground
                } else {
                    p.muted_foreground
                }))
                .child(spring_bg_layer(
                    "usage-mode-used-bg",
                    Radius::MD,
                    show_used,
                    0x0000_0000,
                    active_bg,
                    rm,
                ))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.usage.show_used_percent = true;
                    cx.notify();
                }))
                .child("Used"),
        )
        .child(
            div()
                .id("usage-mode-left")
                .role(gpui::Role::Button)
                .aria_label("Show percent remaining")
                .relative()
                .cursor_pointer()
                .focus_visible(move |s| s.shadow(focus_ring_left.clone()))
                .h(rem(22.0))
                .px(rem(8.0))
                .rounded(Radius::MD)
                .flex()
                .items_center()
                .text_size(TypeScale::XS2)
                .font_weight(if !show_used {
                    TypeScale::WEIGHT_MEDIUM
                } else {
                    TypeScale::WEIGHT_NORMAL
                })
                .text_color(rgba(if !show_used {
                    p.foreground
                } else {
                    p.muted_foreground
                }))
                .child(spring_bg_layer(
                    "usage-mode-left-bg",
                    Radius::MD,
                    !show_used,
                    0x0000_0000,
                    active_bg,
                    rm,
                ))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.usage.show_used_percent = false;
                    cx.notify();
                }))
                .child("Left"),
        )
}

fn context_window_card(
    id_prefix: &str,
    tokens: Option<&ThreadTokenSnapshot>,
    p: &Palette,
    reduced_motion: bool,
) -> Div {
    let Some(snap) = tokens else {
        return surface_card(
            p,
            div()
                .flex()
                .flex_col()
                .gap(rem(4.0))
                .child(
                    div()
                        .text_size(TypeScale::XS)
                        .font_weight(TypeScale::WEIGHT_MEDIUM)
                        .text_color(rgba(p.foreground))
                        .child("Context window"),
                )
                .child(
                    div()
                        .text_size(TypeScale::XS)
                        .text_color(rgba(p.muted_foreground))
                        .child("No token telemetry reported for this thread yet."),
                ),
        );
    };

    let ratio = snap.context_ratio().unwrap_or(0.0);
    let pct = (ratio * 100.0).round() as u64;
    let bar_tone = if pct >= 90 {
        UsageTone::Error
    } else if pct >= 75 {
        UsageTone::Warning
    } else {
        UsageTone::Normal
    };

    let header_summary = match (snap.latest_request, snap.context_window) {
        (Some(used), Some(max)) => {
            format!("{} / {} ({pct}%)", format_tokens(used), format_tokens(max))
        }
        (Some(used), None) => format!("{} used", format_tokens(used)),
        (None, Some(max)) => format!("Limit {}", format_tokens(max)),
        (None, None) => "Unavailable".into(),
    };

    let mix_section = snap.token_mix().map(|mix| {
        let total = mix.sum.max(1) as f32;
        let segs: [(&str, u64, u32); 4] = [
            ("Input", mix.uncached_input, p.primary),
            ("Cached", mix.cached_input, p.info),
            ("Output", mix.direct_output, p.success),
            ("Reasoning", mix.reasoning_output, p.warning),
        ];

        let mut bar = div()
            .w_full()
            .h(rem(8.0))
            .rounded(Radius::FULL)
            .overflow_hidden()
            .bg(rgba(with_alpha(p.input, 0x44)))
            .flex()
            .flex_row();

        for (seg_idx, (_, val, color)) in segs.into_iter().enumerate() {
            if val > 0 {
                let target_frac = val as f32 / total;
                bar = bar.child(div().h_full().bg(rgba(color)).with_spring(
                    SharedString::from(format!("{id_prefix}-mix-{seg_idx}")),
                    spring_f32(Springs::METER, target_frac, reduced_motion),
                    |el, r| el.flex_basis(gpui::relative(r.max(0.0))),
                ));
            }
        }

        let mut legend = div().flex().flex_wrap().gap(rem(10.0)).pt(rem(4.0));
        for (label, val, color) in segs {
            legend = legend.child(
                div()
                    .flex()
                    .items_center()
                    .gap(rem(5.0))
                    .text_size(TypeScale::XS2)
                    .child(div().size(rem(7.0)).rounded(Radius::FULL).bg(rgba(color)))
                    .child(div().text_color(rgba(p.muted_foreground)).child(label))
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .text_color(rgba(p.foreground))
                            .child(format_tokens(val)),
                    ),
            );
        }

        div()
            .pt(rem(6.0))
            .flex()
            .flex_col()
            .gap(rem(6.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(TypeScale::XS2)
                    .child(
                        div()
                            .text_color(rgba(p.muted_foreground))
                            .child("Cumulative token mix"),
                    )
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .text_color(rgba(p.foreground))
                            .child(format!("{} total", format_tokens(mix.sum))),
                    ),
            )
            .child(bar)
            .child(legend)
    });

    surface_card(
        p,
        div()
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
                            .text_size(TypeScale::XS)
                            .font_weight(TypeScale::WEIGHT_MEDIUM)
                            .text_color(rgba(p.foreground))
                            .child("Context window"),
                    )
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .text_size(TypeScale::XS2)
                            .text_color(rgba(tone_text_color(bar_tone, p)))
                            .child(header_summary),
                    ),
            )
            // Context progress track
            .child(
                div()
                    .w_full()
                    .h(rem(6.0))
                    .rounded(Radius::FULL)
                    .overflow_hidden()
                    .bg(rgba(with_alpha(p.input, 0x44)))
                    .child(
                        div()
                            .h_full()
                            .rounded(Radius::FULL)
                            .bg(rgba(tone_color(bar_tone, p)))
                            .with_spring(
                                SharedString::from(format!("{id_prefix}-ctx-bar")),
                                spring_f32(Springs::METER, ratio, reduced_motion),
                                |el, r| el.w(gpui::relative(r.clamp(0.0, 1.0))),
                            ),
                    ),
            )
            .children(mix_section),
    )
}

fn rate_limits_card(
    id_prefix: &str,
    shell: &AppShell,
    _cx: &mut Context<AppShell>,
    p: &Palette,
    reduced_motion: bool,
) -> Div {
    if shell.usage.rate_limits.is_empty() {
        return surface_card(
            p,
            div()
                .flex()
                .flex_col()
                .gap(rem(4.0))
                .child(
                    div()
                        .text_size(TypeScale::XS)
                        .font_weight(TypeScale::WEIGHT_MEDIUM)
                        .text_color(rgba(p.foreground))
                        .child("Rate limits"),
                )
                .child(
                    div()
                        .text_size(TypeScale::XS)
                        .text_color(rgba(p.muted_foreground))
                        .child("No active rate-limit windows reported."),
                ),
        );
    }

    let show_used = shell.usage.show_used_percent;
    let mut groups_col = div().flex().flex_col().gap(rem(12.0));
    for (group_idx, group) in shell.usage.rate_limits.iter().enumerate() {
        groups_col = groups_col.child(rate_limit_group(
            id_prefix,
            group_idx,
            group,
            show_used,
            p,
            reduced_motion,
        ));
    }

    surface_card(
        p,
        div()
            .flex()
            .flex_col()
            .gap(rem(10.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(TypeScale::XS)
                            .font_weight(TypeScale::WEIGHT_MEDIUM)
                            .text_color(rgba(p.foreground))
                            .child("Rate limits"),
                    )
                    .child(
                        div()
                            .text_size(TypeScale::XS3)
                            .text_color(rgba(p.muted_foreground))
                            .child(if show_used { "% used" } else { "% remaining" }),
                    ),
            )
            .child(groups_col),
    )
}

fn rate_limit_group(
    id_prefix: &str,
    group_idx: usize,
    group: &RateLimitGroup,
    show_used: bool,
    p: &Palette,
    reduced_motion: bool,
) -> Div {
    let mut col = div().flex().flex_col().gap(rem(8.0)).child(
        div()
            .text_size(TypeScale::XS2)
            .font_weight(TypeScale::WEIGHT_MEDIUM)
            .text_color(rgba(p.muted_foreground))
            .child(group.name.clone()),
    );

    for (win_idx, window) in group.windows.iter().enumerate() {
        let tone = window.tone();
        let pct_shown = window.displayed_percent(show_used).round() as u64;
        let fill_ratio = (window.used_percent / 100.0).clamp(0.0, 1.0) as f32;
        let duration_label = if window.label.is_empty() {
            format_window_duration(window.duration_minutes)
        } else {
            window.label.clone()
        };

        col = col.child(
            div()
                .flex()
                .flex_col()
                .gap(rem(4.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(rem(8.0))
                        .text_size(TypeScale::XS)
                        .child(div().text_color(rgba(p.foreground)).child(duration_label))
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .text_size(TypeScale::XS2)
                                .text_color(rgba(tone_text_color(tone, p)))
                                .child(format!("{pct_shown}%")),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .h(rem(5.0))
                        .rounded(Radius::FULL)
                        .overflow_hidden()
                        .bg(rgba(with_alpha(p.input, 0x44)))
                        .child(
                            div()
                                .h_full()
                                .rounded(Radius::FULL)
                                .bg(rgba(tone_color(tone, p)))
                                .with_spring(
                                    SharedString::from(format!(
                                        "{id_prefix}-rl-{group_idx}-{win_idx}"
                                    )),
                                    spring_f32(Springs::METER, fill_ratio, reduced_motion),
                                    |el, r| el.w(gpui::relative(r.clamp(0.0, 1.0))),
                                ),
                        ),
                )
                .child(
                    div()
                        .text_size(TypeScale::XS3)
                        .text_color(rgba(p.muted_foreground))
                        .child(window.reset_label.clone()),
                ),
        );
    }

    col
}

fn account_summary_card(shell: &AppShell, _cx: &mut Context<AppShell>, p: &Palette) -> Div {
    let account = shell
        .usage
        .account_label
        .as_deref()
        .unwrap_or("Not connected");
    let plan = shell.usage.plan_label.clone();
    let total_str = shell
        .usage
        .account_tokens
        .map(format_tokens)
        .unwrap_or_else(|| "—".into());

    surface_card(
        p,
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(rem(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(rem(10.0))
                    .min_w_0()
                    .child(
                        div()
                            .size(rem(32.0))
                            .rounded(Radius::LG)
                            .bg(rgba(p.secondary))
                            .border_1()
                            .border_color(rgba(p.border))
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .justify_center()
                            .child(icon(Icon::Gauge, rem(15.0), p.foreground)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(rem(6.0))
                                    .text_size(TypeScale::XS)
                                    .font_weight(TypeScale::WEIGHT_MEDIUM)
                                    .text_color(rgba(p.foreground))
                                    .child(account.to_owned())
                                    .when_some(plan, |r, plan_text| {
                                        r.child(badge(
                                            p,
                                            BadgeVariant::Secondary,
                                            BadgeSize::Sm,
                                            plan_text,
                                            None,
                                        ))
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(TypeScale::XS2)
                                    .text_color(rgba(p.muted_foreground))
                                    .child("Account telemetry (account/read)"),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_end()
                    .flex_shrink_0()
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .text_size(TypeScale::SM)
                            .font_weight(TypeScale::WEIGHT_SEMIBOLD)
                            .text_color(rgba(p.foreground))
                            .child(total_str),
                    )
                    .child(
                        div()
                            .text_size(TypeScale::XS3)
                            .text_color(rgba(p.muted_foreground))
                            .child("tokens"),
                    ),
            ),
    )
}
