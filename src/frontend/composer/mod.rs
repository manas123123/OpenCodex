//! M4 Native GPUI Composer module.
//!
//! Faithfully ports T3 Code's composer experience (`pingdotgg/t3code` commit
//! `ac5b1a90c1f54f702863aa65dd91047645248774`) scoped strictly to approved
//! Codex CLI `0.172.0` capabilities:
//! - Multi-line native prompt editor (`editor.rs`)
//! - `ComposerSurface`, `ComposerAttachmentStrip`, `ComposerControlsBar`,
//!   `ComposerPrimaryActions`, and blank-thread `DraftHero` (`surface.rs`)
//! - Unified Model + `EffortGlyph` rising-bar picker & Permissions segmented
//!   radio popover (`pickers.rs`)
//! - Attached top `ComposerBanner` dock: Command/File/Permissions approvals,
//!   multi-question Tool User-Input & MCP primitive forms, Inline Review setup,
//!   Active Plan progress, and `ThreadErrorBanner` (`banners.rs`)
//! - `ProposedPlanCard` for transcript plan review (`plan_card.rs`)

pub(crate) mod banners;
pub(crate) mod editor;
pub(crate) mod model;
pub(crate) mod pickers;
pub(crate) mod plan_card;
pub(crate) mod surface;

pub(crate) use surface::{composer_dock, draft_hero};

use gpui::{AnyElement, Context, div, prelude::*, px};

use crate::frontend::{
    icons::Icon,
    primitives::{ButtonSize, ButtonVariant, animated_overlay, button, popover_surface},
    shell::AppShell,
    theme::{Palette, rem},
};

use model::{ComposerPopover, ComposerState};

/// Root-level floating composer popovers rendered above the dismiss backdrop.
pub(crate) fn composer_popovers(
    shell: &AppShell,
    p: &Palette,
    cx: &mut Context<AppShell>,
) -> Option<AnyElement> {
    let pop = shell.composer.active_popover?;
    let content = match pop {
        ComposerPopover::ModelEffort => pickers::model_effort_popover(shell, p, cx)?,
        ComposerPopover::Permissions => pickers::permissions_popover(shell, p, cx)?,
        ComposerPopover::ApprovalMore => {
            let key = ComposerState::draft_key(shell.state.selected_thread.as_deref());
            let req = shell.composer.approvals.get(&key)?;
            let rm = shell.state.prefs.reduced_motion;
            let key_session = key.clone();
            let key_cancel = key.clone();
            let mut menu = popover_surface(p)
                .id("approval-more-menu")
                .occlude()
                .w(rem(216.0))
                .p(rem(4.0))
                .gap(px(2.0));
            if req.allow_session_option {
                menu = menu.child(
                    button(
                        "approval-session",
                        p,
                        ButtonVariant::Ghost,
                        ButtonSize::Xs,
                        Some("Always allow this session"),
                        Some(Icon::Shield),
                        false,
                    )
                    .w_full()
                    .justify_start()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.respond_to_approval(&key_session, "acceptForSession", cx);
                    })),
                );
            }
            menu = menu.child(
                button(
                    "approval-cancel",
                    p,
                    ButtonVariant::GhostDestructive,
                    ButtonSize::Xs,
                    Some("Cancel turn"),
                    Some(Icon::X),
                    false,
                )
                .w_full()
                .justify_start()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.respond_to_approval(&key_cancel, "cancel", cx);
                })),
            );
            animated_overlay("anim-approval-more", menu, rm)
        }
    };

    let bottom_offset = match pop {
        ComposerPopover::ApprovalMore => rem(176.0),
        ComposerPopover::ModelEffort | ComposerPopover::Permissions => rem(66.0),
    };

    Some(
        div()
            .absolute()
            .bottom(bottom_offset)
            .right(rem(32.0))
            .child(content)
            .into_any_element(),
    )
}
