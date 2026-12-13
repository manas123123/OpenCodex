//! Shared layout and row styling for the live sidebar and design preview.

use crate::ui::design::ui_size;

use gpui::{Div, ElementId, FontWeight, Role, SharedString, Stateful, div, prelude::*, rgb};

use super::design::Colors;

pub(super) fn frame(colors: Colors) -> Div {
    div()
        .w(ui_size(248.))
        .flex_shrink_0()
        .h_full()
        .bg(rgb(colors.chrome))
        .border_r_1()
        .border_color(rgb(colors.border))
        .px(ui_size(11.))
        .pt(ui_size(14.))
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
    let title = title.into();
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(title.trim_start_matches("+  ").to_owned())
        .when(selected, |row| row.aria_description("Current chat"))
        .flex_shrink_0()
        .w_full()
        .px_2()
        .h(ui_size(31.))
        .flex()
        .items_center()
        .rounded(ui_size(6.))
        .text_size(ui_size(13.))
        .when(selected, |row| row.bg(rgb(colors.selected)))
        .when(enabled, |row| {
            row.focusable()
                .tab_stop(true)
                .cursor_pointer()
                .hover(move |style| style.bg(rgb(colors.hover)))
                .focus_visible(move |style| {
                    style.bg(rgb(colors.hover)).text_color(rgb(colors.focus))
                })
        })
        .child(div().min_w_0().truncate().child(title))
}
