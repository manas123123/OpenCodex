//! Panel tab close button ported from T3 Code.
//!
//! Reference: `pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`
//! - `apps/web/src/components/ui/panel-tab-close-button.tsx`

use gpui::{AnimationExt, Div, ElementId, Stateful, div, prelude::*, rgba};

use crate::frontend::{
    icons::{Icon, icon},
    motion::{Springs, spring_bool},
    theme::{Palette, Radius, rem},
};

/// Compact 16×16 button that shows a leading indicator at rest and crossfades to `X`
/// when hovered via `Springs::SNAPPY`.
pub(crate) fn panel_tab_close_button(
    id: impl Into<ElementId>,
    palette: &Palette,
    resting_icon: Icon,
    hovered: bool,
    aria_label: &'static str,
    reduced_motion: bool,
) -> Stateful<Div> {
    let id: ElementId = id.into();
    div()
        .id(id.clone())
        .role(gpui::Role::Button)
        .aria_label(aria_label)
        .relative()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .size(rem(16.0))
        .rounded(Radius::SM)
        .cursor_pointer()
        .hover(|s| s.bg(rgba(palette.muted)))
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(icon(resting_icon, rem(12.0), palette.muted_foreground))
                .with_spring(
                    (id.clone(), "rest"),
                    spring_bool(Springs::SNAPPY, !hovered, reduced_motion),
                    |el, phase| el.opacity(phase.interpolate_clamped(0.0, 1.0)),
                ),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(icon(Icon::X, rem(12.0), palette.foreground))
                .with_spring(
                    (id, "close"),
                    spring_bool(Springs::SNAPPY, hovered, reduced_motion),
                    |el, phase| el.opacity(phase.interpolate_clamped(0.0, 1.0)),
                ),
        )
}
