//! Floating context and selector menus anchored in the shell header and sidebar.

use gpui::{AnyElement, Context, prelude::*, px};

use crate::frontend::{
    icons::Icon,
    preview::PreviewScenario,
    primitives::{
        ButtonSize, ButtonVariant, Orientation, animated_overlay, button, popover_surface,
        separator,
    },
    theme::{Palette, rem},
};

use super::AppShell;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ThreadMenuAnchor {
    Header,
    Sidebar,
}

impl AppShell {
    pub(super) fn thread_menu(&self, cx: &mut Context<Self>, p: &Palette) -> Option<AnyElement> {
        let target_id = self.thread_menu_target.clone()?;
        let thread = self.state.threads.iter().find(|t| t.id == target_id)?;
        let id_pin = thread.id.clone();
        let id_rename = thread.id.clone();
        let id_archive = thread.id.clone();
        let pinned = self.state.is_pinned(&thread.id);
        let archiving = self.state.archiving.contains(&thread.id);
        let rm = self.state.prefs.reduced_motion;

        let positioned = match self.thread_menu_anchor {
            ThreadMenuAnchor::Header => popover_surface(p)
                .id("thread-action-popover-header")
                .occlude()
                .absolute()
                .top(rem(48.0))
                .left(rem(120.0)),
            ThreadMenuAnchor::Sidebar => popover_surface(p)
                .id("thread-action-popover-sidebar")
                .occlude()
                .absolute()
                .top(rem(140.0))
                .left(rem(f32::from(self.state.prefs.left_width) - 16.0)),
        };

        let surface = positioned
            .w(rem(184.0))
            .p(rem(4.0))
            .gap(px(2.0))
            .child(
                button(
                    "menu-pin",
                    p,
                    ButtonVariant::Ghost,
                    ButtonSize::Xs,
                    Some(if pinned { "Unpin thread" } else { "Pin thread" }),
                    Some(Icon::Pin),
                    false,
                )
                .w_full()
                .justify_start()
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_pin(&id_pin, cx))),
            )
            .child(
                button(
                    "menu-rename",
                    p,
                    ButtonVariant::Ghost,
                    ButtonSize::Xs,
                    Some("Rename"),
                    Some(Icon::Pencil),
                    false,
                )
                .w_full()
                .justify_start()
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.begin_rename(id_rename.clone(), window, cx);
                })),
            )
            .child(
                button(
                    "menu-find",
                    p,
                    ButtonVariant::Ghost,
                    ButtonSize::Xs,
                    Some("Find in thread"),
                    Some(Icon::Search),
                    self.active_transcript().is_none(),
                )
                .w_full()
                .justify_start()
                .on_click(cx.listener(|this, _, window, cx| {
                    this.close_popovers();
                    this.open_thread_find(window, cx);
                })),
            )
            .child(separator(p, Orientation::Horizontal))
            .child(
                button(
                    "menu-archive",
                    p,
                    ButtonVariant::GhostDestructive,
                    ButtonSize::Xs,
                    Some("Archive"),
                    Some(Icon::Archive),
                    archiving,
                )
                .w_full()
                .justify_start()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.request_archive_thread(id_archive.clone(), cx);
                })),
            );

        Some(animated_overlay("anim-thread-menu", surface, rm))
    }

    pub(super) fn scope_menu(&self, cx: &mut Context<Self>, p: &Palette) -> Option<AnyElement> {
        if !self.scope_menu_open {
            return None;
        }
        let rm = self.state.prefs.reduced_motion;
        let known = self.state.known_projects();
        let active_key = self.state.scoped_project_key.as_deref();

        let mut surface = popover_surface(p)
            .id("project-scope-popover")
            .occlude()
            .absolute()
            .top(rem(90.0))
            .left(rem(12.0))
            .w(rem(224.0))
            .p(rem(4.0))
            .gap(px(2.0))
            .child(
                button(
                    "scope-all",
                    p,
                    if active_key.is_none() {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Ghost
                    },
                    ButtonSize::Xs,
                    Some("All projects"),
                    Some(Icon::Folder),
                    false,
                )
                .w_full()
                .justify_start()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.state.scoped_project_key = None;
                    this.scope_menu_open = false;
                    cx.notify();
                })),
            );

        for (idx, (key, name, _)) in known.into_iter().enumerate() {
            let selected = active_key == Some(key.as_str());
            surface = surface.child(
                button(
                    ("scope-proj", idx),
                    p,
                    if selected {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Ghost
                    },
                    ButtonSize::Xs,
                    Some(&name),
                    Some(if selected { Icon::Check } else { Icon::Folder }),
                    false,
                )
                .w_full()
                .justify_start()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.state.scoped_project_key = Some(key.clone());
                    this.scope_menu_open = false;
                    cx.notify();
                })),
            );
        }

        surface = surface.child(separator(p, Orientation::Horizontal)).child(
            button(
                "scope-add-project",
                p,
                ButtonVariant::Ghost,
                ButtonSize::Xs,
                Some("Add project folder…"),
                Some(Icon::Plus),
                false,
            )
            .w_full()
            .justify_start()
            .on_click(cx.listener(|this, _, window, cx| this.prompt_add_project(window, cx))),
        );

        Some(animated_overlay("anim-scope-menu", surface, rm))
    }

    pub(super) fn scenario_menu(&self, cx: &mut Context<Self>, p: &Palette) -> Option<AnyElement> {
        if !self.scenario_menu_open {
            return None;
        }
        let current = self.preview_scenario?;
        let rm = self.state.prefs.reduced_motion;

        let mut surface = popover_surface(p)
            .id("preview-scenario-popover")
            .occlude()
            .absolute()
            .bottom(rem(44.0))
            .left(rem(12.0))
            .w(rem(216.0))
            .p(rem(4.0))
            .gap(px(2.0));

        for (idx, scenario) in PreviewScenario::ALL.into_iter().enumerate() {
            let active = scenario == current;
            surface = surface.child(
                button(
                    ("prev-scen", idx),
                    p,
                    if active {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Ghost
                    },
                    ButtonSize::Xs,
                    Some(scenario.label()),
                    Some(if active { Icon::Check } else { Icon::Sparkles }),
                    false,
                )
                .w_full()
                .justify_start()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.switch_preview_scenario(scenario, cx);
                })),
            );
        }

        surface = surface
            .child(separator(p, Orientation::Horizontal))
            .child(
                button(
                    "prev-shortcuts",
                    p,
                    ButtonVariant::Ghost,
                    ButtonSize::Xs,
                    Some("Keyboard shortcuts"),
                    Some(Icon::Code),
                    false,
                )
                .w_full()
                .justify_start()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.scenario_menu_open = false;
                    this.shortcuts_open = true;
                    cx.notify();
                })),
            )
            .child(
                button(
                    "prev-toggle-motion",
                    p,
                    ButtonVariant::Ghost,
                    ButtonSize::Xs,
                    Some(if rm {
                        "Reduced motion: On"
                    } else {
                        "Reduced motion: Off"
                    }),
                    None,
                    false,
                )
                .w_full()
                .justify_start()
                .on_click(cx.listener(|this, _, _, cx| this.toggle_reduced_motion(cx))),
            );

        Some(animated_overlay("anim-scenario-menu", surface, rm))
    }
}
