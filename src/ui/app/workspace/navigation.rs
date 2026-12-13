use gpui::{Context, Div, Window, div, prelude::*, rgb};

use crate::{
    codex::ThreadSummary,
    ui::{
        chat_sidebar,
        components::{button, on_activate},
        design::{Colors, ui_size},
    },
};

use crate::ui::app::preferences::Shortcut;

use super::{
    AppPreview, Screen,
    chrome::{Icon, icon_button},
    project_name, settings,
};

impl AppPreview {
    pub(super) fn navigation_sidebar(&self, cx: &mut Context<Self>, colors: Colors) -> Div {
        let active = self.project();
        let can_navigate = self.can_navigate();
        let new = button("new-chat", "New thread", colors, true)
            .h(ui_size(36.))
            .justify_start()
            .gap_2()
            .aria_label("New chat");
        chat_sidebar::frame(colors)
            .w(ui_size(f32::from(self.preferences.left_width)))
            .child(if can_navigate {
                on_activate(
                    new,
                    cx.listener(|this, _, window, cx| this.new_chat(window, cx)),
                )
            } else {
                new.tab_stop(false)
                    .aria_description("Unavailable while a chat is running")
            })
            .child(self.sidebar_action(
                "search-threads",
                "Search threads",
                Icon::Search,
                Some(Shortcut::Search),
                can_navigate,
                colors,
                cx.listener(|this, _, window, cx| this.open_search(window, cx)),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(section("Projects", colors))
                    .child(on_activate(
                        icon_button("add-project", Icon::Plus, "Add project", colors),
                        cx.listener(|this, _, window, cx| this.add_project(window, cx)),
                    )),
            )
            .child(on_activate(
                chat_sidebar::row(
                    "project-selector",
                    active
                        .as_deref()
                        .map(project_name)
                        .unwrap_or_else(|| "Choose a project".into()),
                    self.workspace.projects_menu,
                    true,
                    colors,
                ),
                cx.listener(|this, _, _, cx| {
                    this.workspace.projects_menu = !this.workspace.projects_menu;
                    this.workspace.thread_menu = false;
                    cx.notify();
                }),
            ))
            .child(
                div()
                    .id("chat-list-scroll")
                    .flex_1()
                    .min_h(ui_size(0.))
                    .overflow_y_scroll()
                    .when(!self.preferences.pinned.is_empty(), |list| {
                        list.child(section("Pinned", colors)).children(
                            self.threads
                                .iter()
                                .filter(|thread| self.preferences.pinned.contains(&thread.id))
                                .map(|thread| self.thread_row(thread, colors, cx)),
                        )
                    })
                    .child(section("Recents", colors))
                    .when(self.threads.is_empty() && self.connected, |list| {
                        list.child(
                            div()
                                .px_2()
                                .py_2()
                                .text_color(rgb(colors.secondary_text))
                                .text_size(ui_size(12.))
                                .child("No recent threads"),
                        )
                    })
                    .children(
                        self.threads
                            .iter()
                            .filter(|thread| !self.preferences.pinned.contains(&thread.id))
                            .map(|thread| self.thread_row(thread, colors, cx)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .py_2()
                    .border_t_1()
                    .border_color(rgb(colors.border))
                    .child(section("Workspace", colors))
                    .child(self.sidebar_action(
                        "open-skills",
                        "Skills",
                        Icon::Skills,
                        None,
                        true,
                        colors,
                        cx.listener(|this, _, _, cx| this.change_screen(Screen::Skills, cx)),
                    ))
                    .child(self.sidebar_action(
                        "open-plugins",
                        "Plugins",
                        Icon::Plugins,
                        None,
                        true,
                        colors,
                        cx.listener(|this, _, _, cx| this.change_screen(Screen::Plugins, cx)),
                    ))
                    .child(self.sidebar_action(
                        "open-automations",
                        "Automations",
                        Icon::Usage,
                        None,
                        true,
                        colors,
                        cx.listener(|this, _, _, cx| this.change_screen(Screen::Automations, cx)),
                    ))
                    .child(self.sidebar_action(
                        "open-settings",
                        "Settings",
                        Icon::Settings,
                        Some(Shortcut::Settings),
                        true,
                        colors,
                        cx.listener(|this, _, _, cx| {
                            this.open_settings(settings::Tab::General, cx)
                        }),
                    ))
                    .child(self.sidebar_action(
                        "open-account",
                        "Account",
                        Icon::Account,
                        None,
                        true,
                        colors,
                        cx.listener(|this, _, _, cx| {
                            this.open_settings(settings::Tab::Account, cx)
                        }),
                    )),
            )
    }

    fn thread_row(
        &self,
        thread: &ThreadSummary,
        colors: Colors,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let id = thread.id.clone();
        let enabled = self.can_navigate() && self.connected;
        chat_sidebar::row(
            format!("chat-{id}"),
            thread.title.clone(),
            self.selected_thread.as_deref() == Some(id.as_str())
                && self.workspace.screen == Screen::Thread,
            enabled,
            colors,
        )
        .when(enabled, |row| {
            on_activate(
                row,
                cx.listener(move |this, _, window, cx| {
                    this.change_screen(Screen::Thread, cx);
                    this.select_chat(Some(id.clone()), window, cx);
                }),
            )
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn sidebar_action(
        &self,
        id: &'static str,
        label: &'static str,
        icon: Icon,
        shortcut: Option<Shortcut>,
        enabled: bool,
        colors: Colors,
        handler: impl Fn(&(), &mut Window, &mut gpui::App) + 'static,
    ) -> gpui::Stateful<Div> {
        let row = chat_sidebar::row(id, "", false, enabled, colors)
            .aria_label(label)
            .gap_2()
            .child(icon.draw(colors.secondary_text))
            .child(div().flex_1().child(label))
            .when_some(
                shortcut.filter(|_| self.preferences.shortcuts),
                |row, shortcut| {
                    row.child(
                        div()
                            .text_size(ui_size(10.))
                            .text_color(rgb(colors.secondary_text))
                            .child(self.preferences.shortcut_hint(shortcut)),
                    )
                },
            );
        row.when(enabled, |row| on_activate(row, handler))
    }
}

fn section(label: &'static str, colors: Colors) -> Div {
    div()
        .px_2()
        .pt_2()
        .pb_1()
        .text_size(ui_size(11.))
        .text_color(rgb(colors.secondary_text))
        .child(label)
}
