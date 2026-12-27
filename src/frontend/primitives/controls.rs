//! Toggle Switch and Checkbox primitives ported from T3 Code.
//!
//! Reference: `pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`
//! - `apps/web/src/components/ui/switch.tsx` (`150ms` thumb translate + `focus-visible:ring-2`)
//! - `apps/web/src/components/ui/checkbox.tsx` (`16px`, `4px` radius, focus ring)

use gpui::{
    AnimationExt, AnyElement, CursorStyle, Div, ElementId, Stateful, div, prelude::*, px, rgba,
};

use crate::frontend::{
    icons::{Icon, icon},
    motion::{Springs, animated_swap, spring_bool, spring_f32},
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
/// Animates fill and border via `Springs::SNAPPY` and swaps glyphs cleanly.
pub(crate) fn checkbox_mark(
    id: impl Into<ElementId>,
    palette: &Palette,
    state: CheckState,
    reduced_motion: bool,
) -> AnyElement {
    let id: ElementId = id.into();
    let checked = state == CheckState::Checked;
    let indeterminate = state == CheckState::Indeterminate;
    let active = checked || indeterminate;
    let off_bg = rgba(if palette.is_dark {
        palette.input_surface
    } else {
        palette.background
    });
    let on_bg = rgba(palette.primary);
    let off_border = rgba(with_alpha(palette.foreground, 0x8C)); // 55% foreground
    let on_border = rgba(palette.primary);
    let glyph_color = palette.primary_foreground;

    let glyph: Option<AnyElement> = if checked {
        Some(animated_swap(
            (id.clone(), "glyph-check"),
            icon(Icon::Check, rem(12.0), glyph_color),
            reduced_motion,
        ))
    } else if indeterminate {
        Some(animated_swap(
            (id.clone(), "glyph-ind"),
            icon(Icon::Minus, rem(12.0), glyph_color),
            reduced_motion,
        ))
    } else {
        None
    };

    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .size(rem(16.0))
        .rounded(Radius::SM)
        .border_1()
        .when(!active, |d| d.shadow(palette.control_shadows()))
        .children(glyph)
        .with_spring(
            (id, "mark"),
            spring_bool(Springs::SNAPPY, active, reduced_motion),
            move |el, phase| {
                el.bg(phase.interpolate_clamped(off_bg, on_bg))
                    .border_color(phase.interpolate_clamped(off_border, on_border))
            },
        )
        .into_any_element()
}

/// Interactive checkbox control matching T3 Code `checkbox.tsx` (`16px`, `4px` radius).
pub(crate) fn checkbox(
    id: impl Into<ElementId>,
    palette: &Palette,
    state: CheckState,
    label: &'static str,
    disabled: bool,
    reduced_motion: bool,
) -> Stateful<Div> {
    let id: ElementId = id.into();
    let focus_ring = palette.focus_ring_inset();
    div()
        .id(id.clone())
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
        .child(checkbox_mark((id, "inner"), palette, state, reduced_motion))
}
