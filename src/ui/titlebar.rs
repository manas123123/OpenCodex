//! Shared app chrome. The window manager owns caption actions and hit testing.

use gpui::{Div, FontWeight, Window, WindowControlArea, div, prelude::*, rgb};

use super::design::{Colors, ui_size};

pub(crate) fn bar(window: &Window, colors: Colors) -> Div {
    let maximized = window.is_maximized();
    div()
        .h(ui_size(38.))
        .flex_shrink_0()
        .w_full()
        .flex()
        .items_center()
        .bg(rgb(colors.chrome))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .px_4()
                .flex()
                .items_center()
                .gap_2()
                .window_control_area(WindowControlArea::Drag)
                .child(
                    div()
                        .size(ui_size(15.))
                        .rounded_md()
                        .border_1()
                        .border_color(rgb(colors.secondary_text))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(div().size(ui_size(5.)).rounded_full().bg(rgb(colors.focus))),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(ui_size(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(colors.secondary_text))
                        .child("OpenCodex"),
                ),
        )
        .child(control("−", WindowControlArea::Min, colors))
        .child(control(
            if maximized { "❐" } else { "□" },
            WindowControlArea::Max,
            colors,
        ))
        .child(control("×", WindowControlArea::Close, colors))
}

fn control(label: &'static str, area: WindowControlArea, colors: Colors) -> Div {
    div()
        .w(ui_size(42.))
        .h_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .text_size(ui_size(16.))
        .text_color(rgb(colors.secondary_text))
        .window_control_area(area)
        .hover(move |style| {
            style
                .bg(rgb(if area == WindowControlArea::Close {
                    0xA42E3C
                } else {
                    colors.hover
                }))
                .text_color(rgb(colors.text))
        })
        .child(label)
}
