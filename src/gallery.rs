//! Visual approval surface. It exercises theme, button, menu, and dialog states
//! without implementing any Codex application workflow.

use gpui::{
    Context, Div, FontWeight, IntoElement, Render, Stateful, Window, div, prelude::*, px, rgb,
};

use crate::design::{Colors, DARK, LIGHT};

#[derive(Default)]
pub(crate) struct Gallery {
    dark: bool,
    menu_open: bool,
    dialog_open: bool,
    action_count: u32,
}

fn label(text: &'static str, color: u32) -> Div {
    div()
        .text_size(px(12.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(color))
        .child(text)
}

fn section(title: &'static str, colors: Colors) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_3()
        .p_5()
        .rounded_lg()
        .border_1()
        .border_color(rgb(colors.border))
        .bg(rgb(colors.content))
        .child(label(title, colors.secondary_text))
}

fn button(id: &'static str, text: &'static str, colors: Colors, primary: bool) -> Stateful<Div> {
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

fn swatch(name: &'static str, hex: u32, colors: Colors) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .w(px(86.0))
                .h(px(42.0))
                .rounded_md()
                .border_1()
                .border_color(rgb(colors.border))
                .bg(rgb(hex)),
        )
        .child(label(name, colors.secondary_text))
}

impl Render for Gallery {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = if self.dark { DARK } else { LIGHT };
        let theme_name = if self.dark {
            "Switch to light"
        } else {
            "Switch to dark"
        };

        div()
            .id("gallery-scroll")
            .size_full()
            .overflow_y_scroll()
            .bg(rgb(c.window))
            .text_color(rgb(c.text))
            .font_family("Inter")
            .child(
                div()
                    .w_full()
                    .max_w(px(1040.0))
                    .mx_auto()
                    .p_8()
                    .flex()
                    .flex_col()
                    .gap_5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_size(px(24.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("OpenCodex components"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .text_color(rgb(c.secondary_text))
                                            .child("Native GPUI visual review · provisional tokens"),
                                    ),
                            )
                            .child(button("theme", theme_name, c, false).on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.dark = !this.dark;
                                    cx.notify();
                                },
                            ))),
                    )
                    .child(
                        section("SURFACES AND COLOR", c).child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_3()
                                .child(swatch("Window", c.window, c))
                                .child(swatch("Chrome", c.chrome, c))
                                .child(swatch("Content", c.content, c))
                                .child(swatch("Raised", c.raised, c))
                                .child(swatch("Selected", c.selected, c))
                                .child(swatch("Focus", c.focus, c)),
                        ),
                    )
                    .child(
                        section("TYPOGRAPHY", c)
                            .child(
                                div()
                                    .text_size(px(30.0))
                                    .child("Thoughtful tools for focused work"),
                            )
                            .child(
                                div()
                                    .text_size(px(18.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("A conversation title"),
                            )
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .child("Reading text at 14 px. The quick brown fox jumps over the lazy dog."),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(rgb(c.secondary_text))
                                    .child("Caption · 12 px · Secondary information"),
                            ),
                    )
                    .child(
                        section("BUTTONS AND STATES", c).child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_3()
                                .child(button("primary", "Primary action", c, true).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.action_count += 1;
                                        cx.notify();
                                    }),
                                ))
                                .child(button("secondary", "Secondary", c, false).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.action_count += 1;
                                        cx.notify();
                                    }),
                                ))
                                .child(
                                    div()
                                        .h(px(32.0))
                                        .px_3()
                                        .flex()
                                        .items_center()
                                        .rounded_md()
                                        .bg(rgb(c.chrome))
                                        .text_size(px(13.0))
                                        .text_color(rgb(c.secondary_text))
                                        .child("Disabled"),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(rgb(c.secondary_text))
                                        .child(format!("Activated {} times", self.action_count)),
                                ),
                        ),
                    )
                    .child(
                        section("FIELDS", c).child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_3()
                                .child(field_sample("Default", "Search conversations", c, c.border))
                                .child(field_sample("Focused", "Ask Codex anything…", c, c.focus))
                                .child(field_sample("Disabled", "Unavailable", c, c.chrome)),
                        ),
                    )
                    .child(
                        section("MENUS AND DIALOGS", c)
                            .child(
                                div()
                                    .flex()
                                    .gap_3()
                                    .child(button("menu", "Open menu", c, false).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            this.menu_open = !this.menu_open;
                                            cx.notify();
                                        }),
                                    ))
                                    .child(button("dialog", "Open dialog", c, false).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            this.dialog_open = !this.dialog_open;
                                            cx.notify();
                                        }),
                                    )),
                            )
                            .when(self.menu_open, |view| {
                                view.child(
                                    div()
                                        .w(px(220.0))
                                        .p_2()
                                        .rounded_lg()
                                        .border_1()
                                        .border_color(rgb(c.border))
                                        .bg(rgb(c.raised))
                                        .child(menu_row("New conversation", c))
                                        .child(menu_row("Open settings", c))
                                        .child(menu_row("Keyboard shortcuts", c)),
                                )
                            })
                            .when(self.dialog_open, |view| {
                                view.child(
                                    div()
                                        .w(px(420.0))
                                        .p_5()
                                        .flex()
                                        .flex_col()
                                        .gap_3()
                                        .rounded_lg()
                                        .border_1()
                                        .border_color(rgb(c.border))
                                        .bg(rgb(c.raised))
                                        .child(
                                            div()
                                                .text_size(px(18.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child("Example dialog"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(13.0))
                                                .text_color(rgb(c.secondary_text))
                                                .child("Clear action hierarchy and readable supporting text."),
                                        )
                                        .child(button("close-dialog", "Close", c, true).on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.dialog_open = false;
                                                cx.notify();
                                            }),
                                        )),
                                )
                            }),
                    )
                    .child(
                        section("CONVERSATION PATTERNS", c)
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .child("Assistant message text rests on the content surface, with comfortable line spacing."),
                            )
                            .child(
                                div()
                                    .p_3()
                                    .rounded_lg()
                                    .border_1()
                                    .border_color(rgb(c.border))
                                    .bg(rgb(c.raised))
                                    .child(label("TOOL EXECUTION · COMPLETED", c.secondary_text))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .child("Read repository files · 0.4 s"),
                                    ),
                            )
                            .child(
                                div()
                                    .p_3()
                                    .rounded_md()
                                    .bg(rgb(c.code))
                                    .font_family("Ioskeley Mono")
                                    .text_size(px(12.0))
                                    .child("fn main() { println!(\"OpenCodex\"); }"),
                            ),
                    ),
            )
    }
}

fn field_sample(name: &'static str, placeholder: &'static str, colors: Colors, edge: u32) -> Div {
    div()
        .w(px(260.0))
        .flex()
        .flex_col()
        .gap_1()
        .child(label(name, colors.secondary_text))
        .child(
            div()
                .h(px(32.0))
                .px_3()
                .flex()
                .items_center()
                .rounded_md()
                .border_1()
                .border_color(rgb(edge))
                .bg(rgb(colors.raised))
                .text_size(px(13.0))
                .text_color(rgb(colors.secondary_text))
                .child(placeholder),
        )
}

fn menu_row(text: &'static str, colors: Colors) -> Div {
    div()
        .h(px(28.0))
        .px_2()
        .flex()
        .items_center()
        .rounded_md()
        .text_size(px(13.0))
        .text_color(rgb(colors.text))
        .child(text)
}
