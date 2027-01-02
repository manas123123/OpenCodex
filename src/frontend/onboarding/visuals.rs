//! Lightweight native GPUI visualizations for Authentication & Onboarding.
//!
//! Honors `reduced_motion`, pauses pulsing when unfocused/hidden, and unmounts
//! completely once the user enters `OnboardingStep::Ready`.

use gpui::{AnimationExt, Div, div, prelude::*, px, rgba};

use crate::frontend::{
    icons::{Icon, brand_mark, icon},
    motion::{Springs, spring_bool, status_pulse_transformation},
    theme::{FONT_MONO, Palette, Radius, TypeScale, rem, with_alpha},
};

use super::model::{OnboardingState, OnboardingStep};

/// Centered brand emblem with a lightweight state-aware readiness ring.
pub(super) fn readiness_emblem(
    step: &OnboardingStep,
    p: &Palette,
    reduced_motion: bool,
    window_visible: bool,
) -> Div {
    let ring_color = if step.is_error() {
        p.error
    } else if step.is_setup() {
        p.success
    } else {
        p.primary
    };
    let pulse_active = step.is_waiting() && !reduced_motion && window_visible;

    let ring_layer = if pulse_active {
        div()
            .absolute()
            .inset_0()
            .rounded_full()
            .border_1()
            .border_color(rgba(with_alpha(ring_color, 0x66)))
            .bg(rgba(with_alpha(ring_color, 0x10)))
            .child(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        icon(Icon::LoaderCircle, rem(72.0), with_alpha(ring_color, 0x38))
                            .with_timed_transformation(status_pulse_transformation()),
                    ),
            )
            .into_any_element()
    } else {
        div()
            .absolute()
            .inset_0()
            .rounded_full()
            .border_1()
            .border_color(rgba(with_alpha(
                ring_color,
                if step.is_error() { 0x66 } else { 0x44 },
            )))
            .bg(rgba(with_alpha(ring_color, 0x10)))
            .into_any_element()
    };

    div()
        .relative()
        .size(rem(76.0))
        .flex()
        .items_center()
        .justify_center()
        .child(ring_layer)
        .child(
            div()
                .size(rem(48.0))
                .rounded_full()
                .bg(rgba(p.card))
                .border_1()
                .border_color(rgba(p.border))
                .flex()
                .items_center()
                .justify_center()
                .child(brand_mark(24.0, p)),
        )
}

/// Compact 3-node horizontal progression track (`Connect` → `Account` → `Workspace`).
pub(super) fn step_progress_track(step: &OnboardingStep, p: &Palette, reduced_motion: bool) -> Div {
    let stage = step.stage_index();
    let labels = ["Connect", "Account", "Workspace"];

    let mut row = div().flex().items_center().gap(rem(6.0));
    for (idx, label) in labels.iter().enumerate() {
        let reached = idx <= stage;
        let active = idx == stage;
        let dot_color = if active && step.is_error() {
            p.error
        } else if reached {
            p.primary
        } else {
            p.muted_foreground
        };
        let label_color = if active {
            p.foreground
        } else {
            p.muted_foreground
        };

        row = row.child(
            div()
                .flex()
                .items_center()
                .gap(rem(6.0))
                .child(
                    div()
                        .size(px(7.0))
                        .rounded_full()
                        .bg(rgba(dot_color))
                        .with_spring(
                            ("onboard-step-dot", idx),
                            spring_bool(Springs::SNAPPY, reached, reduced_motion),
                            |el, phase| el.opacity(phase.interpolate_clamped(0.35, 1.0)),
                        ),
                )
                .child(
                    div()
                        .text_size(TypeScale::XS)
                        .font_weight(if active {
                            TypeScale::WEIGHT_MEDIUM
                        } else {
                            TypeScale::WEIGHT_NORMAL
                        })
                        .text_color(rgba(label_color))
                        .child(*label),
                ),
        );

        if idx + 1 < labels.len() {
            let line_filled = idx < stage;
            row = row.child(
                div()
                    .w(rem(24.0))
                    .h(px(1.5))
                    .rounded_full()
                    .bg(rgba(if line_filled { p.primary } else { p.border })),
            );
        }
    }

    row
}

/// Compact 3-row live verification pipeline shown during `Checking` and `AuthInProgress`.
pub(super) fn verification_pipeline(state: &OnboardingState, p: &Palette) -> Div {
    let cli_ok = state.cli_connected;
    let cli_err = matches!(state.step, OnboardingStep::CliUnavailable { .. });
    let account_ok = state.account_checked;
    let account_wait = matches!(state.step, OnboardingStep::AuthInProgress { .. });

    let row = |label: &'static str, status: &'static str, color: u32, ic: Icon| {
        div()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .gap(rem(12.0))
            .py(rem(7.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(rem(8.0))
                    .child(icon(ic, rem(14.0), color))
                    .child(
                        div()
                            .text_size(TypeScale::SM)
                            .text_color(rgba(p.foreground))
                            .child(label),
                    ),
            )
            .child(
                div()
                    .font_family(FONT_MONO)
                    .text_size(TypeScale::XS)
                    .text_color(rgba(color))
                    .child(status),
            )
    };

    let cli_row = if cli_ok {
        row("Codex CLI", "ready", p.success, Icon::CircleCheck)
    } else if cli_err {
        row("Codex CLI", "unavailable", p.error, Icon::CircleAlert)
    } else {
        row(
            "Codex CLI",
            "checking",
            p.muted_foreground,
            Icon::LoaderCircle,
        )
    };

    let server_row = if cli_ok {
        row("App Server", "connected", p.success, Icon::CircleCheck)
    } else if cli_err {
        row("App Server", "offline", p.error, Icon::CircleAlert)
    } else {
        row(
            "App Server",
            "starting",
            p.muted_foreground,
            Icon::LoaderCircle,
        )
    };

    let account_row = if account_ok {
        row("Account", "verified", p.success, Icon::CircleCheck)
    } else if account_wait {
        row("Account", "waiting", p.primary, Icon::LoaderCircle)
    } else if cli_err {
        row("Account", "blocked", p.muted_foreground, Icon::Info)
    } else {
        row(
            "Account",
            "checking",
            p.muted_foreground,
            Icon::LoaderCircle,
        )
    };

    div()
        .w_full()
        .px(rem(14.0))
        .py(rem(6.0))
        .rounded(Radius::LG)
        .bg(rgba(p.card))
        .border_1()
        .border_color(rgba(p.border))
        .flex()
        .flex_col()
        .child(cli_row)
        .child(div().h(px(1.0)).w_full().bg(rgba(p.border)))
        .child(server_row)
        .child(div().h(px(1.0)).w_full().bg(rgba(p.border)))
        .child(account_row)
}
