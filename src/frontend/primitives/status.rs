//! Loading and presence indicators ported from T3 Code.
//!
//! Reference: `pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`
//! - `apps/web/src/components/ui/spinner.tsx`
//! - `apps/web/src/components/ui/skeleton.tsx`
//! - `apps/web/src/index.css` (`@keyframes skeleton`, `@keyframes status-pulse`)

use std::f32::consts::TAU;

use gpui::{
    AnimationExt, ElementId, Rems, Stateful, Transformation, div, prelude::*, radians, rgba,
};

use crate::frontend::{
    icons::{Icon, icon},
    motion::{
        skeleton_animation, skeleton_opacity, spinner_animation, status_pulse_animation,
        status_pulse_opacity,
    },
    theme::{Palette, Radius, rem, with_alpha},
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[allow(dead_code)]
pub(crate) enum SpinnerSize {
    Xs,
    Sm,
    #[default]
    Md,
    Lg,
}

impl SpinnerSize {
    const fn rems(self) -> Rems {
        match self {
            Self::Xs => rem(12.0),
            Self::Sm => rem(14.0),
            Self::Md => rem(16.0),
            Self::Lg => rem(20.0),
        }
    }
}

pub(crate) fn spinner(
    id: impl Into<ElementId>,
    size: SpinnerSize,
    color: u32,
    reduced_motion: bool,
) -> Stateful<gpui::Div> {
    let id: ElementId = id.into();
    let glyph = icon(Icon::LoaderCircle, size.rems(), color);
    let inner = if reduced_motion {
        glyph.into_any_element()
    } else {
        glyph
            .with_animation(id.clone(), spinner_animation(), |svg, delta| {
                svg.with_transformation(Transformation::rotate(radians(delta * TAU)))
            })
            .into_any_element()
    };
    div()
        .id(id)
        .role(gpui::Role::ProgressIndicator)
        .aria_label("Loading")
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .size(size.rems())
        .child(inner)
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum SkeletonShape {
    #[default]
    Block,
    Card,
    Pill,
}

pub(crate) fn skeleton(
    id: impl Into<ElementId>,
    palette: &Palette,
    shape: SkeletonShape,
    width: Rems,
    height: Rems,
    reduced_motion: bool,
) -> impl IntoElement {
    let fill = with_alpha(palette.muted_foreground, 0x26); // 15% muted-foreground
    let base = div()
        .w(width)
        .h(height)
        .flex_shrink_0()
        .bg(rgba(fill))
        .map(|d| match shape {
            SkeletonShape::Block => d.rounded(Radius::SM),
            SkeletonShape::Card => d.rounded(Radius::LG),
            SkeletonShape::Pill => d.rounded(Radius::FULL),
        });

    if reduced_motion {
        base.into_any_element()
    } else {
        base.with_animation(id, skeleton_animation(), |el, delta| {
            el.opacity(skeleton_opacity(delta))
        })
        .into_any_element()
    }
}

/// Small semantic dot with optional duty-cycled pulse (e.g. active turn indicator).
pub(crate) fn status_dot(
    id: impl Into<ElementId>,
    color: u32,
    size_px: f32,
    pulse: bool,
    reduced_motion: bool,
) -> impl IntoElement {
    let dot = div()
        .size(rem(size_px))
        .flex_shrink_0()
        .rounded(Radius::FULL)
        .bg(rgba(color));

    if pulse && !reduced_motion {
        dot.with_animation(id, status_pulse_animation(), |el, delta| {
            el.opacity(status_pulse_opacity(delta))
        })
        .into_any_element()
    } else {
        dot.into_any_element()
    }
}
