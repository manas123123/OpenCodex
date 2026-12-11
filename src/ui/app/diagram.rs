use std::{collections::VecDeque, sync::Arc};

use gpui::{
    App, AppContext, Bounds, Context, CursorStyle, Global, Image, ImageFormat, MouseButton, Pixels,
    Point, Render, RenderImage, ScrollHandle, StyledImage, TaskExt, Window, WindowBounds,
    WindowOptions, div, img, prelude::*, px, rgb, size,
};

use crate::ui::{
    components::button,
    design::{Colors, DARK, ui_size},
};

pub(super) const MAX_SOURCE_BYTES: usize = 8 * 1024;
const PREVIEW_CACHE_SIZE: usize = 8;
const MAX_CACHE_BYTES: usize = 24 * 1024 * 1024;
const MAX_RASTER_EDGE: f32 = 1800.;

type Raster = Result<Arc<RenderImage>, gpui::ImageCacheError>;

/// Caches decoded diagrams, including failures, independently of transcript length.
#[derive(Default)]
struct DiagramCache(VecDeque<(Arc<str>, Raster)>);
impl Global for DiagramCache {}

fn raster(source: &str, cx: &App) -> Raster {
    use mermaid_rs_renderer::{
        RenderOptions, compute_layout, measure_svg_dimensions, parse_mermaid_strict, render_svg,
    };
    let options = RenderOptions::default();
    let parsed = parse_mermaid_strict(source)
        .map_err(|error| gpui::ImageCacheError::Asset(error.to_string().into()))?;
    let layout = compute_layout(&parsed.graph, &options.theme, &options.layout);
    let dimensions = measure_svg_dimensions(&layout, &options.layout, None);
    if !(1. ..=MAX_RASTER_EDGE).contains(&dimensions.width)
        || !(1. ..=MAX_RASTER_EDGE).contains(&dimensions.height)
    {
        return Err(gpui::ImageCacheError::Asset(
            "Diagram is too large to render".into(),
        ));
    }
    let svg = render_svg(&layout, &options.theme, &options.layout);
    Image::from_bytes(ImageFormat::Svg, svg.into_bytes())
        .to_image_data(cx.svg_renderer())
        .map_err(Into::into)
}

fn image(source: Arc<str>) -> gpui::Img {
    img(move |window: &mut Window, cx: &mut App| {
        let cache = &mut cx.default_global::<DiagramCache>().0;
        if let Some(index) = cache.iter().position(|(key, _)| key == &source) {
            let entry = cache.remove(index).unwrap();
            let result = entry.1.clone();
            cache.push_back(entry);
            return Some(result);
        }
        let result = raster(&source, cx);
        let bytes = |entry: &Raster| {
            entry
                .as_ref()
                .ok()
                .and_then(|image| image.as_bytes(0))
                .map_or(0, <[u8]>::len)
        };
        let entries = &mut cx.default_global::<DiagramCache>().0;
        let mut total =
            bytes(&result) + entries.iter().map(|(_, image)| bytes(image)).sum::<usize>();
        let mut evicted = Vec::new();
        while entries.len() >= PREVIEW_CACHE_SIZE || total > MAX_CACHE_BYTES {
            let Some((_, old)) = entries.pop_front() else {
                break;
            };
            total -= bytes(&old);
            if let Ok(image) = old {
                evicted.push(image);
            }
        }
        entries.push_back((source.clone(), result.clone()));
        for image in evicted {
            cx.drop_image(image, Some(window));
        }
        Some(result)
    })
}

pub(super) fn inline(id: gpui::ElementId, source: Arc<str>, colors: Colors) -> gpui::AnyElement {
    // In an error view the same source remains available in the code area.
    let source_for_error = source.clone();
    let viewer_source = source.clone();
    div()
        .id(id)
        .w_full()
        .min_w_0()
        .rounded_lg()
        .bg(rgb(colors.code))
        .cursor_pointer()
        .on_click(move |_, _, cx| {
            let source = viewer_source.clone();
            let bounds = Bounds::centered(None, size(px(960.), px(720.)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                move |window, cx| {
                    window.set_window_title("OpenCodex · Mermaid diagram");
                    cx.new(|_| Viewer::new(source))
                },
            )
            .detach_and_log_err(cx);
        })
        .child(
            image(source)
                .w_full()
                .max_h(ui_size(500.))
                .with_fallback(move || {
                    div()
                        .w_full()
                        .p_3()
                        .font_family("Ioskeley Mono")
                        .text_size(ui_size(12.))
                        .child(gpui::SharedString::from(source_for_error.as_ref()))
                        .into_any_element()
                }),
        )
        .into_any_element()
}

struct Viewer {
    source: Arc<str>,
    zoom: f32,
    scroll: ScrollHandle,
    pan: Option<(Point<Pixels>, Point<Pixels>)>,
    show_source: bool,
}

impl Viewer {
    fn new(source: Arc<str>) -> Self {
        Self {
            source,
            zoom: 1.,
            scroll: ScrollHandle::new(),
            pan: None,
            show_source: false,
        }
    }
}

impl Render for Viewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let source = self.source.clone();
        div().size_full().flex().flex_col().font_family("Inter").text_color(rgb(DARK.text)).bg(rgb(DARK.content))
            .child(div().flex().items_center().gap_2().p_3()
                .child(button("diagram-fit", "Fit", DARK, false).on_click(cx.listener(|this, _, _, cx| {
                    this.zoom = 1.;
                    this.scroll.set_offset(gpui::point(px(0.), px(0.)));
                    cx.notify();
                })))
                .child(button("diagram-smaller", "−", DARK, false).on_click(cx.listener(|this, _, _, cx| {
                    this.zoom = (this.zoom / 1.25).max(1.);
                    cx.notify();
                })))
                .child(button("diagram-larger", "+", DARK, false).on_click(cx.listener(|this, _, _, cx| {
                    this.zoom = (this.zoom * 1.25).min(4.);
                    cx.notify();
                })))
                .child(button("diagram-source", if self.show_source { "Diagram" } else { "Source" }, DARK, false)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_source = !this.show_source;
                        this.scroll.set_offset(gpui::point(px(0.), px(0.)));
                        cx.notify();
                    }))))
            .child(div().id("diagram-viewport").flex_1().min_h(px(0.)).overflow_scroll()
                .track_scroll(&self.scroll)
                .when(!self.show_source, |area| area.cursor(CursorStyle::OpenHand)
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, event: &gpui::MouseDownEvent, _, _| {
                        this.pan = Some((event.position, this.scroll.offset()));
                    }))
                    .on_mouse_move(cx.listener(|this, event: &gpui::MouseMoveEvent, window, _| {
                        if let Some((anchor, offset)) = this.pan {
                            this.scroll.set_offset(offset + (event.position - anchor));
                            window.refresh();
                        }
                    }))
                    .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, _| this.pan = None))
                    .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _, _, _| this.pan = None))
                    .child(image(source.clone())
                        .w((viewport.width - px(12.)).max(px(1.)) * self.zoom)
                        .h((viewport.height - px(58.)).max(px(1.)) * self.zoom)
                        .with_fallback(|| div().p_4().child("This diagram could not be rendered. Open Source to inspect it.").into_any_element())))
                .when(self.show_source, |area| area.child(div().p_4().font_family("Ioskeley Mono")
                    .child(gpui::SharedString::from(source.as_ref())))))
    }
}
