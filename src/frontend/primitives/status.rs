//! Loading and presence indicators ported from T3 Code.
//!
//! Reference: `pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`
//! - `apps/web/src/components/ui/spinner.tsx`
//! - `apps/web/src/components/ui/skeleton.tsx`
//! - `apps/web/src/index.css` (`@keyframes skeleton`, `@keyframes status-pulse`)
//!
//! Uses GPUI `0.3.0` zero-re-render `Svg::with_timed_transformation` so active
//! spinners, pulsing dots, and skeletons move directly inside the cached scene
//! without calling `render()` or Taffy layout on every frame.

use gpui::{ElementId, Rems, Stateful, div, prelude::*, rgba, svg};

use crate::frontend::{
    icons::{Icon, icon},
    motion::{skeleton_transformation, spinner_transformation, status_pulse_transformation},
    theme::{Palette, Radius, rem, with_alpha},
};

const STATUS_DOT_SVG: &[u8] =
    b"<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'><circle cx='8' cy='8' r='8' fill='black'/></svg>";
const SKELETON_SVG: &[u8] =
    b"<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16' preserveAspectRatio='none'><rect width='16' height='16' fill='black'/></svg>";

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
        glyph
    } else {
        glyph.with_timed_transformation(spinner_transformation())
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
    _id: impl Into<ElementId>,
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
        .overflow_hidden()
        .map(|d| match shape {
            SkeletonShape::Block => d.rounded(Radius::SM),
            SkeletonShape::Card => d.rounded(Radius::LG),
            SkeletonShape::Pill => d.rounded(Radius::FULL),
        });

    if reduced_motion {
        base.bg(rgba(fill)).into_any_element()
    } else {
        base.child(
            svg()
                .data(SKELETON_SVG)
                .size_full()
                .text_color(rgba(fill))
                .with_timed_transformation(skeleton_transformation()),
        )
        .into_any_element()
    }
}

/// Small semantic dot with optional scene-level pulse (e.g. active turn indicator).
pub(crate) fn status_dot(
    _id: impl Into<ElementId>,
    color: u32,
    size_px: f32,
    pulse: bool,
    reduced_motion: bool,
) -> impl IntoElement {
    if pulse && !reduced_motion {
        svg()
            .data(STATUS_DOT_SVG)
            .size(rem(size_px))
            .flex_shrink_0()
            .text_color(rgba(color))
            .with_timed_transformation(status_pulse_transformation())
            .into_any_element()
    } else {
        div()
            .size(rem(size_px))
            .flex_shrink_0()
            .rounded(Radius::FULL)
            .bg(rgba(color))
            .into_any_element()
    }
}
