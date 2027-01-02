//! Bounded, theme-aware Mermaid diagram rendering and fullscreen modal viewer.
//!
//! Uses `mermaid-rs-renderer = "=0.3.1"` themed directly from Open Codex's
//! active T3 Code palette (`DARK` / `LIGHT`) and rasterized via GPUI's native
//! `svg_renderer().render_single_frame(...)` with an independent bounded LRU
//! cache (max 8 rasters / 24 MiB) keyed by `(source, is_dark)`.
//!
//! References (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/chat/MarkdownCodeBlock.tsx` (`MarkdownCodeBlockFrame`)
//! - `apps/web/src/components/chat/MarkdownMermaidCodeBlock.tsx`
//! - `apps/web/src/components/ui/dialog-styles.ts`

use std::{collections::VecDeque, sync::Arc};

use gpui::{
    AnimationExt, AnyElement, App, Context, Div, Global, ImageCacheError, RenderImage,
    SharedString, Window, div, img, prelude::*, px, rgba,
};

use crate::frontend::{
    icons::Icon,
    motion::{Springs, fade_backdrop, spring_f32, step_in_block},
    primitives::{ButtonSize, ButtonVariant, animated_dialog, button, dialog_surface, icon_button},
    shell::AppShell,
    theme::{FONT_MONO, Palette, Radius, TypeScale, rem, with_alpha},
};

const MAX_SOURCE_BYTES: usize = 8 * 1024;
const CACHE_CAPACITY: usize = 8;
const MAX_CACHE_BYTES: usize = 24 * 1024 * 1024;
const MAX_RASTER_EDGE: f32 = 1600.0;

type CacheKey = (Arc<str>, bool);
type CachedRaster = Result<Arc<RenderImage>, ImageCacheError>;

#[derive(Default)]
struct FrontendDiagramCache(VecDeque<(CacheKey, CachedRaster)>);
impl Global for FrontendDiagramCache {}

/// Builds a `mermaid_rs_renderer::Theme` matched to our active Dark/Light palette.
fn mermaid_theme(is_dark: bool) -> mermaid_rs_renderer::Theme {
    let mut theme = if is_dark {
        mermaid_rs_renderer::Theme::dark()
    } else {
        mermaid_rs_renderer::Theme::modern()
    };
    theme.font_family = "Inter Variable, Segoe UI, sans-serif".into();
    if is_dark {
        theme.background = "#0f0f0f".into();
        theme.primary_color = "#1e1e1e".into();
        theme.primary_text_color = "#f5f5f5".into();
        theme.primary_border_color = "#3a3a3f".into();
        theme.line_color = "#8e8e93".into();
        theme.secondary_color = "#17171a".into();
        theme.tertiary_color = "#111111".into();
        theme.edge_label_background = "#0f0f0f".into();
        theme.cluster_background = "#141416".into();
        theme.cluster_border = "#2c2c30".into();
        theme.text_color = "#f5f5f5".into();
        theme.sequence_actor_fill = "#1e1e1e".into();
        theme.sequence_actor_border = "#3a3a3f".into();
        theme.sequence_actor_line = "#6e6e73".into();
        theme.sequence_note_fill = "#172138".into();
        theme.sequence_note_border = "#346bf1".into();
        theme.sequence_activation_fill = "#18243d".into();
        theme.sequence_activation_border = "#346bf1".into();
    } else {
        theme.background = "#ffffff".into();
        theme.primary_color = "#f4f4f5".into();
        theme.primary_text_color = "#18181b".into();
        theme.primary_border_color = "#d4d4d8".into();
        theme.line_color = "#71717a".into();
        theme.secondary_color = "#fafafa".into();
        theme.tertiary_color = "#fcfcfc".into();
        theme.edge_label_background = "#ffffff".into();
        theme.cluster_background = "#fafafa".into();
        theme.cluster_border = "#e4e4e7".into();
        theme.text_color = "#18181b".into();
        theme.sequence_actor_fill = "#f4f4f5".into();
        theme.sequence_actor_border = "#d4d4d8".into();
        theme.sequence_actor_line = "#a1a1aa".into();
        theme.sequence_note_fill = "#eff6ff".into();
        theme.sequence_note_border = "#1b4ed8".into();
        theme.sequence_activation_fill = "#dbeafe".into();
        theme.sequence_activation_border = "#1b4ed8".into();
    }
    theme
}

fn rasterize(source: &str, is_dark: bool, cx: &App) -> CachedRaster {
    use mermaid_rs_renderer::{
        RenderOptions, compute_layout, measure_svg_dimensions, parse_mermaid_strict, render_svg,
    };
    if source.len() > MAX_SOURCE_BYTES {
        return Err(ImageCacheError::Asset(
            "Mermaid source exceeds 8 KiB preview cap".into(),
        ));
    }
    let options = RenderOptions {
        theme: mermaid_theme(is_dark),
        ..RenderOptions::default()
    };
    let parsed = parse_mermaid_strict(source)
        .map_err(|err| ImageCacheError::Asset(err.to_string().into()))?;
    let layout = compute_layout(&parsed.graph, &options.theme, &options.layout);
    let dims = measure_svg_dimensions(&layout, &options.layout, None);
    let edge = dims.width.max(dims.height);
    if !dims.width.is_finite() || !dims.height.is_finite() || dims.width < 1.0 || dims.height < 1.0
    {
        return Err(ImageCacheError::Asset("Invalid Mermaid dimensions".into()));
    }
    let scale = (MAX_RASTER_EDGE / edge).min(1.0);
    let svg_markup = render_svg(&layout, &options.theme, &options.layout);
    cx.svg_renderer()
        .render_single_frame(svg_markup.as_bytes(), scale)
        .map_err(Into::into)
}

fn cached_image(source: Arc<str>, is_dark: bool) -> gpui::Img {
    img(move |window: &mut Window, cx: &mut App| {
        let key: CacheKey = (source.clone(), is_dark);
        let cache = &mut cx.default_global::<FrontendDiagramCache>().0;
        if let Some(pos) = cache.iter().position(|(existing, _)| existing == &key) {
            let entry = cache.remove(pos).unwrap();
            let result = entry.1.clone();
            cache.push_back(entry);
            return Some(result);
        }
        let result = rasterize(&source, is_dark, cx);
        let entry_bytes = |entry: &CachedRaster| {
            entry
                .as_ref()
                .ok()
                .and_then(|image| image.as_bytes(0))
                .map_or(0, <[u8]>::len)
        };
        let entries = &mut cx.default_global::<FrontendDiagramCache>().0;
        let mut total =
            entry_bytes(&result) + entries.iter().map(|(_, r)| entry_bytes(r)).sum::<usize>();
        let mut evicted = Vec::new();
        while entries.len() >= CACHE_CAPACITY || total > MAX_CACHE_BYTES {
            let Some((_, old)) = entries.pop_front() else {
                break;
            };
            total = total.saturating_sub(entry_bytes(&old));
            if let Ok(image) = old {
                evicted.push(image);
            }
        }
        entries.push_back((key, result.clone()));
        for image in evicted {
            cx.drop_image(image, Some(window));
        }
        Some(result)
    })
}

/// Validates Mermaid syntax strictly (cached so render frames never re-parse unchanged diagrams).
pub(crate) fn is_valid_mermaid(source: &str) -> bool {
    use std::{
        cell::RefCell,
        collections::HashMap,
        hash::{Hash, Hasher},
    };
    if source.len() > MAX_SOURCE_BYTES {
        return false;
    }
    thread_local! {
        static CACHE: RefCell<HashMap<u64, bool>> = RefCell::new(HashMap::new());
    }
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    source.len().hash(&mut hasher);
    source.hash(&mut hasher);
    let key = hasher.finish();
    if let Some(cached) = CACHE.with(|c| c.borrow().get(&key).copied()) {
        return cached;
    }
    let valid = mermaid_rs_renderer::parse_mermaid_strict(source).is_ok();
    CACHE.with(|c| {
        let mut map = c.borrow_mut();
        if map.len() >= 128 {
            map.clear();
        }
        map.insert(key, valid);
    });
    valid
}

/// Renders a Mermaid fence inside T3 Code's `MarkdownCodeBlockFrame` with
/// Diagram/Source toggle, Copy source, and Expand modal button.
pub(crate) fn inline_mermaid_card(
    block_id: String,
    source: &str,
    show_source: bool,
    copied: bool,
    p: &Palette,
    reduced_motion: bool,
    cx: &mut Context<AppShell>,
) -> Div {
    let valid = is_valid_mermaid(source);
    let render_source = show_source || !valid;
    let id_toggle = block_id.clone();
    let id_copy = block_id.clone();
    let src_copy = source.to_owned();
    let src_expand = source.to_owned();
    let frame_bg = if p.is_dark {
        p.input_surface
    } else {
        p.secondary
    };
    let frame_border = if p.is_dark {
        0x0000_0000
    } else {
        with_alpha(p.border, 0xB3)
    };

    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(rem(8.0))
        .pt(rem(6.0))
        .pr(rem(6.0))
        .pb(rem(4.0))
        .pl(rem(12.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(rem(6.0))
                .font_family(FONT_MONO)
                .text_size(TypeScale::XS2)
                .text_color(rgba(p.muted_foreground))
                .child("mermaid")
                .when(!valid, |d| {
                    d.child(
                        div()
                            .text_color(rgba(p.warning_foreground))
                            .child("· syntax fallback"),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(2.0))
                .when(valid, |row| {
                    row.child(
                        button(
                            SharedString::from(format!("mmd-toggle:{block_id}")),
                            p,
                            ButtonVariant::GhostMuted,
                            ButtonSize::Micro,
                            Some(if show_source { "Diagram" } else { "Source" }),
                            Some(if show_source { Icon::Eye } else { Icon::Code }),
                            false,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.transcript_view.toggle_mermaid_source(&id_toggle);
                            cx.notify();
                        })),
                    )
                    .child(
                        icon_button(
                            SharedString::from(format!("mmd-expand:{block_id}")),
                            p,
                            ButtonVariant::GhostMuted,
                            ButtonSize::IconXs,
                            Icon::Maximize2,
                            "Expand diagram",
                            false,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.transcript_view.open_mermaid_modal(src_expand.clone());
                            cx.notify();
                        })),
                    )
                })
                .child(
                    icon_button(
                        SharedString::from(format!("mmd-copy:{block_id}")),
                        p,
                        ButtonVariant::GhostMuted,
                        ButtonSize::IconXs,
                        if copied { Icon::Check } else { Icon::Copy },
                        "Copy Mermaid source",
                        false,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.copy_text_with_feedback(id_copy.clone(), src_copy.clone(), cx);
                    })),
                ),
        );

    let body = if render_source {
        div()
            .px(rem(12.0))
            .py(rem(10.0))
            .font_family(FONT_MONO)
            .text_size(TypeScale::XS)
            .text_color(rgba(p.code_foreground))
            .child(source.to_owned())
            .into_any_element()
    } else {
        let src_arc: Arc<str> = Arc::from(source);
        div()
            .m(rem(6.0))
            .p(rem(12.0))
            .rounded(Radius::MD)
            .bg(rgba(p.code_background))
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .child(
                cached_image(src_arc, p.is_dark)
                    .max_w_full()
                    .max_h(rem(320.0))
                    .object_fit(gpui::ObjectFit::Contain),
            )
            .into_any_element()
    };

    div()
        .my(rem(10.0))
        .w_full()
        .overflow_hidden()
        .rounded(Radius::LG)
        .border_1()
        .border_color(rgba(frame_border))
        .bg(rgba(frame_bg))
        .child(header)
        .child(step_in_block(
            SharedString::from(format!("mmd-body:{block_id}:{render_source}")),
            body,
            4.0,
            reduced_motion,
        ))
}

/// Fullscreen modal viewer for inspecting a Mermaid diagram matching the active
/// app theme, with zoom/fit/copy/Escape controls.
pub(crate) fn mermaid_modal(
    shell: &AppShell,
    p: &Palette,
    cx: &mut Context<AppShell>,
) -> Option<AnyElement> {
    let source = shell.transcript_view.modal_mermaid.clone()?;
    let zoom = shell.transcript_view.modal_zoom_percent;
    let rm = shell.state.prefs.reduced_motion;
    let copied = shell.transcript_view.copied_id.as_deref() == Some("mmd-modal");
    let src_copy = source.clone();
    let src_arc: Arc<str> = Arc::from(source);
    let height_px = (440.0 * f32::from(zoom) / 100.0).clamp(220.0, 1100.0);

    let modal_card = dialog_surface(p)
        .id("mermaid-modal-card")
        .occlude()
        .w(rem(860.0))
        .max_w(gpui::relative(0.92))
        .max_h(gpui::relative(0.88))
        .overflow_hidden()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px(rem(16.0))
                .py(rem(12.0))
                .border_b_1()
                .border_color(rgba(p.border))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(rem(8.0))
                        .text_size(TypeScale::SM)
                        .font_weight(TypeScale::WEIGHT_SEMIBOLD)
                        .child("Mermaid diagram")
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .text_size(TypeScale::XS)
                                .text_color(rgba(p.muted_foreground))
                                .child(format!("{zoom}%")),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(rem(4.0))
                        .child(
                            icon_button(
                                "mmd-zoom-out",
                                p,
                                ButtonVariant::Ghost,
                                ButtonSize::IconXs,
                                Icon::ZoomOut,
                                "Zoom out",
                                zoom <= 50,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.transcript_view.adjust_modal_zoom(-25);
                                cx.notify();
                            })),
                        )
                        .child(
                            button(
                                "mmd-zoom-fit",
                                p,
                                ButtonVariant::Ghost,
                                ButtonSize::Xs,
                                Some("Fit"),
                                None,
                                zoom == 100,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.transcript_view.modal_zoom_percent = 100;
                                cx.notify();
                            })),
                        )
                        .child(
                            icon_button(
                                "mmd-zoom-in",
                                p,
                                ButtonVariant::Ghost,
                                ButtonSize::IconXs,
                                Icon::ZoomIn,
                                "Zoom in",
                                zoom >= 250,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.transcript_view.adjust_modal_zoom(25);
                                cx.notify();
                            })),
                        )
                        .child(
                            button(
                                "mmd-modal-copy",
                                p,
                                ButtonVariant::Outline,
                                ButtonSize::Xs,
                                Some(if copied { "Copied" } else { "Copy source" }),
                                Some(if copied { Icon::Check } else { Icon::Copy }),
                                false,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.copy_text_with_feedback(
                                        "mmd-modal".into(),
                                        src_copy.clone(),
                                        cx,
                                    );
                                },
                            )),
                        )
                        .child(
                            icon_button(
                                "mmd-modal-close",
                                p,
                                ButtonVariant::Ghost,
                                ButtonSize::IconXs,
                                Icon::X,
                                "Close viewer",
                                false,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.transcript_view.modal_mermaid = None;
                                cx.notify();
                            })),
                        ),
                ),
        )
        .child(
            div()
                .id("mermaid-modal-viewport")
                .flex_1()
                .overflow_scroll()
                .p(rem(20.0))
                .bg(rgba(p.code_background))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            cached_image(src_arc, p.is_dark)
                                .size_full()
                                .object_fit(gpui::ObjectFit::Contain),
                        )
                        .with_spring(
                            "mmd-modal-zoom",
                            spring_f32(Springs::SNAPPY, height_px, rm),
                            |el, h| el.h(rem(h.max(100.0))),
                        ),
                ),
        );

    let backdrop = div()
        .id("mermaid-modal-backdrop")
        .occlude()
        .absolute()
        .inset_0()
        .bg(rgba(p.backdrop))
        .on_click(cx.listener(|this, _, _, cx| {
            this.transcript_view.modal_mermaid = None;
            cx.notify();
        }));

    let overlay = div()
        .id("mermaid-modal-layer")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .child(fade_backdrop("anim-mermaid-backdrop", backdrop, rm))
        .child(animated_dialog("anim-mermaid-modal", modal_card, rm));

    Some(overlay.into_any_element())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mermaid_validator_accepts_flowchart_and_rejects_oversized_or_broken() {
        assert!(is_valid_mermaid("flowchart LR\n  A[UI] --> B[Codex]"));
        assert!(!is_valid_mermaid(&"A".repeat(MAX_SOURCE_BYTES + 1)));
    }

    #[test]
    fn mermaid_theme_follows_dark_and_light_app_palettes() {
        let dark = mermaid_theme(true);
        assert_eq!(dark.background, "#0f0f0f");
        assert_eq!(dark.primary_text_color, "#f5f5f5");
        assert_eq!(dark.primary_color, "#1e1e1e");

        let light = mermaid_theme(false);
        assert_eq!(light.background, "#ffffff");
        assert_eq!(light.primary_text_color, "#18181b");
        assert_eq!(light.primary_color, "#f4f4f5");
    }
}
