use std::{collections::VecDeque, sync::Arc};

use gpui::{
    App, ClipboardItem, Context, CursorStyle, Global, MouseButton, Pixels, Point, Render,
    RenderImage, Role, ScrollHandle, Stateful, StyledImage, WeakEntity, Window, div, img,
    prelude::*, px, rgb, rgba,
};

use crate::ui::{
    components::{button, on_activate},
    design::{Colors, ui_size},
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
    let edge = dimensions.width.max(dimensions.height);
    if !dimensions.width.is_finite()
        || !dimensions.height.is_finite()
        || dimensions.width < 1.
        || dimensions.height < 1.
    {
        return Err(gpui::ImageCacheError::Asset(
            "Invalid diagram dimensions".into(),
        ));
    }
    let scale = (MAX_RASTER_EDGE / edge).min(1.);
    let svg = render_svg(&layout, &options.theme, &options.layout);
    cx.svg_renderer()
        .render_single_frame(svg.as_bytes(), scale)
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

pub(super) fn inline(
    id: gpui::ElementId,
    source: Arc<str>,
    colors: Colors,
    view: WeakEntity<super::AppPreview>,
) -> gpui::AnyElement {
    let viewer_source = source.clone();
    div()
        .id(id)
        .relative()
        .w_full()
        .min_w_0()
        .overflow_hidden()
        .rounded_lg()
        .bg(rgb(colors.code))
        .child(
            on_activate(
                div()
                    .id("open-diagram")
                    .role(Role::Button)
                    .aria_label("Open Mermaid diagram")
                    .focusable()
                    .tab_stop(true)
                    .cursor_pointer(),
                move |_, window, cx| {
                    let owner = view.clone();
                    let source = viewer_source.clone();
                    let _ = view.update(cx, |this, cx| {
                        this.diagram = Some(cx.new(|_| Viewer::new(source, owner, colors)));
                        this.transcript_focus.focus(window, cx);
                        cx.notify();
                    });
                },
            )
            .child(
                image(source.clone())
                    .w_full()
                    .max_h(ui_size(500.))
                    .with_fallback(move || {
                        div()
                            .w_full()
                            .h(ui_size(38.))
                            .px_3()
                            .flex()
                            .items_center()
                            .text_size(ui_size(12.))
                            .text_color(rgb(colors.secondary_text))
                            .child("Diagram unavailable · Open source")
                            .into_any_element()
                    }),
            ),
        )
        .child(copy_source(source, colors).absolute().top_1().right_1())
        .into_any_element()
}

fn copy_source(source: Arc<str>, colors: Colors) -> Stateful<gpui::Div> {
    let sheet = || {
        div()
            .absolute()
            .size(ui_size(10.))
            .rounded_sm()
            .border_1()
            .border_color(rgb(colors.secondary_text))
    };
    on_activate(
        button("copy-diagram-source", "", colors, false)
            .aria_label("Copy Mermaid source")
            .debug_selector(|| "copy-mermaid-source".into())
            .occlude()
            .size(ui_size(30.))
            .px_0()
            .child(
                div()
                    .relative()
                    .size(ui_size(14.))
                    .child(sheet().top_0().right_0())
                    .child(sheet().bottom_0().left_0().bg(rgb(colors.raised))),
            )
            .tooltip(move |_, cx| cx.new(|_| CopySourceHint(colors)).into()),
        move |_, _, cx| {
            cx.stop_propagation();
            cx.write_to_clipboard(ClipboardItem::new_string(source.to_string()));
        },
    )
}

struct CopySourceHint(Colors);

impl Render for CopySourceHint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .text_size(ui_size(12.))
            .bg(rgb(self.0.raised))
            .text_color(rgb(self.0.text))
            .child("Copy Mermaid source")
    }
}

pub(super) struct Viewer {
    owner: WeakEntity<super::AppPreview>,
    colors: Colors,
    source: Arc<str>,
    zoom: f32,
    scroll: ScrollHandle,
    pan: Option<(Point<Pixels>, Point<Pixels>)>,
    show_source: bool,
}

impl Viewer {
    fn new(source: Arc<str>, owner: WeakEntity<super::AppPreview>, colors: Colors) -> Self {
        Self {
            owner,
            colors,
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
        let scale = window.rem_size() / px(crate::ui::design::BASE_REM);
        let source = self.source.clone();
        let colors = self.colors;
        let owner = self.owner.clone();
        div().id("diagram-overlay").role(Role::Dialog).aria_label("Mermaid diagram")
            .occlude().absolute().inset_0().p_6()
            .flex().items_center().justify_center().bg(rgba(0x000000aa))
            .child(div().size_full().max_w(ui_size(1100.)).max_h(ui_size(820.))
            .rounded_lg().border_1().border_color(rgb(colors.border)).overflow_hidden()
            .flex().flex_col().font_family("Inter").text_color(rgb(colors.text)).bg(rgb(colors.content))
            .child(div().flex().items_center().gap_2().p_3()
                .child(on_activate(button("diagram-fit", "Fit", colors, false), cx.listener(|this, _, _, cx| {
                    this.zoom = 1.;
                    this.scroll.set_offset(gpui::point(px(0.), px(0.)));
                    cx.notify();
                })))
                .child(on_activate(button("diagram-smaller", "−", colors, false).aria_label("Zoom diagram out"), cx.listener(|this, _, _, cx| {
                    this.zoom = (this.zoom / 1.25).max(1.);
                    cx.notify();
                })))
                .child(on_activate(button("diagram-larger", "+", colors, false).aria_label("Zoom diagram in"), cx.listener(|this, _, _, cx| {
                    this.zoom = (this.zoom * 1.25).min(4.);
                    cx.notify();
                })))
                .child(on_activate(button("diagram-source", if self.show_source { "Diagram" } else { "Source" }, colors, false),
                    cx.listener(|this, _, _, cx| {
                        this.show_source = !this.show_source;
                        this.scroll.set_offset(gpui::point(px(0.), px(0.)));
                        cx.notify();
                    })))
                .child(copy_source(source.clone(), colors))
                .child(div().flex_1())
                .child(on_activate(button("close-diagram", "Close", colors, false)
                    .aria_label("Close diagram"), move |_, _, cx| {
                        let _ = owner.update(cx, |this, cx| { this.diagram = None; cx.notify(); });
                    })))
            .child(div().id("diagram-viewport").role(Role::Group)
                .aria_label(if self.show_source {
                    "Mermaid source".to_owned()
                } else {
                    format!("Diagram zoom {} percent", (self.zoom * 100.).round())
                })
                .flex_1().min_h(px(0.)).overflow_scroll()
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
                        .w((viewport.width.min(px(1100.) * scale) - px(52.) * scale).max(px(1.)) * self.zoom)
                        .h((viewport.height.min(px(820.) * scale) - px(100.) * scale).max(px(1.)) * self.zoom)
                        .with_fallback(|| div().p_4().child("This diagram could not be rendered. Open Source to inspect it.").into_any_element())))
                .when(self.show_source, |area| {
                    let source = gpui::SharedString::from(source.as_ref());
                    area.child(div().id("diagram-source-text").role(Role::Label)
                        .aria_value(source.clone()).p_4().font_family("Ioskeley Mono")
                        .child(source))
                })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{codex::Client, ui::design::DARK};

    #[gpui::test]
    fn diagram_raster_copy_and_escape_use_the_existing_viewer(cx: &mut gpui::TestAppContext) {
        const SOURCE: &str = "flowchart LR\n    A --> B";
        cx.read(|cx| {
            assert!(raster(SOURCE, cx).is_ok());
            assert!(raster("invalid diagram", cx).is_err());
        });
        let (app, cx) = cx.add_window_view(|window, cx| {
            let mut app = super::super::AppPreview::with_client(window, Client::disconnected(), cx);
            let owner = cx.weak_entity();
            app.diagram = Some(cx.new(|_| Viewer::new(SOURCE.into(), owner, DARK)));
            window.focus(&app.transcript_focus, cx);
            app
        });
        let copy = cx.debug_bounds("copy-mermaid-source").unwrap().center();
        cx.simulate_click(copy, gpui::Modifiers::default());
        assert_eq!(
            cx.read_from_clipboard()
                .and_then(|item| item.text())
                .as_deref(),
            Some(SOURCE)
        );
        cx.simulate_keystrokes("escape");
        assert!(cx.read(|cx| app.read(cx).diagram.is_none()));
    }
}
