//! Shared layout and row styling for the live sidebar and design preview.

use crate::ui::design::ui_size;

use gpui::{Div, ElementId, FontWeight, SharedString, Stateful, div, prelude::*, rgb};

use super::design::Colors;

pub(super) fn frame(colors: Colors) -> Div {
    div()
        .w(ui_size(256.))
        .flex_shrink_0()
        .h_full()
        .bg(rgb(colors.chrome))
        .px_4()
        .pt_6()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .px_2()
                .pb_2()
                .text_size(ui_size(19.))
                .font_weight(FontWeight::SEMIBOLD)
                .child("OpenCodex"),
        )
}

pub(super) fn heading(colors: Colors) -> Div {
    div()
        .px_2()
        .pt_4()
        .text_size(ui_size(11.))
        .text_color(rgb(colors.secondary_text))
        .child("Chats")
}

pub(super) fn row(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    selected: bool,
    enabled: bool,
    colors: Colors,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .w_full()
        .px_2()
        .py_2()
        .rounded(ui_size(9.))
        .text_size(ui_size(13.))
        .when(selected, |row| row.bg(rgb(colors.selected)))
        .when(enabled, |row| {
            row.cursor_pointer()
                .hover(move |style| style.bg(rgb(colors.hover)))
        })
        .child(div().min_w_0().truncate().child(title.into()))
}
