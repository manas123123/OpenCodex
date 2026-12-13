use gpui::{Context, Div, div, prelude::*, rgb};

use super::{AppPreview, Screen};
use crate::{
    codex::Library,
    ui::{
        components::{button, on_activate},
        design::{Colors, ui_size},
    },
};

impl AppPreview {
    pub(super) fn library_view(
        &self,
        kind: Library,
        colors: Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let (title, help) = match kind {
            Library::Skills => (
                "Skills",
                "Reusable instructions discovered by Codex in this workspace.",
            ),
            Library::Plugins => (
                "Plugins",
                "Plugins and marketplaces returned by Codex for this workspace.",
            ),
            Library::Mcp => (
                "MCP servers",
                "Registered servers and their connection status.",
            ),
            Library::Account => ("Account", "Account and subscription reported by Codex."),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.secondary_header(title, colors, cx))
            .child(
                div()
                    .id("library-scroll")
                    .flex_1()
                    .min_h(ui_size(0.))
                    .overflow_y_scroll()
                    .p_6()
                    .child(
                        div()
                            .max_w(ui_size(760.))
                            .mx_auto()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(
                                div()
                                    .text_size(ui_size(23.))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_size(ui_size(13.))
                                    .text_color(rgb(colors.secondary_text))
                                    .child(help),
                            )
                            .child(on_activate(
                                button("refresh-library", "Refresh", colors, false),
                                cx.listener(move |this, _, _, cx| this.refresh_library(kind, cx)),
                            ))
                            .when(matches!(kind, Library::Plugins | Library::Mcp), |view| {
                                view.child(
                                    div()
                                        .flex()
                                        .gap_2()
                                        .child(on_activate(
                                            button(
                                                "open-plugin-catalog",
                                                "Plugins",
                                                colors,
                                                kind == Library::Plugins,
                                            ),
                                            cx.listener(|this, _, _, cx| {
                                                this.change_screen(Screen::Plugins, cx)
                                            }),
                                        ))
                                        .child(on_activate(
                                            button(
                                                "open-mcp-catalog",
                                                "MCP servers",
                                                colors,
                                                kind == Library::Mcp,
                                            ),
                                            cx.listener(|this, _, _, cx| {
                                                this.change_screen(Screen::Mcp, cx)
                                            }),
                                        )),
                                )
                            })
                            .child(self.library_entries(kind, colors, cx)),
                    ),
            )
    }

    pub(super) fn library_entries(
        &self,
        kind: Library,
        colors: Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let panel = div().flex().flex_col().gap_2().text_size(ui_size(13.));
        if !self.connected {
            return panel.child("Connect to the Codex App Server to view this information.");
        }
        match self
            .workspace
            .catalog
            .as_ref()
            .filter(|(current, _)| *current == kind)
        {
            None => panel.child("Loading…"),
            Some((_, Err(error))) => panel.child(error.clone()),
            Some((_, Ok(items))) if items.is_empty() => panel.child(match kind {
                Library::Account => "No signed-in account was reported.",
                _ => "No entries were returned for this workspace.",
            }),
            Some((_, Ok(items))) => {
                panel.children(items.iter().enumerate().map(|(index, item)| {
                    div()
                        .border_1()
                        .border_color(rgb(colors.border))
                        .rounded_md()
                        .bg(rgb(colors.raised))
                        .px_3()
                        .py_2()
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .gap_2()
                                .child(item.name.clone())
                                .child(
                                    div()
                                        .text_color(rgb(colors.secondary_text))
                                        .child(item.status.clone()),
                                ),
                        )
                        .when(!item.description.is_empty(), |row| {
                            row.child(
                                div()
                                    .mt_1()
                                    .text_color(rgb(colors.secondary_text))
                                    .child(item.description.clone()),
                            )
                        })
                        .when_some(item.action.clone(), |row, action| {
                            let label = action.label();
                            let name = item.name.clone();
                            row.child(div().mt_2().child(on_activate(
                                button(("library-action", index), label, colors, false),
                                cx.listener(move |this, _, _, cx| {
                                    this.workspace.dialog = Some(super::dialogs::Dialog::Library {
                                        title: format!("{label} {name}"),
                                        action: action.clone(),
                                    });
                                    cx.notify();
                                }),
                            )))
                        })
                }))
            }
        }
    }

    pub(in crate::ui::app) fn library_changed(&mut self, kind: Library, cx: &mut Context<Self>) {
        self.status = "Extension settings updated by Codex".into();
        if matches!(
            (self.workspace.screen, kind),
            (Screen::Skills, Library::Skills) | (Screen::Plugins, Library::Plugins)
        ) {
            self.refresh_library(kind, cx);
        }
    }
}
