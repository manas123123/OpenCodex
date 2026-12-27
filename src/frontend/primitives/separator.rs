//! Horizontal and vertical separators ported from T3 Code.
//!
//! Reference: `pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`
//! - `apps/web/src/components/ui/separator.tsx`

use gpui::{Div, div, prelude::*, px, rgba};

use crate::frontend::theme::Palette;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Orientation {
    #[default]
    Horizontal,
    Vertical,
}

pub(crate) fn separator(palette: &Palette, orientation: Orientation) -> Div {
    let base = div().flex_shrink_0().bg(rgba(palette.border));
    match orientation {
        Orientation::Horizontal => base.h(px(1.0)).w_full(),
        Orientation::Vertical => base.w(px(1.0)).self_stretch(),
    }
}
