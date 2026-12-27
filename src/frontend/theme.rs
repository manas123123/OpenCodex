//! Design tokens derived directly from T3 Code's frontend stylesheet.
//!
//! Reference: `pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`
//! - `apps/web/src/index.css` (lines 120–490, 1320–1490)
//! - `apps/web/src/components/ui/dialog-styles.ts`
//!
//! Colors are precomputed in sRGB (`0xRRGGBB` / `0xRRGGBBAA`) from T3 Code's
//! CSS Color 4 `oklch(...)` and Tailwind v4 tokens so runtime styling incurs
//! zero conversion overhead.

use gpui::{BoxShadow, FontWeight, Hsla, Pixels, Rems, point, px, rems, rgba};

/// Exact family name from `InterVariable.ttf` name table (`nameID = 1`).
pub(crate) const FONT_SANS: &str = "Inter Variable";
/// Retained monospace face for code, diffs, terminal output, and metrics.
pub(crate) const FONT_MONO: &str = "Geist Mono";

/// Reference commit recorded for traceability across milestones.
#[allow(dead_code)]
pub(crate) const T3_REFERENCE_COMMIT: &str = "ac5b1a90c1f54f702863aa65dd91047645248774";

const BASE_REM: f32 = 16.0;

/// Converts a design length in logical px at 100% scale to GPUI `Rems`.
#[inline]
pub(crate) const fn rem(px_at_default: f32) -> Rems {
    rems(px_at_default / BASE_REM)
}

/// Active color scheme matching T3 Code's light/dark CSS variants.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum ThemeMode {
    Light,
    #[default]
    Dark,
}

impl ThemeMode {
    pub(crate) const fn palette(self) -> &'static Palette {
        match self {
            Self::Light => &LIGHT,
            Self::Dark => &DARK,
        }
    }

    pub(crate) const fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    pub(crate) const fn toggled(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::Light,
        }
    }
}

/// Semantic color surface hierarchy and state colors.
///
/// Mirrors T3 Code's `:root` and `@variant dark` variables in `index.css`.
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub(crate) struct Palette {
    pub is_dark: bool,

    // Core canvas and surfaces
    pub background: u32,
    pub foreground: u32,
    pub card: u32,
    pub card_foreground: u32,
    pub popover: u32,
    pub popover_foreground: u32,

    // Brand / primary action
    pub primary: u32,
    pub primary_foreground: u32,
    pub primary_hover: u32,

    // Neutral interactive hierarchy
    pub secondary: u32,
    pub secondary_foreground: u32,
    pub muted: u32,
    pub muted_foreground: u32,
    pub placeholder: u32,
    pub accent: u32,
    pub accent_foreground: u32,

    // Conversation & code
    pub message_surface: u32,
    pub message_foreground: u32,
    pub code_background: u32,
    pub code_foreground: u32,

    // Borders & focus
    pub border: u32,
    pub input: u32,
    pub input_surface: u32,
    pub ring: u32,

    // Sidebar hierarchy (`[data-app-sidebar]` in T3 Code)
    pub sidebar: u32,
    pub sidebar_foreground: u32,
    pub sidebar_muted_foreground: u32,
    pub sidebar_control_surface: u32,
    pub sidebar_row_hover: u32,
    pub sidebar_row_active: u32,
    pub sidebar_row_selected: u32,
    pub sidebar_border: u32,

    // Semantic feedback
    pub error: u32,
    pub error_foreground: u32,
    pub error_surface: u32,
    pub error_border: u32,

    pub warning: u32,
    pub warning_foreground: u32,
    pub warning_surface: u32,
    pub warning_border: u32,

    pub success: u32,
    pub success_foreground: u32,
    pub success_surface: u32,
    pub success_border: u32,

    pub info: u32,
    pub info_foreground: u32,
    pub info_surface: u32,
    pub info_border: u32,

    // Elevation, highlights, and overlays
    pub control_highlight: u32,
    pub control_pressed: u32,
    pub surface_top_highlight: u32,
    pub shadow: u32,
    pub backdrop: u32,
    pub scrollbar_thumb: u32,
    pub scrollbar_thumb_hover: u32,
}

impl Palette {
    /// Returns T3 Code's `shadow-xs/5` plus subtle inner edge highlight used on
    /// outlined buttons, inputs, checkboxes, and empty-state icon tiles.
    pub(crate) fn control_shadows(&self) -> Vec<BoxShadow> {
        vec![
            BoxShadow {
                color: hsla_from_rgba(self.shadow),
                offset: point(px(0.0), px(1.0)),
                blur_radius: px(2.0),
                spread_radius: px(0.0),
                inset: false,
            },
            BoxShadow {
                color: hsla_from_rgba(self.surface_top_highlight),
                offset: point(px(0.0), px(if self.is_dark { -1.0 } else { 1.0 })),
                blur_radius: px(0.0),
                spread_radius: px(0.0),
                inset: true,
            },
        ]
    }

    /// Primary / destructive button top inner highlight (`inset-shadow-[0_1px_white/16%]`).
    pub(crate) fn filled_button_shadows(&self, tint_rgb: u32) -> Vec<BoxShadow> {
        vec![
            BoxShadow {
                color: hsla_from_rgba(with_alpha(tint_rgb, 0x3D)), // ~24%
                offset: point(px(0.0), px(1.0)),
                blur_radius: px(2.0),
                spread_radius: px(0.0),
                inset: false,
            },
            BoxShadow {
                color: hsla_from_rgba(self.control_highlight),
                offset: point(px(0.0), px(1.0)),
                blur_radius: px(0.0),
                spread_radius: px(0.0),
                inset: true,
            },
        ]
    }

    /// Pressed inner shadow (`inset-shadow-[0_1px_black/8%]`).
    pub(crate) fn pressed_button_shadows(&self) -> Vec<BoxShadow> {
        vec![BoxShadow {
            color: hsla_from_rgba(self.control_pressed),
            offset: point(px(0.0), px(1.0)),
            blur_radius: px(0.0),
            spread_radius: px(0.0),
            inset: true,
        }]
    }

    /// Elevated composer card shadow (`--shadow-composer` / `--shadow-composer-dark`).
    #[allow(dead_code)]
    pub(crate) fn composer_shadows(&self) -> Vec<BoxShadow> {
        if self.is_dark {
            vec![
                BoxShadow {
                    color: hsla_from_rgba(0x0000_00BF), // 75% black
                    offset: point(px(0.0), px(14.0)),
                    blur_radius: px(32.0),
                    spread_radius: px(-18.0),
                    inset: false,
                },
                BoxShadow {
                    color: hsla_from_rgba(0xFFFF_FF08), // 3% white highlight
                    offset: point(px(0.0), px(1.0)),
                    blur_radius: px(0.0),
                    spread_radius: px(0.0),
                    inset: true,
                },
            ]
        } else {
            vec![BoxShadow {
                color: hsla_from_rgba(0x0000_000D), // 5% black
                offset: point(px(0.0), px(1.0)),
                blur_radius: px(2.0),
                spread_radius: px(0.0),
                inset: false,
            }]
        }
    }

    /// Popover / menu floating elevation (`shadow-[0_16px_40px_-18px_black/55%]` / `80%`).
    pub(crate) fn popover_shadows(&self) -> Vec<BoxShadow> {
        vec![
            BoxShadow {
                color: hsla_from_rgba(if self.is_dark {
                    0x0000_00CC
                } else {
                    0x0000_008C
                }),
                offset: point(px(0.0), px(if self.is_dark { 18.0 } else { 16.0 })),
                blur_radius: px(if self.is_dark { 44.0 } else { 40.0 }),
                spread_radius: px(-18.0),
                inset: false,
            },
            BoxShadow {
                color: hsla_from_rgba(self.surface_top_highlight),
                offset: point(px(0.0), px(if self.is_dark { -1.0 } else { 1.0 })),
                blur_radius: px(0.0),
                spread_radius: px(0.0),
                inset: true,
            },
        ]
    }

    /// T3 Code `focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring`.
    pub(crate) fn focus_ring_inset(&self) -> Vec<BoxShadow> {
        vec![BoxShadow {
            color: hsla_from_rgba(self.ring),
            offset: point(px(0.0), px(0.0)),
            blur_radius: px(0.0),
            spread_radius: px(2.0),
            inset: true,
        }]
    }

    /// T3 Code `has-focus-visible:ring-[3px] has-focus-visible:ring-inset ring-ring/24`.
    pub(crate) fn input_focus_ring(&self) -> Vec<BoxShadow> {
        vec![BoxShadow {
            color: hsla_from_rgba(with_alpha(self.ring, 0x3D)),
            offset: point(px(0.0), px(0.0)),
            blur_radius: px(0.0),
            spread_radius: px(3.0),
            inset: true,
        }]
    }

    /// T3 Code `light:ring-1 light:ring-inset light:ring-sidebar-border/70`
    /// (intentionally borderless in dark mode).
    pub(crate) fn sidebar_row_selected_ring(&self) -> Vec<BoxShadow> {
        if self.is_dark {
            Vec::new()
        } else {
            vec![BoxShadow {
                color: hsla_from_rgba(with_alpha(self.sidebar_border, 0xB3)),
                offset: point(px(0.0), px(0.0)),
                blur_radius: px(0.0),
                spread_radius: px(1.0),
                inset: true,
            }]
        }
    }
}

/// T3 Code light theme (`:root`, zinc-25 canvas, zinc-50 sidebar, white cards).
pub(crate) const LIGHT: Palette = Palette {
    is_dark: false,

    // zinc-25 (#fcfcfc), zinc-900 (#18181b), white (#ffffff)
    background: 0xFCFC_FCFF,
    foreground: 0x1818_1BFF,
    card: 0xFFFF_FFFF,
    card_foreground: 0x1818_1BFF,
    popover: 0xFFFF_FFFF,
    popover_foreground: 0x1818_1BFF,

    // oklch(0.488 0.217 264) -> #1b4ed8
    primary: 0x1B4E_D8FF,
    primary_foreground: 0xFFFF_FFFF,
    primary_hover: 0x1B4E_D8E6, // 90%

    // zinc-50 (#fafafa), zinc-800 (#27272a), zinc-500 (#71717a), zinc-100 (#f4f4f5)
    secondary: 0xFAFA_FAFF,
    secondary_foreground: 0x2727_2AFF,
    muted: 0xFAFA_FAFF,
    muted_foreground: 0x7171_7AFF,
    placeholder: 0x7171_7AFF,
    accent: 0xF4F4_F5FF,
    accent_foreground: 0x1818_1BFF,

    // mix(zinc-200 55%, zinc-100 45%) -> #ebebed
    message_surface: 0xEBEB_EDFF,
    message_foreground: 0x1818_1BFF,
    // mix(card 90%, background 10%) -> #ffffff
    code_background: 0xFFFF_FFFF,
    code_foreground: 0x1818_1BFF,

    // zinc-200 (#e4e4e7), zinc-300 (#d4d4d8)
    border: 0xE4E4_E7FF,
    input: 0xD4D4_D8FF,
    input_surface: 0xFFFF_FFFF,
    ring: 0x1B4E_D8FF,

    // Sidebar hierarchy
    sidebar: 0xFAFA_FAFF,
    sidebar_foreground: 0x1818_1BFF,
    sidebar_muted_foreground: 0x7171_7AFF,
    sidebar_control_surface: 0xF4F4_F5FF,
    sidebar_row_hover: 0xFCFC_FCFF,
    sidebar_row_active: 0xFFFF_FFFF,
    sidebar_row_selected: 0xFFFF_FFFF,
    sidebar_border: 0xE4E4_E7FF,

    // red-500 / red-700
    error: 0xEF44_44FF,
    error_foreground: 0xB91C_1CFF,
    error_surface: 0xEF44_4414, // 8%
    error_border: 0xEF44_4452,  // 32%

    // amber-500 / amber-700
    warning: 0xF59E_0BFF,
    warning_foreground: 0xB453_09FF,
    warning_surface: 0xF59E_0B14, // 8%
    warning_border: 0xF59E_0B52,  // 32%

    // emerald-500 / emerald-700
    success: 0x10B9_81FF,
    success_foreground: 0x0478_57FF,
    success_surface: 0x10B9_8114, // 8%
    success_border: 0x10B9_8152,  // 32%

    // blue-500 / blue-700
    info: 0x3B82_F6FF,
    info_foreground: 0x1D4E_D8FF,
    info_surface: 0x3B82_F60A, // 4%
    info_border: 0x3B82_F652,  // 32%

    // Highlights & overlays
    control_highlight: 0xFFFF_FF29,     // white / 16%
    control_pressed: 0x0000_0014,       // black / 8%
    surface_top_highlight: 0x0000_000A, // black / 4%
    shadow: 0x0000_000D,                // black / 5%
    backdrop: 0x0000_0040,              // black / 25%
    scrollbar_thumb: 0xD9D9_D9FF,       // rgb(217 217 217)
    scrollbar_thumb_hover: 0xBFBF_BFFF, // rgb(191 191 191)
};

/// T3 Code dark theme (`@variant dark`, true-black `#000` canvas, `#111` raised card/sidebar).
pub(crate) const DARK: Palette = Palette {
    is_dark: true,

    // #000 canvas, neutral-100 (#f5f5f5), mix(neutral-950 97%, white 3%) -> #111111
    background: 0x0000_00FF,
    foreground: 0xF5F5_F5FF,
    card: 0x1111_11FF,
    card_foreground: 0xF5F5_F5FF,
    popover: 0x1111_11FF,
    popover_foreground: 0xF5F5_F5FF,

    // oklch(0.571 0.21 264) -> #346bf1
    primary: 0x346B_F1FF,
    primary_foreground: 0xFFFF_FFFF,
    primary_hover: 0x346B_F1E6, // 90%

    // white/3%, neutral-100, neutral-400 (#a3a3a3), white/4%
    secondary: 0xFFFF_FF08,
    secondary_foreground: 0xF5F5_F5FF,
    muted: 0xFFFF_FF08,
    muted_foreground: 0xA3A3_A3FF,
    placeholder: 0xA3A3_A3FF,
    accent: 0xFFFF_FF0A,
    accent_foreground: 0xF5F5_F5FF,

    // mix(neutral-950 92%, white 8%) -> #1e1e1e
    message_surface: 0x1E1E_1EFF,
    message_foreground: 0xF5F5_F5FF,
    code_background: 0x0F0F_0FFF,
    code_foreground: 0xF5F5_F5FF,

    // white/8%, white/11%
    border: 0xFFFF_FF14,
    input: 0xFFFF_FF1C,
    input_surface: 0xFFFF_FF09, // subtle input/32 feel over black
    ring: 0x346B_F1FF,

    // Sidebar hierarchy (`--sidebar: var(--card)`)
    sidebar: 0x1111_11FF,
    sidebar_foreground: 0xF1F3_F7FF,
    sidebar_muted_foreground: 0xA3A3_A3FF,
    sidebar_control_surface: 0x0A0A_0AFF,
    sidebar_row_hover: 0xFFFF_FF0A,
    sidebar_row_active: 0xFFFF_FF14,
    sidebar_row_selected: 0xFFFF_FF0D,
    sidebar_border: 0xFFFF_FF14,

    // mix(red-500 90%, white 10%) -> #f15757, red-400 (#f87171)
    error: 0xF157_57FF,
    error_foreground: 0xF871_71FF,
    error_surface: 0xF157_5729, // 16%
    error_border: 0xF157_5752,  // 32%

    // amber-500 / amber-400
    warning: 0xF59E_0BFF,
    warning_foreground: 0xFBBF_24FF,
    warning_surface: 0xF59E_0B29, // 16%
    warning_border: 0xF59E_0B52,  // 32%

    // emerald-500 / emerald-400
    success: 0x10B9_81FF,
    success_foreground: 0x34D3_99FF,
    success_surface: 0x10B9_8129, // 16%
    success_border: 0x10B9_8152,  // 32%

    // blue-500 / blue-400
    info: 0x3B82_F6FF,
    info_foreground: 0x60A5_FAFF,
    info_surface: 0x3B82_F614, // 8%
    info_border: 0x3B82_F652,  // 32%

    // Highlights & overlays
    control_highlight: 0xFFFF_FF29,     // white / 16%
    control_pressed: 0x0000_0014,       // black / 8%
    surface_top_highlight: 0xFFFF_FF0F, // white / 6%
    shadow: 0x0000_0040,                // black / 25%
    backdrop: 0x0000_00A6,              // black / 65%
    // Keeps idle thumb > 3:1 (WCAG 1.4.11) on #000 (white/36% -> gray 92).
    scrollbar_thumb: 0xFFFF_FF5C,
    scrollbar_thumb_hover: 0xFFFF_FF73, // white / 45%
};

/// Border radius tokens matching `--radius-*` in T3 Code `index.css`.
pub(crate) struct Radius;
#[allow(dead_code)]
impl Radius {
    pub(crate) const SM: Rems = rem(4.0); // --radius-sm
    pub(crate) const MD: Rems = rem(6.0); // --radius-md
    pub(crate) const LG: Rems = rem(8.0); // --radius-lg / --control-radius
    pub(crate) const XL: Rems = rem(12.0); // --radius-xl
    pub(crate) const X2L: Rems = rem(16.0); // --radius-2xl (composer, dialog)
    pub(crate) const X3L: Rems = rem(20.0); // --radius-3xl
    pub(crate) const FULL: Pixels = px(9999.0);
}

/// Layout and geometry tokens matching `:root` in T3 Code `index.css`.
pub(crate) struct Layout;
#[allow(dead_code)]
impl Layout {
    pub(crate) const TOPBAR_HEIGHT: Rems = rem(52.0);
    pub(crate) const TOPBAR_HEIGHT_COMPACT: Rems = rem(40.0);
    pub(crate) const TITLEBAR_CONTROL_SIZE: Rems = rem(28.0); // 1.75rem (sm:)
    pub(crate) const SIDEBAR_CONTENT_INSET: Rems = rem(8.0);
    pub(crate) const SIDEBAR_CONTROL_GAP: Rems = rem(8.0);
    pub(crate) const SIDEBAR_ROW_INSET: Rems = rem(10.0);
    pub(crate) const FLOATING_CONTENT_INSET: Rems = rem(12.0);
    pub(crate) const WORKSPACE_GUTTER: Rems = rem(20.0); // 1.25rem (sm:)
    pub(crate) const CHAT_CONTENT_MAX_WIDTH: Rems = rem(736.0); // 46rem
    pub(crate) const DETAILS_PANEL_WIDTH: Rems = rem(280.0); // 17.5rem
    pub(crate) const SCROLLBAR_WIDTH: Rems = rem(6.0);
}

/// Type scale tokens matching T3 Code `index.css` `@theme inline`.
pub(crate) struct TypeScale;
#[allow(dead_code)]
impl TypeScale {
    pub(crate) const XS5: Rems = rem(7.0); // --text-5xs
    pub(crate) const XS4: Rems = rem(8.0); // --text-4xs
    pub(crate) const XS3: Rems = rem(10.0); // --text-3xs
    pub(crate) const XS2: Rems = rem(11.0); // --text-2xs
    pub(crate) const XS: Rems = rem(12.0);
    pub(crate) const SM: Rems = rem(14.0);
    pub(crate) const BASE: Rems = rem(16.0);
    pub(crate) const LG: Rems = rem(18.0);
    pub(crate) const XL: Rems = rem(20.0);
    pub(crate) const X2L: Rems = rem(24.0);
    pub(crate) const X3L: Rems = rem(30.0);

    pub(crate) const WEIGHT_NORMAL: FontWeight = FontWeight::NORMAL;
    pub(crate) const WEIGHT_MEDIUM: FontWeight = FontWeight::MEDIUM;
    pub(crate) const WEIGHT_SEMIBOLD: FontWeight = FontWeight::SEMIBOLD;
}

/// Returns a new packed RGBA color with its alpha byte replaced.
#[inline]
pub(crate) const fn with_alpha(color_rgba: u32, alpha: u8) -> u32 {
    (color_rgba & 0xFFFF_FF00) | (alpha as u32)
}

/// Converts packed `0xRRGGBBAA` directly to GPUI `Hsla`.
#[inline]
pub(crate) fn hsla_from_rgba(color: u32) -> Hsla {
    rgba(color).into()
}

/// Alpha-composites `fg` (`0xRRGGBBAA`) over opaque `bg` (`0xRRGGBBAA`).
#[allow(dead_code)]
pub(crate) fn composite_over(fg: u32, bg: u32) -> u32 {
    let fa = (fg & 0xFF) as f32 / 255.0;
    let inv = 1.0 - fa;
    let mix = |shift: u32| -> u32 {
        let fc = ((fg >> shift) & 0xFF) as f32;
        let bc = ((bg >> shift) & 0xFF) as f32;
        (fc * fa + bc * inv).round().clamp(0.0, 255.0) as u32
    };
    (mix(24) << 24) | (mix(16) << 16) | (mix(8) << 8) | 0xFF
}

/// Relative luminance per WCAG 2.1 for an opaque sRGB `0xRRGGBBAA` color.
#[cfg(test)]
fn relative_luminance(color: u32) -> f64 {
    let channel = |shift: u32| -> f64 {
        let s = ((color >> shift) & 0xFF) as f64 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(24) + 0.7152 * channel(16) + 0.0722 * channel(8)
}

/// WCAG contrast ratio between two opaque colors (`>= 1.0`).
#[cfg(test)]
pub(crate) fn contrast_ratio(a: u32, b: u32) -> f64 {
    let l1 = relative_luminance(a);
    let l2 = relative_luminance(b);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_and_light_foregrounds_meet_wcag_aa_on_primary_surfaces() {
        for (name, p) in [("light", &LIGHT), ("dark", &DARK)] {
            assert!(
                contrast_ratio(p.foreground, p.background) >= 7.0,
                "{name} foreground/background contrast too low"
            );
            assert!(
                contrast_ratio(p.card_foreground, p.card) >= 7.0,
                "{name} card text contrast too low"
            );
            assert!(
                contrast_ratio(p.muted_foreground, p.background) >= 4.5,
                "{name} muted text contrast too low"
            );
            assert!(
                contrast_ratio(p.primary_foreground, p.primary) >= 4.5,
                "{name} primary button label contrast too low"
            );
            assert!(
                contrast_ratio(p.sidebar_foreground, p.sidebar) >= 7.0,
                "{name} sidebar text contrast too low"
            );
            assert!(
                contrast_ratio(p.message_foreground, p.message_surface) >= 7.0,
                "{name} user message bubble contrast too low"
            );
        }
    }

    #[test]
    fn dark_scrollbar_thumb_meets_wcag_non_text_contrast_on_black() {
        let thumb_over_black = composite_over(DARK.scrollbar_thumb, DARK.background);
        assert!(contrast_ratio(thumb_over_black, DARK.background) >= 3.0);
    }

    #[test]
    fn theme_mode_toggle_round_trips() {
        assert_eq!(ThemeMode::Dark.toggled(), ThemeMode::Light);
        assert_eq!(ThemeMode::Light.toggled(), ThemeMode::Dark);
        assert!(ThemeMode::Dark.is_dark());
        assert!(!ThemeMode::Light.is_dark());
    }

    #[test]
    fn composite_over_and_with_alpha_preserve_rgb_channels() {
        assert_eq!(with_alpha(0x1B4E_D8FF, 0x80), 0x1B4E_D880);
        assert_eq!(composite_over(0xFFFF_FFFF, 0x0000_00FF), 0xFFFF_FFFF);
        assert_eq!(composite_over(0xFFFF_FF00, 0x1234_56FF), 0x1234_56FF);
    }
}
