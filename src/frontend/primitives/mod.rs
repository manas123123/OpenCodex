//! Reusable native GPUI primitives faithfully ported from T3 Code.
//!
//! Reference: `pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`
//! under `apps/web/src/components/ui/`.

pub(crate) mod badge;
pub(crate) mod button;
pub(crate) mod controls;
pub(crate) mod kbd;
pub(crate) mod separator;
pub(crate) mod status;
pub(crate) mod surface;
pub(crate) mod tab_close;

pub(crate) use badge::{BadgeSize, BadgeVariant, badge};
pub(crate) use button::{
    ButtonSize, ButtonVariant, InlineButtonTone, button, icon_button, inline_button,
};
pub(crate) use controls::{CheckState, SwitchSize, SwitchState, checkbox, switch};
pub(crate) use kbd::{KbdVariant, kbd, kbd_group};
pub(crate) use separator::{Orientation, separator};
pub(crate) use status::{SkeletonShape, SpinnerSize, skeleton, spinner, status_dot};
#[allow(unused_imports)]
pub(crate) use surface::animated_dialog;
pub(crate) use surface::{
    AlertVariant, EmptySize, InputSize, InputState, SectionTone, alert, animated_overlay, card,
    collapsible_content, collapsible_section_header, dialog_surface, empty_state, input_frame,
    popover_surface, tooltip_surface,
};
pub(crate) use tab_close::panel_tab_close_button;
