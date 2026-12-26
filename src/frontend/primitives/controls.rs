//! Toggle Switch and Checkbox primitives ported from T3 Code.
//!
//! Reference: `pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`
//! - `apps/web/src/components/ui/switch.tsx` (`150ms` thumb translate + `focus-visible:ring-2`)
//! - `apps/web/src/components/ui/checkbox.tsx` (`16px`, `4px` radius, focus ring)

use gpui::{AnimationExt, CursorStyle, Div, ElementId, Stateful, div, prelude::*, px, rgba};

use crate::frontend::{
    icons::{Icon, icon},
    motion::{Springs, spring_bool, spring_f32},
    theme::{Palette, Radius, rem, with_alpha},
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum SwitchSize {
    #[default]
    Default,
    Sm,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum SwitchState {
    #[default]
    Off,
    On,
    Mixed,
}

/// Binary or mixed toggle switch matching T3 Code desktop `sm:` proportions,
/// using a velocity-preserving spring for BOTH thumb slide and track color.
pub(crate) fn switch(
    id: impl Into<ElementId>,
    palette: &Palette,
    size: SwitchSize,
    state: SwitchState,
    label: &'static str,
    disabled: bool,
    reduced_motion: bool,
) -> Stateful<Div> {
    let id: ElementId = id.into();
    let thumb_px = match size {
        SwitchSize::Default => 16.0,
        SwitchSize::Sm => 14.0,
    };
    let track_h = thumb_px + 2.0;
    let track_w = thumb_px * 2.0 - 2.0;
    let knob = thumb_px - 2.0;
    let target_pos = match state {
        SwitchState::Off => 0.0,
        SwitchState::Mixed => 0.5,
        SwitchState::On => 1.0,
    };
    let off_color = rgba(palette.input);
    let on_color = rgba(palette.primary);
    let thumb_bg = if palette.is_dark && state == SwitchState::Off {
        palette.muted_foreground
    } else {
        palette.background
    };
    let travel = thumb_px - 4.0;
    let focus_ring = palette.focus_ring_inset();

    let thumb = div()
        .size(rem(knob))
        .rounded(Radius::FULL)
        .bg(rgba(thumb_bg))
        .when(state == SwitchState::Mixed, |d| d.opacity(0.7))
        .with_spring(
            (id.clone(), "thumb"),
            spring_f32(Springs::SNAPPY, target_pos, reduced_motion),
            move |el, pos| el.ml(rem(travel * pos.clamp(0.0, 1.0))),
        );

    let track_target = state == SwitchState::On;
    let base = div()
        .id(id.clone())
        .role(gpui::Role::Switch)
        .aria_label(label)
        .flex()
        .flex_shrink_0()
        .items_center()
        .h(rem(track_h))
        .w(rem(track_w))
        .p(px(2.0))
        .rounded(Radius::FULL)
        .when(disabled, |d| d.opacity(0.64).cursor(CursorStyle::Arrow))
        .when(!disabled, |d| {
            d.cursor_pointer()
                .focus_visible(move |s| s.shadow(focus_ring.clone()))
        })
        .child(thumb);

    div()
        .id(id.clone())
        .flex()
        .flex_shrink_0()
        .rounded(Radius::FULL)
        .child(base.with_spring(
            (id, "track"),
            spring_bool(Springs::SNAPPY, track_target, reduced_motion),
            move |el, phase| {
                let bg = phase.interpolate_clamped(off_color, on_color);
                el.bg(bg)
            },
        ))
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum CheckState {
    #[default]
    Unchecked,
    Checked,
    Indeterminate,
}

/// Visual-only checkbox indicator (`CheckboxMark` in T3 Code `checkbox.tsx`),
/// suitable inside a clickable row that owns the button semantics.
pub(crate) fn checkbox_mark(palette: &Palette, state: CheckState) -> Div {
    let checked = state == CheckState::Checked;
    let indeterminate = state == CheckState::Indeterminate;
    let bg = if checked {
        palette.primary
    } else if palette.is_dark {
        palette.input_surface
    } else {
        palette.background
    };
    let border = if checked {
        palette.primary
    } else {
        with_alpha(palette.foreground, 0x8C) // 55% foreground
    };
    let glyph_color = if checked {
        palette.primary_foreground
    } else {
        palette.foreground
    };

    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .size(rem(16.0))
        .rounded(Radius::SM)
        .border_1()
        .border_color(rgba(border))
        .bg(rgba(bg))
        .when(!checked, |d| d.shadow(palette.control_shadows()))
        .when(checked, |d| {
            d.child(icon(Icon::Check, rem(12.0), glyph_color))
        })
        .when(indeterminate, |d| {
            d.child(icon(Icon::Minus, rem(12.0), glyph_color))
        })
}

/// Interactive checkbox control matching T3 Code `checkbox.tsx` (`16px`, `4px` radius).
pub(crate) fn checkbox(
    id: impl Into<ElementId>,
    palette: &Palette,
    state: CheckState,
    label: &'static str,
    disabled: bool,
) -> Stateful<Div> {
    let focus_ring = palette.focus_ring_inset();
    div()
        .id(id)
        .role(gpui::Role::CheckBox)
        .aria_label(label)
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(Radius::SM)
        .when(disabled, |d| d.opacity(0.64).cursor(CursorStyle::Arrow))
        .when(!disabled, |d| {
            d.cursor_pointer()
                .focus_visible(move |s| s.shadow(focus_ring.clone()))
        })
        .child(checkbox_mark(palette, state))
}
