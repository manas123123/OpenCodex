//! Layout and surfaces shared by the preview and the live chat.

use crate::ui::design::ui_size;

use gpui::{Div, FontWeight, IntoElement, SharedString, Stateful, div, prelude::*, rgb};

use super::{components::button, design::Colors};

pub(super) fn panel(colors: Colors) -> Div {
    div()
        .min_w_0()
        .flex_1()
        .my_2()
        .mr_2()
        .rounded(ui_size(12.))
        .overflow_hidden()
        .border_1()
        .border_color(rgb(colors.hover))
        .flex()
        .flex_col()
        .bg(rgb(colors.content))
}

pub(super) fn sidebar_toggle(
    visible: bool,
    colors: Colors,
    update: impl Fn(bool, &mut gpui::Window, &mut gpui::App) + Clone + 'static,
) -> Stateful<Div> {
    let semantic_update = update.clone();
    button(
        "sidebar-toggle",
        if visible {
            "Hide sidebar"
        } else {
            "Show sidebar"
        },
        colors,
        false,
    )
    .aria_toggled(if visible {
        gpui::Toggled::True
    } else {
        gpui::Toggled::False
    })
    .on_a11y_action(gpui::AccessibleAction::Click, move |_, window, cx| {
        semantic_update(!visible, window, cx)
    })
    .on_click(move |_, window, cx| update(!visible, window, cx))
    .h(ui_size(27.))
    .text_size(ui_size(11.))
}

pub(super) fn header(
    title: impl Into<SharedString>,
    detail: &'static str,
    toggle: impl IntoElement,
    colors: Colors,
) -> Div {
    div()
        .flex_shrink_0()
        .px_6()
        .h(ui_size(54.))
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .child(
            div()
                .min_w_0()
                .flex()
                .items_center()
                .gap_3()
                .child(toggle)
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(ui_size(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title.into()),
                ),
        )
        .child(
            div()
                .flex_shrink_0()
                .text_size(ui_size(11.))
                .text_color(rgb(colors.secondary_text))
                .child(detail),
        )
}

pub(super) fn column() -> Div {
    div().w_full().max_w(ui_size(736.)).mx_auto()
}

pub(super) fn composer_inset() -> Div {
    div().flex_shrink_0().w_full().px_6().pb_4().pt_2()
}

pub(super) fn composer_surface(colors: Colors) -> Div {
    column()
        .rounded(ui_size(22.))
        .min_h(ui_size(94.))
        .border_1()
        .border_color(rgb(colors.border))
        .bg(rgb(colors.raised))
        .px_4()
        .py_3()
        .flex()
        .flex_col()
        .justify_between()
        .gap_3()
}

pub(super) fn user_bubble(colors: Colors) -> Div {
    div()
        .ml_auto()
        .min_w_0()
        .max_w(ui_size(520.))
        .rounded(ui_size(18.))
        .px_4()
        .py_3()
        .bg(rgb(colors.chat_bubble))
}
