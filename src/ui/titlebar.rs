//! Shared app chrome. The window manager owns caption actions and hit testing.

use gpui::{Div, FontWeight, Window, WindowControlArea, div, prelude::*, rgb};

use super::design::{Colors, ui_size};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(crate) use windows::{hovered, install, record_bounds};

pub(crate) fn bar(window: &Window, colors: Colors) -> Div {
    div()
        .h(ui_size(46.))
        .flex_shrink_0()
        .w_full()
        .flex()
        .items_center()
        .bg(rgb(colors.chrome))
        .border_b_1()
        .border_color(rgb(colors.border))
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
        .child(caption_buttons(window, colors))
}

fn caption_buttons(window: &Window, colors: Colors) -> Div {
    #[cfg(windows)]
    let hovered = windows::hovered(window);
    #[cfg(not(windows))]
    let hovered = None;
    div()
        .flex()
        .flex_none()
        .h_full()
        .child(control("−", WindowControlArea::Min, hovered, colors))
        .child(control(
            if window.is_maximized() { "❐" } else { "□" },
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
        .w(ui_size(46.))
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

/// Workspace chrome shares the Windows caption controls with the chat preview.
pub(super) fn workspace_bar(
    window: &Window,
    colors: Colors,
    start: impl gpui::IntoElement,
    center: impl gpui::IntoElement,
    end: impl gpui::IntoElement,
) -> Div {
    div()
        .h(ui_size(46.))
        .flex_none()
        .w_full()
        .pl(ui_size(13.))
        .flex()
        .items_center()
        .gap_3()
        .bg(rgb(colors.chrome))
        .border_b_1()
        .border_color(rgb(colors.border))
        .child(
            div()
                .flex_1()
                .h_full()
                .min_w_0()
                .flex()
                .items_center()
                .gap_2()
                .child(start)
                .child(
                    div()
                        .h_full()
                        .min_w_0()
                        .flex_1()
                        .flex()
                        .items_center()
                        .gap_2()
                        .window_control_area(WindowControlArea::Drag)
                        .child(
                            div()
                                .size(ui_size(22.))
                                .flex_none()
                                .rounded_md()
                                .bg(rgb(colors.selected))
                                .border_1()
                                .border_color(rgb(colors.border))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(ui_size(12.))
                                .child(">_"),
                        )
                        .child(
                            div()
                                .text_size(ui_size(14.))
                                .min_w_0()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("OpenCodex"),
                        ),
                ),
        )
        .child(center)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .justify_end()
                .gap_1()
                .child(
                    div()
                        .flex_1()
                        .h_full()
                        .window_control_area(WindowControlArea::Drag),
                )
                .child(end)
                .child(caption_buttons(window, colors)),
        )
}
