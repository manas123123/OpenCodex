//! From-scratch native GPUI frontend for Open Codex.
//!
//! Built using T3 Code (`pingdotgg/t3code` commit
//! `ac5b1a90c1f54f702863aa65dd91047645248774`) as the primary design and
//! interaction reference, while retaining Open Codex's own branding and the
//! existing `crate::codex` backend boundary.
//!
//! Current scope: **M1–M8** (Design system, Shell, Transcript, Composer, Secondary panels, Polish, Motion, Architecture).

pub(crate) mod composer;
pub(crate) mod extensions;
pub(crate) mod gallery;
pub(crate) mod icons;
pub(crate) mod motion;
pub(crate) mod onboarding;
pub(crate) mod overlays;
pub(crate) mod panels;
pub(crate) mod preview;
pub(crate) mod primitives;
pub(crate) mod settings;
pub(crate) mod shell;
pub(crate) mod state;
pub(crate) mod theme;
pub(crate) mod transcript;
pub(crate) mod usage;

use std::borrow::Cow;

use gpui::{App, Result};

pub(crate) use icons::FrontendAssets;

/// Registers the bundled typography (`Inter Variable` + `Geist Mono`) with GPUI.
pub(crate) fn register_fonts(cx: &App) -> Result<()> {
    let fonts = vec![
        Cow::Borrowed(include_bytes!("../../assets/fonts/inter/InterVariable.ttf").as_slice()),
        Cow::Borrowed(
            include_bytes!("../../assets/fonts/inter/InterVariable-Italic.ttf").as_slice(),
        ),
        Cow::Borrowed(include_bytes!("../../assets/fonts/geist/GeistMono-Variable.ttf").as_slice()),
    ];
    cx.text_system().add_fonts(fonts)
}
