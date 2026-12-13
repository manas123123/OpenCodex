use std::f32::consts::{PI, TAU};

use gpui::{
    Bounds, Div, FontWeight, PathBuilder, Pixels, Window, canvas, div, point, prelude::*, px,
    relative, rgb,
};

use crate::ui::design::{Colors, ui_size};

pub(super) struct ChartColors {
    pub input: u32,
    pub cached: u32,
    pub output: u32,
    pub warning: u32,
}

impl ChartColors {
    pub fn theme(dark: bool) -> Self {
        if dark {
            Self {
                input: 0x9CB8FF,
                cached: 0xBFABFA,
                output: 0x6AD4B8,
                warning: 0xE9BD7B,
            }
        } else {
            Self {
                input: 0x3D61B8,
                cached: 0x7656AC,
                output: 0x1C806C,
                warning: 0x925719,
            }
        }
    }
}

pub(super) fn bar(
    segments: impl IntoIterator<Item = (f64, u32)>,
    thickness: f32,
    colors: Colors,
) -> Div {
    div()
        .h(ui_size(thickness))
        .w_full()
        .flex()
        .overflow_hidden()
        .rounded_full()
        .bg(rgb(colors.hover))
        .children(
            segments
                .into_iter()
                .filter(|(fraction, _)| *fraction > 0.)
                .map(|(fraction, ink)| {
                    div()
                        .h_full()
                        .flex_none()
                        .w(relative(fraction as f32))
                        .bg(rgb(ink))
                }),
        )
}

pub(super) fn ring(
    fraction: f64,
    label: String,
    description: String,
    ink: u32,
    colors: Colors,
) -> impl IntoElement {
    div()
        .id("context-capacity")
        .role(gpui::Role::ProgressIndicator)
        .aria_label("Latest context as a share of model capacity")
        .aria_value(description)
        .aria_numeric_value(fraction * 100.)
        .relative()
        .size(ui_size(70.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(
            canvas(
                |bounds, _, _| bounds,
                move |bounds, _, window, _| {
                    let stroke = bounds.size.width * 0.073;
                    paint_arc(window, bounds, stroke, 1., colors.hover);
                    if fraction > 0. {
                        paint_arc(window, bounds, stroke, fraction as f32, ink);
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
        .child(
            div()
                .text_size(ui_size(15.))
                .font_family("Geist Mono")
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(colors.text))
                .child(label),
        )
}

fn paint_arc(window: &mut Window, bounds: Bounds<Pixels>, width: Pixels, fraction: f32, ink: u32) {
    let center = bounds.center();
    let radius = (bounds.size.width - width) / 2.;
    let radii = point(radius, radius);
    let sweep = fraction * TAU;
    let mut path = PathBuilder::stroke(width);
    path.move_to(center - point(px(0.), radius));
    if sweep >= PI {
        path.arc_to(radii, px(0.), false, true, center + point(px(0.), radius));
    }
    if sweep != PI {
        let end = center + point(radius * sweep.sin(), -radius * sweep.cos());
        path.arc_to(radii, px(0.), false, true, end);
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, rgb(ink));
    }
}
