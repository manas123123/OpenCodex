//! Semantic visual tokens for the gallery. Values remain provisional until visual approval.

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

pub(crate) const LIGHT: Colors = Colors {
    window: 0xF7F7F6,
    chrome: 0xEFEFF0,
    content: 0xFAFAFA,
    chat_bubble: 0xEFEFF0,
    raised: 0xFFFFFF,
    text: 0x242426,
    secondary_text: 0x5F5F64,
    border: 0xDDDDDF,
    action: 0x303033,
    action_hover: 0x48484C,
    action_text: 0xFFFFFF,
    hover: 0xE7E7E8,
    selected: 0xDEDEDF,
    focus: 0x3B5BD6,
    code: 0xF1F1F2,
};

pub(crate) const DARK: Colors = Colors {
    window: 0x111113,
    chrome: 0x16191F,
    content: 0x111113,
    chat_bubble: 0x1D1D1F,
    raised: 0x2C2D2F,
    text: 0xE9E9E7,
    secondary_text: 0xA0A0A7,
    border: 0x393A3E,
    action: 0xE7E7E4,
    action_hover: 0xFFFFFF,
    action_text: 0x242426,
    hover: 0x212328,
    selected: 0x282A2F,
    focus: 0x7F97FF,
    code: 0x19191B,
};
