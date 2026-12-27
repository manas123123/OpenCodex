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

mod approvals;
mod plan_review;

pub(crate) use approvals::pending_approval_banner;
pub(crate) use plan_review::{active_plan_banner, review_setup_banner};

use gpui::{AnyElement, Context, Div, div, prelude::*, px, rgba};

use crate::frontend::{
    icons::{Icon, icon},
    primitives::{ButtonSize, ButtonVariant, animated_overlay, icon_button},
    shell::AppShell,
    theme::{Palette, Radius, TypeScale, rem},
};

use super::model::{BannerTone, ThreadErrorAlert};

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
pub(super) fn attached_drawer_shell(border_tint: u32, surface_tint: u32, body: Div) -> Div {
    div()
        .mx(rem(10.0))
        .rounded_t(rem(14.0))
        .border_1()
        .border_b_0()
        .border_color(rgba(border_tint))
        .bg(rgba(surface_tint))
        .child(body)
}
