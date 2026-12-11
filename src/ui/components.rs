//! Shared visual controls used by the gallery and the first application shell.

use gpui::{Div, ElementId, Stateful, div, prelude::*, px, rgb};

use super::design::Colors;

pub(crate) fn button(
    id: impl Into<ElementId>,
    text: &'static str,
    colors: Colors,
    primary: bool,
) -> Stateful<Div> {
    let (background, foreground, hover) = if primary {
        (colors.action, colors.action_text, colors.action_hover)
    } else {
        (colors.raised, colors.text, colors.hover)
    };
    div()
        .id(id)
        .h(px(32.0))
        .px_3()
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .border_1()
        .border_color(rgb(if primary { background } else { colors.border }))
        .bg(rgb(background))
        .text_size(px(13.0))
        .text_color(rgb(foreground))
        .cursor_pointer()
        .hover(move |style| style.bg(rgb(hover)))
        .active(move |style| style.bg(rgb(colors.selected)))
        .child(text)
}

pub(crate) fn inactive_button(text: &'static str, colors: Colors) -> Div {
    div()
        .h(px(32.0))
        .px_3()
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .border_1()
        .border_color(rgb(colors.border))
        .bg(rgb(colors.chrome))
        .text_size(px(13.0))
        .text_color(rgb(colors.secondary_text))
        .child(text)
}

pub(crate) fn card(colors: Colors) -> Div {
    div()
        .rounded_lg()
        .border_1()
        .border_color(rgb(colors.border))
        .bg(rgb(colors.raised))
}
