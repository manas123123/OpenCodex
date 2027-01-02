//! Button and InlineButton primitives ported from T3 Code.
//!
//! Reference: `pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`
//! - `apps/web/src/components/ui/button.tsx` (desktop `sm:` breakpoint sizes)

use gpui::{CursorStyle, Div, ElementId, Rems, Stateful, div, prelude::*, rgba};

use crate::frontend::{
    icons::{Icon, icon},
    theme::{Palette, Radius, TypeScale, rem, with_alpha},
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[allow(dead_code)]
pub(crate) enum ButtonVariant {
    #[default]
    Default,
    Destructive,
    DestructiveOutline,
    Outline,
    Secondary,
    Ghost,
    GhostMuted,
    GhostDestructive,
    GhostWarning,
    WarningOutline,
    Link,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[allow(dead_code)]
pub(crate) enum ButtonSize {
    Micro,
    Compact,
    Xs,
    XsPill,
    Sm,
    SmPill,
    #[default]
    Default,
    Lg,
    IconTiny,
    IconMicro,
    IconXs,
    IconXsPill,
    IconSm,
    IconSmPill,
    Icon,
    IconLg,
}

#[derive(Clone, Copy, Debug)]
struct SizeMetrics {
    height: Rems,
    width: Option<Rems>,
    pad_x: Rems,
    gap: Rems,
    radius: Rems,
    pill: bool,
    font_size: Rems,
    icon_size: Rems,
}

impl ButtonSize {
    const fn metrics(self) -> SizeMetrics {
        // Desktop (`sm:`) dimensions from T3 Code `button.tsx`.
        match self {
            Self::Micro => SizeMetrics {
                height: rem(20.0),
                width: None,
                pad_x: rem(5.0),
                gap: rem(6.0),
                radius: Radius::SM,
                pill: false,
                font_size: TypeScale::XS2,
                icon_size: rem(12.0),
            },
            Self::Compact => SizeMetrics {
                height: rem(28.0),
                width: None,
                pad_x: rem(7.0),
                gap: rem(6.0),
                radius: Radius::MD,
                pill: false,
                font_size: TypeScale::XS,
                icon_size: rem(14.0),
            },
            Self::Xs => SizeMetrics {
                height: rem(24.0),
                width: None,
                pad_x: rem(7.0),
                gap: rem(6.0),
                radius: Radius::LG,
                pill: false,
                font_size: TypeScale::XS,
                icon_size: rem(14.0),
            },
            Self::XsPill => SizeMetrics {
                height: rem(20.0),
                width: None,
                pad_x: rem(7.0),
                gap: rem(4.0),
                radius: Radius::LG,
                pill: true,
                font_size: TypeScale::XS,
                icon_size: rem(14.0),
            },
            Self::Sm => SizeMetrics {
                height: rem(28.0),
                width: None,
                pad_x: rem(9.0),
                gap: rem(6.0),
                radius: Radius::LG,
                pill: false,
                font_size: TypeScale::SM,
                icon_size: rem(16.0),
            },
            Self::SmPill => SizeMetrics {
                height: rem(28.0),
                width: None,
                pad_x: rem(10.0),
                gap: rem(6.0),
                radius: Radius::LG,
                pill: true,
                font_size: TypeScale::SM,
                icon_size: rem(16.0),
            },
            Self::Default => SizeMetrics {
                height: rem(32.0),
                width: None,
                pad_x: rem(11.0),
                gap: rem(8.0),
                radius: Radius::LG,
                pill: false,
                font_size: TypeScale::SM,
                icon_size: rem(16.0),
            },
            Self::Lg => SizeMetrics {
                height: rem(36.0),
                width: None,
                pad_x: rem(13.0),
                gap: rem(8.0),
                radius: Radius::LG,
                pill: false,
                font_size: TypeScale::SM,
                icon_size: rem(16.0),
            },
            Self::IconTiny => SizeMetrics {
                height: rem(16.0),
                width: Some(rem(16.0)),
                pad_x: rem(0.0),
                gap: rem(0.0),
                radius: Radius::SM,
                pill: false,
                font_size: TypeScale::XS,
                icon_size: rem(12.0),
            },
            Self::IconMicro => SizeMetrics {
                height: rem(20.0),
                width: Some(rem(20.0)),
                pad_x: rem(0.0),
                gap: rem(0.0),
                radius: Radius::SM,
                pill: false,
                font_size: TypeScale::XS,
                icon_size: rem(12.0),
            },
            Self::IconXs => SizeMetrics {
                height: rem(24.0),
                width: Some(rem(24.0)),
                pad_x: rem(0.0),
                gap: rem(0.0),
                radius: Radius::LG,
                pill: false,
                font_size: TypeScale::XS,
                icon_size: rem(14.0),
            },
            Self::IconXsPill => SizeMetrics {
                height: rem(20.0),
                width: Some(rem(20.0)),
                pad_x: rem(0.0),
                gap: rem(0.0),
                radius: Radius::LG,
                pill: true,
                font_size: TypeScale::XS,
                icon_size: rem(14.0),
            },
            Self::IconSm => SizeMetrics {
                height: rem(28.0),
                width: Some(rem(28.0)),
                pad_x: rem(0.0),
                gap: rem(0.0),
                radius: Radius::LG,
                pill: false,
                font_size: TypeScale::SM,
                icon_size: rem(16.0),
            },
            Self::IconSmPill => SizeMetrics {
                height: rem(28.0),
                width: Some(rem(28.0)),
                pad_x: rem(0.0),
                gap: rem(0.0),
                radius: Radius::LG,
                pill: true,
                font_size: TypeScale::SM,
                icon_size: rem(16.0),
            },
            Self::Icon => SizeMetrics {
                height: rem(32.0),
                width: Some(rem(32.0)),
                pad_x: rem(0.0),
                gap: rem(0.0),
                radius: Radius::LG,
                pill: false,
                font_size: TypeScale::SM,
                icon_size: rem(16.0),
            },
            Self::IconLg => SizeMetrics {
                height: rem(36.0),
                width: Some(rem(36.0)),
                pad_x: rem(0.0),
                gap: rem(0.0),
                radius: Radius::LG,
                pill: false,
                font_size: TypeScale::SM,
                icon_size: rem(16.0),
            },
        }
    }
}

#[derive(Clone, Copy)]
struct VariantColors {
    bg: u32,
    hover_bg: u32,
    border: u32,
    hover_border: u32,
    text: u32,
    hover_text: u32,
    icon: u32,
}

fn variant_colors(variant: ButtonVariant, p: &Palette) -> VariantColors {
    match variant {
        ButtonVariant::Default => VariantColors {
            bg: p.primary,
            hover_bg: p.primary_hover,
            border: p.primary,
            hover_border: p.primary_hover,
            text: p.primary_foreground,
            hover_text: p.primary_foreground,
            icon: p.primary_foreground,
        },
        ButtonVariant::Destructive => VariantColors {
            bg: p.error,
            hover_bg: with_alpha(p.error, 0xE6),
            border: p.error,
            hover_border: with_alpha(p.error, 0xE6),
            text: 0xFFFF_FFFF,
            hover_text: 0xFFFF_FFFF,
            icon: 0xFFFF_FFFF,
        },
        ButtonVariant::DestructiveOutline => VariantColors {
            bg: if p.is_dark {
                p.input_surface
            } else {
                p.popover
            },
            hover_bg: with_alpha(p.error, 0x0A),
            border: p.input,
            hover_border: p.error_border,
            text: p.error_foreground,
            hover_text: p.error_foreground,
            icon: p.error_foreground,
        },
        ButtonVariant::Outline => VariantColors {
            bg: if p.is_dark {
                p.input_surface
            } else {
                p.popover
            },
            hover_bg: if p.is_dark {
                p.accent
            } else {
                with_alpha(p.accent, 0x80)
            },
            border: p.input,
            hover_border: p.input,
            text: p.foreground,
            hover_text: p.foreground,
            icon: p.muted_foreground,
        },
        ButtonVariant::Secondary => VariantColors {
            bg: p.secondary,
            hover_bg: if p.is_dark {
                with_alpha(p.foreground, 0x1A)
            } else {
                with_alpha(p.secondary, 0xE6)
            },
            border: 0x0000_0000,
            hover_border: 0x0000_0000,
            text: p.secondary_foreground,
            hover_text: p.secondary_foreground,
            icon: p.secondary_foreground,
        },
        ButtonVariant::Ghost => VariantColors {
            bg: 0x0000_0000,
            hover_bg: p.accent,
            border: 0x0000_0000,
            hover_border: 0x0000_0000,
            text: p.foreground,
            hover_text: p.foreground,
            icon: p.muted_foreground,
        },
        ButtonVariant::GhostMuted => VariantColors {
            bg: 0x0000_0000,
            hover_bg: p.accent,
            border: 0x0000_0000,
            hover_border: 0x0000_0000,
            text: p.muted_foreground,
            hover_text: p.foreground,
            icon: p.muted_foreground,
        },
        ButtonVariant::GhostDestructive => VariantColors {
            bg: 0x0000_0000,
            hover_bg: p.accent,
            border: 0x0000_0000,
            hover_border: 0x0000_0000,
            text: p.muted_foreground,
            hover_text: p.error,
            icon: p.muted_foreground,
        },
        ButtonVariant::GhostWarning => VariantColors {
            bg: 0x0000_0000,
            hover_bg: with_alpha(p.warning, 0x3D),
            border: 0x0000_0000,
            hover_border: 0x0000_0000,
            text: with_alpha(p.warning_foreground, 0xA3),
            hover_text: p.warning_foreground,
            icon: with_alpha(p.warning_foreground, 0xA3),
        },
        ButtonVariant::WarningOutline => VariantColors {
            bg: p.warning_surface,
            hover_bg: with_alpha(p.warning, if p.is_dark { 0x3D } else { 0x29 }),
            border: p.warning_border,
            hover_border: with_alpha(p.warning, 0x66),
            text: p.warning_foreground,
            hover_text: p.warning_foreground,
            icon: p.warning_foreground,
        },
        ButtonVariant::Link => VariantColors {
            bg: 0x0000_0000,
            hover_bg: 0x0000_0000,
            border: 0x0000_0000,
            hover_border: 0x0000_0000,
            text: p.foreground,
            hover_text: p.foreground,
            icon: p.foreground,
        },
    }
}

/// Builds a stateful T3-faithful button element. Callers may chain `.on_click(...)`.
pub(crate) fn button(
    id: impl Into<ElementId>,
    palette: &Palette,
    variant: ButtonVariant,
    size: ButtonSize,
    label: Option<&str>,
    leading_icon: Option<Icon>,
    disabled: bool,
) -> Stateful<Div> {
    let m = size.metrics();
    let colors = variant_colors(variant, palette);
    let has_shadow = matches!(
        variant,
        ButtonVariant::Default
            | ButtonVariant::Destructive
            | ButtonVariant::Outline
            | ButtonVariant::DestructiveOutline
            | ButtonVariant::WarningOutline
    );

    let mut el = div()
        .id(id)
        .role(gpui::Role::Button)
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .gap(m.gap)
        .h(m.height)
        .when_some(m.width, |d, w| d.w(w))
        .when(m.width.is_none(), |d| d.px(m.pad_x))
        .border_1()
        .border_color(rgba(colors.border))
        .bg(rgba(colors.bg))
        .text_size(m.font_size)
        .font_weight(TypeScale::WEIGHT_MEDIUM)
        .text_color(rgba(colors.text))
        .whitespace_nowrap()
        .when(m.pill, |d| d.rounded(Radius::FULL))
        .when(!m.pill, |d| d.rounded(m.radius))
        .when(disabled, |d| d.opacity(0.64).cursor(CursorStyle::Arrow))
        .when(!disabled, |d| {
            let focus_ring = palette.focus_ring_inset();
            d.cursor_pointer()
                .focus_visible(move |s| s.shadow(focus_ring.clone()))
                .hover(move |s| {
                    let s = s
                        .bg(rgba(colors.hover_bg))
                        .border_color(rgba(colors.hover_border))
                        .text_color(rgba(colors.hover_text));
                    if variant == ButtonVariant::Link {
                        s.underline()
                    } else {
                        s
                    }
                })
                .when(has_shadow, |d| {
                    let pressed = palette.pressed_button_shadows();
                    d.active(move |s| s.shadow(pressed.clone()).opacity(0.92))
                })
                .when(!has_shadow && variant != ButtonVariant::Secondary, |d| {
                    d.active(|s| s.opacity(0.86))
                })
                .when(variant == ButtonVariant::Secondary, |d| {
                    let pressed_bg = if palette.is_dark {
                        with_alpha(palette.foreground, 0x12)
                    } else {
                        with_alpha(colors.bg, 0xCC)
                    };
                    d.active(move |s| s.bg(rgba(pressed_bg)).opacity(0.94))
                })
        });

    if !disabled {
        match variant {
            ButtonVariant::Default => {
                el = el.shadow(palette.filled_button_shadows(palette.primary));
            }
            ButtonVariant::Destructive => {
                el = el.shadow(palette.filled_button_shadows(palette.error));
            }
            ButtonVariant::Outline | ButtonVariant::DestructiveOutline => {
                el = el.shadow(palette.control_shadows());
            }
            ButtonVariant::WarningOutline => {
                el = el.shadow(palette.control_shadows());
            }
            _ => {}
        }
    }

    if let Some(ic) = leading_icon {
        el = el.child(icon(ic, m.icon_size, colors.icon));
    }
    if let Some(text) = label {
        el = el.child(text.to_owned());
    }
    el
}

/// Convenience icon-only button matching T3 Code's `size="icon-*"` variants.
#[allow(dead_code)]
pub(crate) fn icon_button(
    id: impl Into<ElementId>,
    palette: &Palette,
    variant: ButtonVariant,
    size: ButtonSize,
    ic: Icon,
    label: &'static str,
    disabled: bool,
) -> Stateful<Div> {
    button(id, palette, variant, size, None, Some(ic), disabled).aria_label(label)
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[allow(dead_code)]
pub(crate) enum InlineButtonTone {
    #[default]
    Default,
    Muted,
    Destructive,
}

/// Inline text-action button ported from `InlineButton` in T3 Code `button.tsx`.
#[allow(dead_code)]
pub(crate) fn inline_button(
    id: impl Into<ElementId>,
    palette: &Palette,
    tone: InlineButtonTone,
    label: impl Into<String>,
    disabled: bool,
) -> Stateful<Div> {
    let (text, hover_text) = match tone {
        InlineButtonTone::Default => (palette.foreground, palette.foreground),
        InlineButtonTone::Muted => (palette.muted_foreground, palette.foreground),
        InlineButtonTone::Destructive => (with_alpha(palette.error, 0xCC), palette.error),
    };
    div()
        .id(id)
        .role(gpui::Role::Button)
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(rem(2.0))
        .font_weight(TypeScale::WEIGHT_MEDIUM)
        .text_color(rgba(text))
        .whitespace_nowrap()
        .when(disabled, |d| d.opacity(0.64).cursor(CursorStyle::Arrow))
        .when(!disabled, |d| {
            d.cursor_pointer()
                .hover(move |s| s.text_color(rgba(hover_text)).underline())
        })
        .child(label.into())
}
