//! Semantic colors and dimensions from the OpenCodex v0 design.

pub(super) const BASE_REM: f32 = 16.;
pub(super) const CHROME_WEIGHT: gpui::FontWeight = gpui::FontWeight::MEDIUM;

/// A design length expressed at 100% zoom.
pub(super) const fn ui_size(at_default_zoom: f32) -> gpui::Rems {
    gpui::rems(at_default_zoom / BASE_REM)
}

#[derive(Clone, Copy)]
pub(crate) struct Colors {
    pub window: u32,
    pub chrome: u32,
    pub content: u32,
    pub chat_bubble: u32,
    pub raised: u32,
    pub text: u32,
    pub secondary_text: u32,
    pub border: u32,
    pub action: u32,
    pub action_hover: u32,
    pub action_text: u32,
    pub hover: u32,
    pub selected: u32,
    pub focus: u32,
    pub code: u32,
}

pub(crate) const LIGHT: Colors = palette(0xfc, 0xf4, 0x25, 0x48, 76);
pub(crate) const DARK: Colors = palette(0x14, 0x1a, 0xed, 0xd4, 68);

const fn gray(value: u32) -> u32 {
    value * 0x010101
}

const fn mix(front: u32, back: u32, percent: u32) -> u32 {
    gray((front * percent + back * (100 - percent) + 50) / 100)
}

const fn palette(canvas: u32, panel: u32, text: u32, primary: u32, muted_text: u32) -> Colors {
    Colors {
        window: gray(canvas),
        chrome: mix(panel, canvas, 81),
        content: gray(canvas),
        chat_bubble: mix(panel, text, 94),
        raised: mix(panel, canvas, 65),
        text: gray(text),
        secondary_text: mix(text, canvas, muted_text),
        border: mix(text, panel, 10),
        action: gray(primary),
        action_hover: mix(primary, text, 82),
        action_text: gray(canvas),
        hover: mix(panel, text, 93),
        selected: mix(primary, panel, 12),
        focus: gray(primary),
        code: gray(panel),
    }
}
