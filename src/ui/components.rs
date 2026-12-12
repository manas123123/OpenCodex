//! Shared visual controls used by the gallery and the first application shell.

use crate::ui::design::ui_size;

use std::rc::Rc;

use gpui::{AccessibleAction, App, Div, ElementId, Role, Stateful, Window, div, prelude::*, rgb};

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
        .role(Role::Button)
        .aria_label(text)
        .focusable()
        .tab_stop(true)
        .focus_visible(move |style| style.border_color(rgb(colors.focus)))
        .h(ui_size(32.0))
        .px_3()
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .border_1()
        .border_color(rgb(if primary { background } else { colors.border }))
        .bg(rgb(background))
        .text_size(ui_size(13.0))
        .text_color(rgb(foreground))
        .cursor_pointer()
        .hover(move |style| style.bg(rgb(hover)))
        .active(move |style| style.bg(rgb(colors.selected)))
        .child(text)
}

pub(crate) fn inactive_button(text: &'static str, colors: Colors) -> Div {
    div()
        .h(ui_size(32.0))
        .px_3()
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .border_1()
        .border_color(rgb(colors.border))
        .bg(rgb(colors.chrome))
        .text_size(ui_size(13.0))
        .text_color(rgb(colors.secondary_text))
        .child(text)
}

/// Use the same command for pointer, keyboard, and accessibility activation.
pub(super) fn on_activate(
    control: Stateful<Div>,
    handler: impl Fn(&(), &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let handler = Rc::new(handler);
    let semantic = handler.clone();
    control
        .on_click(move |_, window, cx| handler(&(), window, cx))
        .on_a11y_action(AccessibleAction::Click, move |_, window, cx| {
            semantic(&(), window, cx);
        })
}
