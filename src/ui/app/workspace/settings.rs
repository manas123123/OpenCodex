use gpui::{Context, Div, Stateful, div, prelude::*, rgb};

use crate::{
    codex::Library,
    ui::{
        chat_sidebar,
        components::{button, on_activate},
        design::{Colors, ui_size},
    },
};

use super::{AppPreview, Screen};
use crate::ui::app::preferences::{Preferences, Shortcut, Theme};

#[derive(Clone, Copy, Default, Eq, PartialEq)]
pub(super) enum Tab {
    #[default]
    General,
    Appearance,
    Shortcuts,
    Account,
}

impl Tab {
    fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Appearance",
            Self::Shortcuts => "Keyboard shortcuts",
            Self::Account => "Account & plan",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::General => "Choose how the composer and workspace behave.",
            Self::Appearance => "Choose how OpenCodex looks on this device.",
            Self::Shortcuts => "Use these shortcuts throughout the native workspace.",
            Self::Account => "View the account and subscription reported by Codex.",
        }
    }
}

impl AppPreview {
    pub(super) fn open_settings(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.workspace.settings = tab;
        self.change_screen(Screen::Settings, cx);
        if tab == Tab::Account {
            self.refresh_library(Library::Account, cx);
        }
    }

    pub(super) fn settings_view(&self, cx: &mut Context<Self>, colors: Colors) -> Div {
        let tab = self.workspace.settings;
        let content = match tab {
            Tab::General => self.general_settings(cx, colors),
            Tab::Appearance => self.appearance_settings(cx, colors),
            Tab::Shortcuts => self.shortcuts_settings(cx, colors),
            Tab::Account => div()
                .flex()
                .flex_col()
                .gap_3()
                .child(group("Subscription", colors))
                .child(self.library_entries(Library::Account, colors, cx))
                .child(on_activate(
                    button("account-refresh", "Refresh account", colors, false),
                    cx.listener(|this, _, _, cx| this.refresh_library(Library::Account, cx)),
                )),
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(self.secondary_header("Settings", colors, cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h(ui_size(0.))
                    .child(
                        div()
                            .w(ui_size(166.))
                            .flex_none()
                            .p_3()
                            .border_r_1()
                            .border_color(rgb(colors.border))
                            .children(
                                [Tab::General, Tab::Appearance, Tab::Shortcuts, Tab::Account]
                                    .into_iter()
                                    .enumerate()
                                    .map(|(index, choice)| {
                                        on_activate(
                                            chat_sidebar::row(
                                                ("settings-tab", index),
                                                choice.label(),
                                                choice == tab,
                                                true,
                                                colors,
                                            ),
                                            cx.listener(move |this, _, _, cx| {
                                                this.open_settings(choice, cx)
                                            }),
                                        )
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .id("settings-scroll")
                            .flex_1()
                            .min_w_0()
                            .overflow_y_scroll()
                            .px_6()
                            .py_5()
                            .child(
                                div()
                                    .max_w(ui_size(650.))
                                    .mx_auto()
                                    .flex()
                                    .flex_col()
                                    .gap_3()
                                    .child(
                                        div()
                                            .text_size(ui_size(23.))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .child(tab.label()),
                                    )
                                    .child(
                                        div()
                                            .text_size(ui_size(13.))
                                            .text_color(rgb(colors.secondary_text))
                                            .child(tab.description()),
                                    )
                                    .child(content),
                            ),
                    ),
            )
    }

    fn general_settings(&self, cx: &mut Context<Self>, colors: Colors) -> Div {
        let folder = self
            .project()
            .map(|folder| folder.display().to_string())
            .unwrap_or_else(|| "Choose a project folder".into());
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(group("Conversation", colors))
            .child(row(
                "Send with Enter",
                "Shift+Enter inserts a line break when enabled.",
                colors,
                toggle(
                    "enter-sends",
                    self.preferences.enter_sends,
                    |p| &mut p.enter_sends,
                    cx,
                    colors,
                ),
            ))
            .child(group("Workspace", colors))
            .child(row(
                "Project folder",
                folder,
                colors,
                on_activate(
                    button("settings-add-project", "Choose folder", colors, false),
                    cx.listener(|this, _, window, cx| this.add_project(window, cx)),
                ),
            ))
            .child(row(
                "Navigation sidebar",
                "Show recent threads and workspace navigation.",
                colors,
                toggle(
                    "settings-sidebar",
                    self.preferences.navigation,
                    |p| &mut p.navigation,
                    cx,
                    colors,
                ),
            ))
            .child(row(
                "Usage sidebar",
                "Show App Server usage and token information.",
                colors,
                toggle(
                    "settings-usage",
                    self.preferences.usage,
                    |p| &mut p.usage,
                    cx,
                    colors,
                ),
            ))
    }

    fn appearance_settings(&self, cx: &mut Context<Self>, colors: Colors) -> Div {
        let theme = self.preferences.theme;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(group("Color theme", colors))
            .child(
                div().flex().gap_2().children(
                    [
                        (Theme::Light, "Light"),
                        (Theme::Dark, "Dark"),
                        (Theme::System, "System"),
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(index, (choice, label))| {
                        on_activate(
                            button(("theme-choice", index), label, colors, choice == theme)
                                .w_full()
                                .h(ui_size(51.)),
                            cx.listener(move |this, _, _, cx| {
                                this.preferences.theme = choice;
                                this.save_preferences(cx);
                            }),
                        )
                    }),
                ),
            )
            .child(group("Interface", colors))
            .child(row(
                "Conversation text size",
                "Changes message text. Ctrl and plus or minus zoom the entire workspace.",
                colors,
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(on_activate(
                        button("chat-size-down", "−", colors, false)
                            .aria_label("Decrease conversation text size"),
                        cx.listener(|this, _, _, cx| this.change_chat_size(-1, cx)),
                    ))
                    .child(format!("{} px", self.preferences.chat_size))
                    .child(on_activate(
                        button("chat-size-up", "+", colors, false)
                            .aria_label("Increase conversation text size"),
                        cx.listener(|this, _, _, cx| this.change_chat_size(1, cx)),
                    )),
            ))
            .child(row(
                "Compact conversation",
                "Reduce vertical spacing between messages.",
                colors,
                toggle(
                    "settings-compact",
                    self.preferences.compact,
                    |p| &mut p.compact,
                    cx,
                    colors,
                ),
            ))
            .child(row(
                "Reduce motion",
                "Jump directly when navigating the conversation.",
                colors,
                toggle(
                    "settings-motion",
                    self.preferences.reduced_motion,
                    |p| &mut p.reduced_motion,
                    cx,
                    colors,
                ),
            ))
    }

    fn shortcuts_settings(&self, cx: &mut Context<Self>, colors: Colors) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(group("Workspace bindings", colors))
            .children(Shortcut::ALL.into_iter().map(|action| {
                let current = self.preferences.shortcut_hint(action);
                let editing = self.workspace.editing_shortcut == Some(action);
                div()
                    .child(row(
                        action.label(),
                        "",
                        colors,
                        on_activate(
                            button(("customize-shortcut", action as usize), "", colors, editing)
                                .aria_label(format!(
                                    "Change {} shortcut, {current}",
                                    action.label()
                                ))
                                .child(current),
                            cx.listener(move |this, _, _, cx| {
                                this.workspace.editing_shortcut = (!editing).then_some(action);
                                cx.notify();
                            }),
                        ),
                    ))
                    .when(editing, |row| {
                        row.child(
                            div().flex().flex_wrap().gap_1().py_1().children(
                                Shortcut::KEYS
                                    .into_iter()
                                    .filter(|key| {
                                        self.preferences.key_for(action) == *key
                                            || !self.preferences.bindings.contains(key)
                                    })
                                    .enumerate()
                                    .map(|(index, key)| {
                                        on_activate(
                                            button(
                                                ("choose-shortcut", index),
                                                "",
                                                colors,
                                                self.preferences.key_for(action) == key,
                                            )
                                            .aria_label(format!(
                                                "Use Ctrl+{}",
                                                key.to_ascii_uppercase()
                                            ))
                                            .child(format!("Ctrl+{}", key.to_ascii_uppercase())),
                                            cx.listener(move |this, _, _, cx| {
                                                this.preferences.bindings[action as usize] = key;
                                                this.workspace.editing_shortcut = None;
                                                this.save_preferences(cx);
                                            }),
                                        )
                                    }),
                            ),
                        )
                    })
            }))
            .child(on_activate(
                button("reset-shortcuts", "Reset workspace bindings", colors, false),
                cx.listener(|this, _, _, cx| {
                    this.preferences.bindings = Preferences::default().bindings;
                    this.workspace.editing_shortcut = None;
                    this.save_preferences(cx);
                }),
            ))
            .children(
                [
                    ("Zoom in / out", "Ctrl+= / Ctrl+−"),
                    ("Reset zoom", "Ctrl+0"),
                    (
                        "Send message",
                        if self.preferences.enter_sends {
                            "Enter"
                        } else {
                            "Ctrl+Enter"
                        },
                    ),
                ]
                .into_iter()
                .map(|(action, keys)| {
                    row(
                        action,
                        "",
                        colors,
                        div()
                            .text_color(rgb(colors.secondary_text))
                            .font_family("Geist Mono")
                            .child(keys),
                    )
                }),
            )
            .child(row(
                "Show shortcut hints",
                "Display shortcuts beside workspace actions.",
                colors,
                toggle(
                    "settings-shortcut-hints",
                    self.preferences.shortcuts,
                    |p| &mut p.shortcuts,
                    cx,
                    colors,
                ),
            ))
    }

    fn change_chat_size(&mut self, increment: i8, cx: &mut Context<Self>) {
        self.preferences.chat_size = self
            .preferences
            .chat_size
            .saturating_add_signed(increment)
            .clamp(14, 18);
        self.transcript.remeasure();
        self.save_preferences(cx);
    }
}

fn group(label: &'static str, colors: Colors) -> Div {
    div()
        .mt_4()
        .mb_1()
        .text_size(ui_size(11.))
        .text_color(rgb(colors.secondary_text))
        .child(label)
}

fn row(
    label: &'static str,
    description: impl Into<gpui::SharedString>,
    colors: Colors,
    control: impl IntoElement,
) -> Div {
    let description = description.into();
    div()
        .min_h(ui_size(45.))
        .py_2()
        .border_b_1()
        .border_color(rgb(colors.border))
        .flex()
        .gap_3()
        .items_center()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(ui_size(13.))
                .child(label)
                .when(!description.is_empty(), |text| {
                    text.child(
                        div()
                            .mt_1()
                            .text_color(rgb(colors.secondary_text))
                            .text_size(ui_size(11.))
                            .child(description),
                    )
                }),
        )
        .child(control)
}

fn toggle(
    id: &'static str,
    current: bool,
    field: fn(&mut Preferences) -> &mut bool,
    cx: &mut Context<AppPreview>,
    colors: Colors,
) -> Stateful<Div> {
    on_activate(
        button(id, if current { "On" } else { "Off" }, colors, current)
            .aria_label(id.replace(['-', '_'], " "))
            .aria_toggled(if current {
                gpui::Toggled::True
            } else {
                gpui::Toggled::False
            }),
        cx.listener(move |this, _, _, cx| {
            let value = field(&mut this.preferences);
            *value = !*value;
            let enter_newline = !this.preferences.enter_sends;
            this.draft
                .update(cx, |input, cx| input.set_enter_newline(enter_newline, cx));
            this.transcript.remeasure();
            this.save_preferences(cx);
        }),
    )
}
