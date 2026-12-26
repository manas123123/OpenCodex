//! Toggle Switch and Checkbox primitives ported from T3 Code.
//!
//! Reference: `pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`
//! - `apps/web/src/components/ui/switch.tsx` (`150ms` thumb translate + `focus-visible:ring-2`)
//! - `apps/web/src/components/ui/checkbox.tsx` (`16px`, `4px` radius, focus ring)

use gpui::{AnimationExt, CursorStyle, Div, ElementId, Stateful, div, prelude::*, px, rgba};

use crate::frontend::{
    icons::{Icon, icon},
    motion::fast_animation,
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
/// with `150ms ease-out` thumb slide animation (honoring `reduced_motion`).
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
    let track_bg = match state {
        SwitchState::On => palette.primary,
        SwitchState::Off | SwitchState::Mixed => palette.input,
    };
    let thumb_bg = if palette.is_dark && state == SwitchState::Off {
        palette.muted_foreground
    } else {
        palette.background
    };
    let travel = thumb_px - 4.0;
    let (start_x, end_x) = match state {
        SwitchState::Off => (travel, 0.0),
        SwitchState::Mixed => (0.0, travel * 0.5),
        SwitchState::On => (0.0, travel),
    };
    let focus_ring = palette.focus_ring_inset();

    let thumb_base = div()
        .size(rem(knob))
        .rounded(Radius::FULL)
        .bg(rgba(thumb_bg))
        .when(state == SwitchState::Mixed, |d| d.opacity(0.7));

    let thumb = if reduced_motion {
        thumb_base.ml(rem(end_x)).into_any_element()
    } else {
        // Key by state variant so toggling starts the 150ms ease-out slide.
        let state_tag = match state {
            SwitchState::Off => "off",
            SwitchState::On => "on",
            SwitchState::Mixed => "mixed",
        };
        thumb_base
            .with_animation(
                (id.clone(), state_tag),
                fast_animation(),
                move |el, delta| {
                    let x = start_x + (end_x - start_x) * delta;
                    el.ml(rem(x))
                },
            )
            .into_any_element()
    };

    div()
        .id(id)
        .role(gpui::Role::Switch)
        .aria_label(label)
        .flex()
        .flex_shrink_0()
        .items_center()
        .h(rem(track_h))
        .w(rem(track_w))
        .p(px(2.0))
        .rounded(Radius::FULL)
        .bg(rgba(track_bg))
        .when(disabled, |d| d.opacity(0.64).cursor(CursorStyle::Arrow))
        .when(!disabled, |d| {
            d.cursor_pointer()
                .focus_visible(move |s| s.shadow(focus_ring.clone()))
        })
        .child(thumb)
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
