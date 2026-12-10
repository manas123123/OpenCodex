//! Native application layout preview. Sample content stays inside this UI module
//! until the user approves the shell and a real conversation owner exists.

mod composer;
mod conversation;
mod sample;
mod sidebar;

use gpui::{Context, IntoElement, Render, Window, div, prelude::*, rgb};

use super::design::{Colors, DARK, LIGHT};

pub(crate) struct AppPreview {
    dark: bool,
    selected_chat: Option<usize>,
}

impl Default for AppPreview {
    fn default() -> Self {
        Self {
            dark: false,
            selected_chat: Some(0),
        }
    }
}

impl AppPreview {
    fn colors(&self) -> Colors {
        if self.dark { DARK } else { LIGHT }
    }
}

impl Render for AppPreview {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = self.colors();
        div()
            .size_full()
            .flex()
            .bg(rgb(colors.window))
            .text_color(rgb(colors.text))
            .font_family("Inter")
            .child(self.sidebar(cx, colors))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .bg(rgb(colors.content))
                    .child(self.top_bar(colors))
                    .child(self.conversation(colors))
                    .child(self.composer(colors)),
            )
    }
}
