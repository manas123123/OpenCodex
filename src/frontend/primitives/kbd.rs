//! Keyboard shortcut hint primitives ported from T3 Code.
//!
//! Reference: `pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`
//! - `apps/web/src/components/ui/kbd.tsx`

use gpui::{Div, div, prelude::*, rgba};

use crate::frontend::theme::{FONT_SANS, Palette, Radius, TypeScale, rem, with_alpha};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum KbdVariant {
    #[default]
    Default,
    Outline,
}

pub(crate) fn kbd(palette: &Palette, variant: KbdVariant, text: impl Into<String>) -> Div {
    let base = div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .h(rem(20.0))
        .min_w(rem(20.0))
        .rounded(Radius::SM)
        .font_family(FONT_SANS)
        .text_size(TypeScale::XS)
        .font_weight(TypeScale::WEIGHT_MEDIUM)
        .text_color(rgba(palette.muted_foreground))
        .child(text.into());

    match variant {
        KbdVariant::Default => base
            .px(rem(4.0))
            .bg(rgba(with_alpha(palette.foreground, 0x12))), // 7% foreground
        KbdVariant::Outline => base
            .px(rem(6.0))
            .border_1()
            .border_b_2()
            .border_color(rgba(with_alpha(palette.foreground, 0x26))), // 15% foreground
    }
}

pub(crate) fn kbd_group(keys: impl IntoIterator<Item = Div>) -> Div {
    div().flex().items_center().gap(rem(4.0)).children(keys)
}
