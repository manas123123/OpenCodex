//! Embedded Lucide icon catalog (ISC) and zero-I/O GPUI `AssetSource`.
//!
//! Icon set mirrors the `lucide-react` glyphs used by T3 Code
//! (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`).
//! All SVGs are compiled into the binary and rasterized as monochrome alpha
//! masks tinted with the caller's color.

use std::borrow::Cow;

use gpui::{AssetSource, IntoElement, Rems, Result, SharedString, Svg, div, prelude::*, rgb, svg};

use super::theme::{Palette, Radius, rem};

macro_rules! define_icons {
    ($($variant:ident => $file:literal),* $(,)?) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
        #[allow(dead_code)]
        pub(crate) enum Icon {
            $($variant,)*
        }

        #[allow(dead_code)]
        impl Icon {
            pub(crate) const ALL: &'static [Icon] = &[
                $(Icon::$variant,)*
            ];

            pub(crate) const fn path(self) -> &'static str {
                match self {
                    $(Self::$variant => concat!("icons/lucide/", $file, ".svg"),)*
                }
            }

            pub(crate) const fn bytes(self) -> &'static [u8] {
                match self {
                    $(Self::$variant => include_bytes!(concat!("../../assets/icons/lucide/", $file, ".svg")),)*
                }
            }

            pub(crate) const fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $file,)*
                }
            }
        }

        pub(super) fn lookup_asset(path: &str) -> Option<&'static [u8]> {
            match path {
                $(concat!("icons/lucide/", $file, ".svg") => Some(include_bytes!(concat!("../../assets/icons/lucide/", $file, ".svg"))),)*
                _ => None,
            }
        }
    };
}

define_icons! {
    Plus => "plus",
    Search => "search",
    X => "x",
    Check => "check",
    Minus => "minus",
    ChevronDown => "chevron-down",
    ChevronRight => "chevron-right",
    ChevronLeft => "chevron-left",
    ChevronUp => "chevron-up",
    ChevronsUpDown => "chevrons-up-down",
    PanelLeft => "panel-left",
    PanelLeftClose => "panel-left-close",
    PanelRight => "panel-right",
    SquarePen => "square-pen",
    ListFilter => "list-filter",
    ChartNoAxesColumn => "chart-no-axes-column",
    ArrowLeft => "arrow-left",
    ArrowRight => "arrow-right",
    Terminal => "terminal",
    Folder => "folder",
    FolderOpen => "folder-open",
    MessageSquare => "message-square",
    Pin => "pin",
    Archive => "archive",
    Pencil => "pencil",
    Trash => "trash-2",
    Settings => "settings",
    Sun => "sun",
    Moon => "moon",
    Monitor => "monitor",
    ArrowUp => "arrow-up",
    ArrowDown => "arrow-down",
    Square => "square",
    Paperclip => "paperclip",
    Image => "image",
    Copy => "copy",
    FileText => "file-text",
    FileDiff => "file-diff",
    GitBranch => "git-branch",
    GitCompare => "git-compare",
    Shield => "shield",
    ShieldAlert => "shield-alert",
    Lock => "lock",
    CircleAlert => "circle-alert",
    TriangleAlert => "triangle-alert",
    CircleCheck => "circle-check",
    Info => "info",
    LoaderCircle => "loader-circle",
    Ellipsis => "ellipsis",
    ExternalLink => "external-link",
    RefreshCw => "refresh-cw",
    Sparkles => "sparkles",
    Plug => "plug",
    Cpu => "cpu",
    Gauge => "gauge",
    Minimize2 => "minimize-2",
    Maximize2 => "maximize-2",
    CornerDownLeft => "corner-down-left",
    Code => "code",
    Eye => "eye",
    ZoomIn => "zoom-in",
    ZoomOut => "zoom-out",
    Wrench => "wrench",
    Globe => "globe",
}

/// Embedded asset source serving bundled Lucide SVGs with zero filesystem I/O.
#[derive(Default)]
pub(crate) struct FrontendAssets;

impl AssetSource for FrontendAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(lookup_asset(path).map(Cow::Borrowed))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        if path.is_empty() || path == "icons" || path == "icons/lucide" {
            Ok(Icon::ALL
                .iter()
                .map(|icon| SharedString::from(icon.path()))
                .collect())
        } else {
            Ok(Vec::new())
        }
    }
}

/// Creates a monochrome Lucide SVG icon sized in `Rems` and tinted explicitly.
///
/// GPUI skips painting SVGs whose `text_color` is unset, so callers always pass
/// a concrete RGBA color.
pub(crate) fn icon(which: Icon, size: Rems, color: u32) -> Svg {
    svg()
        .path(which.path())
        .size(size)
        .flex_shrink_0()
        .text_color(gpui::rgba(color))
}

/// Open Codex's own geometric mark (no T3 Code branding or trademarks).
pub(crate) fn brand_mark(size_px: f32, palette: &Palette) -> impl IntoElement {
    let dot = (size_px * 0.34).max(4.0);
    div()
        .size(rem(size_px))
        .flex_shrink_0()
        .rounded(Radius::MD)
        .bg(rgb(palette.card >> 8))
        .border_1()
        .border_color(gpui::rgba(palette.border))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .size(rem(dot))
                .rounded(Radius::FULL)
                .bg(gpui::rgba(palette.primary)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_embedded_and_contains_valid_svg_root() {
        assert_eq!(Icon::ALL.len(), 64);
        let assets = FrontendAssets;
        for &ic in Icon::ALL {
            let loaded = assets
                .load(ic.path())
                .expect("asset lookup succeeds")
                .expect("icon bytes present");
            assert_eq!(loaded.as_ref(), ic.bytes());
            let text = std::str::from_utf8(&loaded).expect("valid utf-8 svg");
            assert!(text.contains("<svg"), "{} missing <svg", ic.name());
            assert!(
                text.contains("viewBox=\"0 0 24 24\""),
                "{} bad viewBox",
                ic.name()
            );
            assert!(
                text.contains("stroke=\"currentColor\""),
                "{} missing currentColor",
                ic.name()
            );
        }
    }

    #[test]
    fn asset_source_lists_all_icons_and_returns_none_for_unknown() {
        let assets = FrontendAssets;
        assert_eq!(assets.list("icons/lucide").unwrap().len(), Icon::ALL.len());
        assert!(
            assets
                .load("icons/lucide/does-not-exist.svg")
                .unwrap()
                .is_none()
        );
    }
}
