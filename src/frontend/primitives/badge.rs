//! Badge primitive ported from T3 Code.
//!
//! Reference: `pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`
//! - `apps/web/src/components/ui/badge.tsx` (desktop `sm:` breakpoint sizes)

use gpui::{Div, Rems, div, prelude::*, rgba};

use crate::frontend::{
    icons::{Icon, icon},
    theme::{Palette, Radius, TypeScale, rem},
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[allow(dead_code)]
pub(crate) enum BadgeVariant {
    #[default]
    Default,
    Secondary,
    Outline,
    Destructive,
    Error,
    Info,
    Success,
    Warning,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[allow(dead_code)]
pub(crate) enum BadgeSize {
    Sm,
    #[default]
    Default,
    Control,
    Lg,
}

impl BadgeSize {
    const fn metrics(self) -> (Rems, Rems, Rems, Rems, Rems, Rems) {
        // (height, min_w, pad_x, radius, font_size, icon_size)
        match self {
            Self::Sm => (
                rem(16.0),
                rem(16.0),
                rem(3.0),
                Radius::SM,
                TypeScale::XS3,
                rem(12.0),
            ),
            Self::Default => (
                rem(18.0),
                rem(18.0),
                rem(4.0),
                Radius::SM,
                TypeScale::XS,
                rem(12.0),
            ),
            Self::Control => (
                rem(24.0),
                rem(24.0),
                rem(7.0),
                Radius::LG,
                TypeScale::XS,
                rem(12.0),
            ),
            Self::Lg => (
                rem(22.0),
                rem(22.0),
                rem(5.0),
                Radius::SM,
                TypeScale::SM,
                rem(12.0),
            ),
        }
    }
}

pub(crate) fn badge(
    palette: &Palette,
    variant: BadgeVariant,
    size: BadgeSize,
    label: impl Into<String>,
    leading_icon: Option<Icon>,
) -> Div {
    let (h, min_w, px_pad, radius, font_size, icon_size) = size.metrics();
    let (bg, border, fg) = match variant {
        BadgeVariant::Default => (palette.primary, 0x0000_0000, palette.primary_foreground),
        BadgeVariant::Secondary => (palette.secondary, 0x0000_0000, palette.secondary_foreground),
        BadgeVariant::Outline => (
            if palette.is_dark {
                palette.input_surface
            } else {
                palette.background
            },
            palette.input,
            palette.foreground,
        ),
        BadgeVariant::Destructive => (palette.error, 0x0000_0000, 0xFFFF_FFFF),
        BadgeVariant::Error => (palette.error_surface, 0x0000_0000, palette.error_foreground),
        BadgeVariant::Info => (palette.info_surface, 0x0000_0000, palette.info_foreground),
        BadgeVariant::Success => (
            palette.success_surface,
            0x0000_0000,
            palette.success_foreground,
        ),
        BadgeVariant::Warning => (
            palette.warning_surface,
            0x0000_0000,
            palette.warning_foreground,
        ),
    };

    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .gap(rem(4.0))
        .h(h)
        .min_w(min_w)
        .px(px_pad)
        .rounded(radius)
        .border_1()
        .border_color(rgba(border))
        .bg(rgba(bg))
        .text_size(font_size)
        .font_weight(TypeScale::WEIGHT_MEDIUM)
        .text_color(rgba(fg))
        .whitespace_nowrap()
        .when_some(leading_icon, |d, ic| d.child(icon(ic, icon_size, fg)))
        .child(label.into())
}
