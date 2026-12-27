//! Surface, feedback, input frame, animated overlay, and section header primitives.
//!
//! Reference: `pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`
//! - `apps/web/src/components/ui/alert.tsx`
//! - `apps/web/src/components/ui/empty.tsx`
//! - `apps/web/src/components/ui/input.tsx`
//! - `apps/web/src/components/ui/collapsible-section-header.tsx`
//! - `apps/web/src/components/ui/collapsible.tsx`
//! - `apps/web/src/components/ui/popover.tsx`
//! - `apps/web/src/components/ui/dialog-styles.ts`
//! - `apps/web/src/components/ui/tooltip.tsx`

use gpui::{
    AnimationExt, AnyElement, CursorStyle, Div, ElementId, Stateful, div, prelude::*, px, rgba,
};

use crate::frontend::{
    icons::{Icon, icon},
    motion::{animated_chevron, drawer_animation, fast_animation, reveal_step_offset},
    theme::{Palette, Radius, TypeScale, rem, with_alpha},
};

/// Raised card container (`bg-card`, `border`, `rounded-xl`).
pub(crate) fn card(palette: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .rounded(Radius::XL)
        .border_1()
        .border_color(rgba(palette.border))
        .bg(rgba(palette.card))
        .text_color(rgba(palette.card_foreground))
}

/// Divided card group matching T3 Code `SettingsGroup.tsx`
/// (`rounded-xl border border-border/60 bg-card/40` with `1px` dividers between rows).
pub(crate) fn grouped_card(palette: &Palette, rows: Vec<Div>) -> Div {
    let mut group = div()
        .w_full()
        .rounded(Radius::XL)
        .border_1()
        .border_color(rgba(palette.border))
        .bg(rgba(if palette.is_dark {
            with_alpha(palette.card, 0xCC)
        } else {
            palette.card
        }))
        .overflow_hidden()
        .flex()
        .flex_col();

    for (idx, row) in rows.into_iter().enumerate() {
        if idx > 0 {
            group = group.child(div().w_full().h(px(1.0)).bg(rgba(palette.border)));
        }
        group = group.child(row);
    }
    group
}

/// Pill track container for horizontal segmented controls.
/// Callers that need vertical centering of mixed-height children should add `.items_center()`.
pub(crate) fn segmented_track(palette: &Palette) -> Div {
    let track = with_alpha(palette.input, if palette.is_dark { 0x2E } else { 0x66 });
    div()
        .p(px(2.0))
        .rounded(Radius::LG)
        .bg(rgba(track))
        .flex()
        .flex_row()
        .gap(px(2.0))
}

/// Floating popover / dropdown menu container matching `PopoverPopup`.
pub(crate) fn popover_surface(palette: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .rounded(Radius::LG)
        .border_1()
        .border_color(rgba(palette.border))
        .bg(rgba(palette.popover))
        .text_color(rgba(palette.popover_foreground))
        .shadow(palette.popover_shadows())
}

/// Wraps an overlay (popover/menu/dialog) with T3 Code's `150ms ease-out`
/// fade-and-settle entrance animation (`opacity: 0 -> 1`, subtle `4px` rise),
/// honoring `reduced_motion`.
pub(crate) fn animated_overlay(
    id: impl Into<ElementId>,
    surface: Stateful<Div>,
    reduced_motion: bool,
) -> AnyElement {
    if reduced_motion {
        surface.into_any_element()
    } else {
        surface
            .with_animation(id, fast_animation(), |el, delta| {
                el.opacity(delta).mt(reveal_step_offset(delta, rem(-4.0)))
            })
            .into_any_element()
    }
}

/// Wraps a modal dialog surface with T3 Code's `200ms --ease-drawer` entrance
/// (`opacity: 0 -> 1`, `6px` vertical settle), honoring `reduced_motion`.
pub(crate) fn animated_dialog(
    id: impl Into<ElementId>,
    surface: Stateful<Div>,
    reduced_motion: bool,
) -> AnyElement {
    if let Some(anim) = drawer_animation(reduced_motion) {
        surface
            .with_animation(id, anim, |el, delta| {
                el.opacity(delta).mt(reveal_step_offset(delta, rem(6.0)))
            })
            .into_any_element()
    } else {
        surface.into_any_element()
    }
}

/// Wraps collapsible body content with a `150ms ease-out` fade-and-slide reveal
/// matching T3 Code's `CollapsiblePanel` (`motion-reduce:transition-none`).
pub(crate) fn collapsible_content(
    id: impl Into<ElementId>,
    body: Div,
    reduced_motion: bool,
) -> AnyElement {
    if reduced_motion {
        body.into_any_element()
    } else {
        body.with_animation(id, fast_animation(), |el, delta| {
            el.opacity(delta).mt(reveal_step_offset(delta, rem(-4.0)))
        })
        .into_any_element()
    }
}

/// Modal dialog surface matching `DIALOG_SURFACE_CLASS` (`rounded-2xl border`).
pub(crate) fn dialog_surface(palette: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .rounded(Radius::X2L)
        .border_1()
        .border_color(rgba(palette.border))
        .bg(rgba(palette.popover))
        .text_color(rgba(palette.popover_foreground))
        .shadow(palette.popover_shadows())
}

/// Compact tooltip container matching `TooltipPopup`.
pub(crate) fn tooltip_surface(palette: &Palette, text: impl Into<String>) -> Div {
    div()
        .px(rem(8.0))
        .py(rem(4.0))
        .rounded(Radius::MD)
        .border_1()
        .border_color(rgba(palette.border))
        .bg(rgba(palette.popover))
        .text_size(TypeScale::XS)
        .text_color(rgba(palette.popover_foreground))
        .shadow(palette.control_shadows())
        .child(text.into())
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum InputState {
    #[default]
    Idle,
    Focused,
    Invalid,
    Disabled,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[allow(dead_code)]
pub(crate) enum InputSize {
    Sm,
    Compact,
    #[default]
    Default,
    Lg,
}

/// Styled input wrapper matching T3 Code `input.tsx` desktop `sm:` heights and
/// `ring-[3px] ring-inset ring-ring/24` focus treatment.
pub(crate) fn input_frame(palette: &Palette, size: InputSize, state: InputState) -> Div {
    let (h, px_pad, radius, font_size) = match size {
        InputSize::Sm => (rem(26.0), rem(9.0), Radius::LG, TypeScale::SM),
        InputSize::Compact => (rem(28.0), rem(9.0), Radius::MD, TypeScale::XS),
        InputSize::Default => (rem(30.0), rem(11.0), Radius::LG, TypeScale::SM),
        InputSize::Lg => (rem(34.0), rem(11.0), Radius::LG, TypeScale::SM),
    };
    let border = match state {
        InputState::Focused => palette.ring,
        InputState::Invalid => with_alpha(palette.error, 0x5C), // 36%
        InputState::Idle | InputState::Disabled => palette.input,
    };
    let bg = if palette.is_dark {
        palette.input_surface
    } else {
        palette.background
    };

    div()
        .flex()
        .items_center()
        .gap(rem(6.0))
        .h(h)
        .w_full()
        .min_w_0()
        .px(px_pad)
        .rounded(radius)
        .border_1()
        .border_color(rgba(border))
        .bg(rgba(bg))
        .text_size(font_size)
        .text_color(rgba(palette.foreground))
        .when(state == InputState::Idle, |d| {
            d.shadow(palette.control_shadows())
        })
        .when(state == InputState::Focused, |d| {
            d.shadow(palette.input_focus_ring())
        })
        .when(state == InputState::Disabled, |d| d.opacity(0.64))
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[allow(dead_code)]
pub(crate) enum AlertVariant {
    #[default]
    Default,
    Sidebar,
    Info,
    Success,
    Warning,
    Error,
}

/// Banner alert primitive ported from T3 Code `alert.tsx`, carrying `Role::Alert`.
pub(crate) fn alert(
    id: impl Into<ElementId>,
    palette: &Palette,
    variant: AlertVariant,
    leading_icon: Option<Icon>,
    title: impl Into<String>,
    description: Option<String>,
    action: Option<AnyElement>,
) -> Stateful<Div> {
    let (bg, border, title_fg, desc_fg, icon_fg, compact) = match variant {
        AlertVariant::Default => (
            if palette.is_dark {
                palette.input_surface
            } else {
                0x0000_0000
            },
            palette.border,
            palette.card_foreground,
            palette.muted_foreground,
            palette.muted_foreground,
            false,
        ),
        AlertVariant::Sidebar => (
            palette.sidebar_control_surface,
            palette.sidebar_border,
            palette.sidebar_foreground,
            palette.sidebar_muted_foreground,
            palette.sidebar_muted_foreground,
            true,
        ),
        AlertVariant::Info => (
            palette.info_surface,
            palette.info_border,
            palette.card_foreground,
            palette.muted_foreground,
            palette.info,
            false,
        ),
        AlertVariant::Success => (
            palette.success_surface,
            palette.success_border,
            palette.card_foreground,
            palette.muted_foreground,
            palette.success,
            false,
        ),
        AlertVariant::Warning => (
            palette.warning_surface,
            palette.warning_border,
            palette.warning_foreground,
            with_alpha(palette.warning_foreground, 0xCC),
            palette.warning,
            false,
        ),
        AlertVariant::Error => (
            palette.error_surface,
            palette.error_border,
            palette.error_foreground,
            with_alpha(palette.error_foreground, 0xCC),
            palette.error,
            false,
        ),
    };

    div()
        .id(id)
        .role(gpui::Role::Alert)
        .flex()
        .items_center()
        .gap(rem(8.0))
        .w_full()
        .border_1()
        .border_color(rgba(border))
        .bg(rgba(bg))
        .when(compact, |d| {
            d.rounded(Radius::LG)
                .px(rem(8.0))
                .py(rem(6.0))
                .text_size(TypeScale::XS2)
        })
        .when(!compact, |d| {
            d.rounded(Radius::XL)
                .px(rem(14.0))
                .py(rem(12.0))
                .text_size(TypeScale::SM)
        })
        .when_some(leading_icon, |d, ic| {
            d.child(icon(ic, rem(if compact { 14.0 } else { 16.0 }), icon_fg))
        })
        .child(
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .flex_col()
                .gap(rem(2.0))
                .child(
                    div()
                        .font_weight(TypeScale::WEIGHT_MEDIUM)
                        .text_color(rgba(title_fg))
                        .child(title.into()),
                )
                .when_some(description, |col, desc| {
                    col.child(
                        div()
                            .text_size(if compact {
                                TypeScale::XS2
                            } else {
                                TypeScale::XS
                            })
                            .text_color(rgba(desc_fg))
                            .child(desc),
                    )
                }),
        )
        .when_some(action, |d, el| d.child(el))
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[allow(dead_code)]
pub(crate) enum EmptySize {
    Compact,
    #[default]
    Default,
    Hero,
}

/// Centered empty-state layout ported from T3 Code `empty.tsx`.
pub(crate) fn empty_state(
    palette: &Palette,
    size: EmptySize,
    glyph: Option<Icon>,
    title: impl Into<String>,
    description: impl Into<String>,
    action: Option<AnyElement>,
) -> Div {
    let (pad, gap, title_size, desc_size) = match size {
        EmptySize::Compact => (rem(24.0), rem(12.0), rem(17.0), rem(13.0)),
        EmptySize::Default => (rem(32.0), rem(16.0), TypeScale::XL, TypeScale::SM),
        EmptySize::Hero => (rem(40.0), rem(16.0), TypeScale::X3L, TypeScale::SM),
    };

    div()
        .flex()
        .flex_1()
        .flex_col()
        .items_center()
        .justify_center()
        .w_full()
        .min_w_0()
        .p(pad)
        .gap(gap)
        .when_some(glyph, |d, ic| {
            d.child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(rem(36.0))
                    .rounded(Radius::MD)
                    .border_1()
                    .border_color(rgba(palette.border))
                    .bg(rgba(palette.card))
                    .shadow(palette.control_shadows())
                    .child(icon(ic, rem(18.0), palette.foreground)),
            )
        })
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(rem(4.0))
                .max_w(rem(384.0))
                .child(
                    div()
                        .text_size(title_size)
                        .font_weight(TypeScale::WEIGHT_SEMIBOLD)
                        .text_color(rgba(palette.foreground))
                        .child(title.into()),
                )
                .child(
                    div()
                        .text_size(desc_size)
                        .text_color(rgba(palette.muted_foreground))
                        .child(description.into()),
                ),
        )
        .when_some(action, |d, el| d.child(el))
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[allow(dead_code)]
pub(crate) enum SectionTone {
    #[default]
    Muted,
    Emphasized,
    Accent,
}

/// Hairline-ruled collapsible section header ported from `CollapsibleSectionHeader`
/// with smooth `150ms ease-out` chevron rotation (`0deg` ↔ `-90deg`).
pub(crate) fn collapsible_section_header(
    id: impl Into<ElementId>,
    palette: &Palette,
    tone: SectionTone,
    label: impl Into<String>,
    expanded: Option<bool>,
    accessory: Option<AnyElement>,
    reduced_motion: bool,
) -> Stateful<Div> {
    let id: ElementId = id.into();
    let (label_fg, rule_bg) = match tone {
        SectionTone::Muted => (
            palette.sidebar_muted_foreground,
            with_alpha(palette.sidebar_border, 0x80),
        ),
        SectionTone::Emphasized => (
            with_alpha(palette.sidebar_foreground, 0xCC),
            with_alpha(palette.sidebar_foreground, 0x40),
        ),
        SectionTone::Accent => (palette.primary, with_alpha(palette.primary, 0x80)),
    };
    let show_rule = accessory.is_none();
    let focus_ring = palette.focus_ring_inset();

    div()
        .id(id.clone())
        .flex()
        .items_center()
        .gap(rem(8.0))
        .h(rem(32.0))
        .w_full()
        .px(rem(8.0))
        .rounded(Radius::MD)
        .text_size(TypeScale::XS)
        .font_weight(TypeScale::WEIGHT_MEDIUM)
        .text_color(rgba(label_fg))
        .when(expanded.is_some(), |d| {
            d.role(gpui::Role::Button)
                .cursor_pointer()
                .focus_visible(move |s| s.shadow(focus_ring.clone()))
        })
        .when(expanded.is_none(), |d| d.cursor(CursorStyle::Arrow))
        .child(div().min_w_0().truncate().child(label.into()))
        .child(
            div()
                .flex_1()
                .min_w(rem(8.0))
                .h(px(1.0))
                .when(show_rule, |line| line.bg(rgba(rule_bg))),
        )
        .when_some(accessory, |d, el| d.child(el))
        .when_some(expanded, |d, is_open| {
            d.child(animated_chevron(
                (id, "chev"),
                icon(Icon::ChevronDown, rem(12.0), label_fg),
                is_open,
                reduced_motion,
            ))
        })
}
