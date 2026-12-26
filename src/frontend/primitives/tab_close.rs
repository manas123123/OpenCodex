//! Panel tab close button ported from T3 Code.
//!
//! Reference: `pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`
//! - `apps/web/src/components/ui/panel-tab-close-button.tsx`

use gpui::{Div, ElementId, Stateful, div, prelude::*, rgba};

use crate::frontend::{
    icons::{Icon, icon},
    theme::{Palette, Radius, rem},
};

/// Compact 16×16 button that shows a leading indicator at rest and swaps to `X`
/// when hovered.
pub(crate) fn panel_tab_close_button(
    id: impl Into<ElementId>,
    palette: &Palette,
    resting_icon: Icon,
    hovered: bool,
    aria_label: &'static str,
) -> Stateful<Div> {
    let fg = if hovered {
        palette.foreground
    } else {
        palette.muted_foreground
    };
    div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(aria_label)
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .size(rem(16.0))
        .rounded(Radius::SM)
        .cursor_pointer()
        .hover(|s| s.bg(rgba(palette.muted)))
        .child(icon(
            if hovered { Icon::X } else { resting_icon },
            rem(12.0),
            fg,
        ))
}
