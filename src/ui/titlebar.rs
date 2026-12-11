//! Shared app chrome. The window manager owns caption actions and hit testing.

use gpui::{Div, FontWeight, Window, WindowControlArea, div, prelude::*, rgb};

use super::design::{Colors, ui_size};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(crate) use windows::install;

pub(crate) fn bar(window: &Window, colors: Colors) -> Div {
    let maximized = window.is_maximized();
    #[cfg(windows)]
    let hovered = windows::hovered(window);
    #[cfg(not(windows))]
    let hovered = None;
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
        .child(control("−", WindowControlArea::Min, hovered, colors))
        .child(control(
            if maximized { "❐" } else { "□" },
            WindowControlArea::Max,
            hovered,
            colors,
        ))
        .child(control("×", WindowControlArea::Close, hovered, colors))
}

fn control(
    label: &'static str,
    area: WindowControlArea,
    hovered: Option<WindowControlArea>,
    colors: Colors,
) -> Div {
    div()
        .relative()
        .w(ui_size(42.))
        .h_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .text_size(ui_size(if area == WindowControlArea::Max {
            16.
        } else {
            22.
        }))
        .text_color(rgb(colors.secondary_text))
        .when(!cfg!(windows), |control| control.window_control_area(area))
        .when(hovered == Some(area), |control| {
            control
                .bg(rgb(if area == WindowControlArea::Close {
                    0xA42E3C
                } else {
                    colors.hover
                }))
                .text_color(rgb(colors.text))
        })
        .child(label)
        .map(|control| {
            #[cfg(windows)]
            let control = control.child(
                gpui::canvas(
                    move |bounds, window, _| windows::record_bounds(window, area, bounds),
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            );
            control
        })
}
