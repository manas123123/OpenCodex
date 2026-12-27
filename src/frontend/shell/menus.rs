//! Floating context and selector menus anchored in the shell header and sidebar.

use gpui::{AnyElement, Context, div, prelude::*, px, rgba};

use crate::frontend::{
    icons::Icon,
    preview::PreviewScenario,
    primitives::{
        ButtonSize, ButtonVariant, Orientation, animated_overlay, button, popover_surface,
        separator,
    },
    state::SidebarSort,
    theme::{Palette, Radius, TypeScale, rem},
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
            .w(rem(196.0))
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
            .when(!self.state.prefs.sidebar_labels.is_empty(), |col| {
                let current_label = self.state.prefs.thread_groups.get(&thread.id).cloned();
                let mut col = col.child(separator(p, Orientation::Horizontal)).child(
                    div()
                        .px(rem(8.0))
                        .py(rem(3.0))
                        .text_size(TypeScale::XS2)
                        .text_color(rgba(p.muted_foreground))
                        .child(if current_label.is_some() {
                            "Move to collection"
                        } else {
                            "Add to collection"
                        }),
                );
                for (idx, label) in self.state.prefs.sidebar_labels.iter().enumerate() {
                    let lid = label.id.clone();
                    let tid = thread.id.clone();
                    let active = current_label.as_deref() == Some(label.id.as_str());
                    col = col.child(
                        button(
                            ("menu-thread-grp", idx),
                            p,
                            if active {
                                ButtonVariant::Secondary
                            } else {
                                ButtonVariant::Ghost
                            },
                            ButtonSize::Xs,
                            Some(&label.name),
                            Some(if active { Icon::Check } else { Icon::Folder }),
                            false,
                        )
                        .w_full()
                        .justify_start()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.assign_thread_to_label(&tid, Some(lid.clone()), cx);
                        })),
                    );
                }
                if current_label.is_some() {
                    let tid = thread.id.clone();
                    col = col.child(
                        button(
                            "menu-thread-ungrp",
                            p,
                            ButtonVariant::Ghost,
                            ButtonSize::Xs,
                            Some("Remove from collection"),
                            Some(Icon::X),
                            false,
                        )
                        .w_full()
                        .justify_start()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.assign_thread_to_label(&tid, None, cx);
                        })),
                    );
                }
                col
            })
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

    pub(super) fn label_menu(&self, cx: &mut Context<Self>, p: &Palette) -> Option<AnyElement> {
        let target_id = self.label_menu_target.clone()?;
        let idx = self
            .state
            .prefs
            .sidebar_labels
            .iter()
            .position(|l| l.id == target_id)?;
        let total = self.state.prefs.sidebar_labels.len();
        let rm = self.state.prefs.reduced_motion;

        let id_ren = target_id.clone();
        let id_col = target_id.clone();
        let id_up = target_id.clone();
        let id_dn = target_id.clone();
        let id_del = target_id.clone();

        let surface = popover_surface(p)
            .id("label-action-popover")
            .occlude()
            .absolute()
            .top(rem(140.0))
            .left(rem(f32::from(self.state.prefs.left_width) - 16.0))
            .w(rem(184.0))
            .p(rem(4.0))
            .gap(px(2.0))
            .child(
                button(
                    "lbl-menu-rename",
                    p,
                    ButtonVariant::Ghost,
                    ButtonSize::Xs,
                    Some("Rename collection"),
                    Some(Icon::Pencil),
                    false,
                )
                .w_full()
                .justify_start()
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.begin_rename_label(id_ren.clone(), window, cx);
                })),
            )
            .child(
                button(
                    "lbl-menu-color",
                    p,
                    ButtonVariant::Ghost,
                    ButtonSize::Xs,
                    Some("Cycle color"),
                    Some(Icon::Sparkles),
                    false,
                )
                .w_full()
                .justify_start()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.cycle_label_color(&id_col, cx);
                })),
            )
            .child(
                button(
                    "lbl-menu-up",
                    p,
                    ButtonVariant::Ghost,
                    ButtonSize::Xs,
                    Some("Move up"),
                    Some(Icon::ArrowUp),
                    idx == 0,
                )
                .w_full()
                .justify_start()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.move_label_by(&id_up, -1, cx);
                })),
            )
            .child(
                button(
                    "lbl-menu-down",
                    p,
                    ButtonVariant::Ghost,
                    ButtonSize::Xs,
                    Some("Move down"),
                    Some(Icon::ArrowDown),
                    idx + 1 >= total,
                )
                .w_full()
                .justify_start()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.move_label_by(&id_dn, 1, cx);
                })),
            )
            .child(separator(p, Orientation::Horizontal))
            .child(
                button(
                    "lbl-menu-delete",
                    p,
                    ButtonVariant::GhostDestructive,
                    ButtonSize::Xs,
                    Some("Delete collection"),
                    Some(Icon::Trash),
                    false,
                )
                .w_full()
                .justify_start()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.delete_label(&id_del, cx);
                })),
            );

        Some(animated_overlay("anim-label-menu", surface, rm))
    }

    pub(super) fn project_menu(&self, cx: &mut Context<Self>, p: &Palette) -> Option<AnyElement> {
        let project_key = self.project_menu_target.clone()?;
        let rm = self.state.prefs.reduced_motion;
        let current_label = self.state.prefs.project_groups.get(&project_key).cloned();
        let path_opt = self
            .state
            .known_projects()
            .into_iter()
            .find(|(k, _, _)| k == &project_key)
            .map(|(_, _, path)| path);

        let mut surface = popover_surface(p)
            .id("project-action-popover")
            .occlude()
            .absolute()
            .top(rem(140.0))
            .left(rem(f32::from(self.state.prefs.left_width) - 16.0))
            .w(rem(196.0))
            .p(rem(4.0))
            .gap(px(2.0));

        if let Some(path) = path_opt {
            surface = surface.child(
                button(
                    "proj-menu-new",
                    p,
                    ButtonVariant::Ghost,
                    ButtonSize::Xs,
                    Some("New thread in project"),
                    Some(Icon::Plus),
                    false,
                )
                .w_full()
                .justify_start()
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.state.add_project(path.clone());
                    this.save_prefs(cx);
                    this.start_new_thread(window, cx);
                })),
            );
        }

        let pk_rename = project_key.clone();
        surface = surface.child(
            button(
                "proj-menu-rename",
                p,
                ButtonVariant::Ghost,
                ButtonSize::Xs,
                Some("Rename display name…"),
                Some(Icon::Pencil),
                false,
            )
            .w_full()
            .justify_start()
            .on_click(cx.listener(move |this, _, window, cx| {
                this.begin_rename_project_display(pk_rename.clone(), window, cx);
            })),
        );

        if !self.state.prefs.sidebar_labels.is_empty() {
            surface = surface.child(separator(p, Orientation::Horizontal)).child(
                div()
                    .px(rem(8.0))
                    .py(rem(3.0))
                    .text_size(TypeScale::XS2)
                    .text_color(rgba(p.muted_foreground))
                    .child(if current_label.is_some() {
                        "Move to collection"
                    } else {
                        "Add to collection"
                    }),
            );
            for (idx, label) in self.state.prefs.sidebar_labels.iter().enumerate() {
                let lid = label.id.clone();
                let pk = project_key.clone();
                let active = current_label.as_deref() == Some(label.id.as_str());
                surface = surface.child(
                    button(
                        ("proj-menu-grp", idx),
                        p,
                        if active {
                            ButtonVariant::Secondary
                        } else {
                            ButtonVariant::Ghost
                        },
                        ButtonSize::Xs,
                        Some(&label.name),
                        Some(if active { Icon::Check } else { Icon::Folder }),
                        false,
                    )
                    .w_full()
                    .justify_start()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.assign_project_to_label(&pk, Some(lid.clone()), cx);
                    })),
                );
            }
            if current_label.is_some() {
                let pk = project_key.clone();
                surface = surface.child(
                    button(
                        "proj-menu-ungrp",
                        p,
                        ButtonVariant::Ghost,
                        ButtonSize::Xs,
                        Some("Remove from collection"),
                        Some(Icon::X),
                        false,
                    )
                    .w_full()
                    .justify_start()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.assign_project_to_label(&pk, None, cx);
                    })),
                );
            }
        }

        let is_hidden = self.state.is_project_hidden(&project_key);
        let pk_hide = project_key.clone();
        surface = surface.child(separator(p, Orientation::Horizontal)).child(
            button(
                "proj-menu-hide",
                p,
                ButtonVariant::Ghost,
                ButtonSize::Xs,
                Some(if is_hidden {
                    "Show in Projects"
                } else {
                    "Hide from Projects"
                }),
                Some(Icon::Eye),
                false,
            )
            .w_full()
            .justify_start()
            .on_click(cx.listener(move |this, _, _, cx| {
                if is_hidden {
                    if this.state.restore_project(&pk_hide) {
                        this.close_popovers();
                        this.save_prefs(cx);
                    }
                } else {
                    this.hide_project(&pk_hide, cx);
                }
            })),
        );

        Some(animated_overlay("anim-project-menu", surface, rm))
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

        let current_sort = self.state.prefs.sidebar_sort;
        let sort_row = div()
            .flex()
            .items_center()
            .gap(px(2.0))
            .p(px(2.0))
            .rounded(Radius::MD)
            .bg(rgba(p.muted))
            .children(SidebarSort::ALL.into_iter().enumerate().map(|(idx, mode)| {
                let active = current_sort == mode;
                button(
                    ("scope-sort", idx),
                    p,
                    if active {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::GhostMuted
                    },
                    ButtonSize::Micro,
                    Some(mode.label()),
                    None,
                    false,
                )
                .flex_1()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_sidebar_sort(mode, cx);
                }))
            }));

        let hidden_count = self.state.prefs.hidden_projects.len();
        surface = surface
            .child(separator(p, Orientation::Horizontal))
            .child(
                div()
                    .px(rem(8.0))
                    .py(rem(2.0))
                    .text_size(TypeScale::XS2)
                    .text_color(rgba(p.muted_foreground))
                    .child("Sort order"),
            )
            .child(sort_row)
            .child(separator(p, Orientation::Horizontal))
            .child(
                button(
                    "scope-collapse-all",
                    p,
                    ButtonVariant::Ghost,
                    ButtonSize::Xs,
                    Some("Collapse all projects"),
                    Some(Icon::Minimize2),
                    false,
                )
                .w_full()
                .justify_start()
                .on_click(cx.listener(|this, _, _, cx| this.collapse_all_projects(cx))),
            )
            .when(hidden_count > 0, |col| {
                col.child(
                    button(
                        "scope-restore-hidden",
                        p,
                        ButtonVariant::Ghost,
                        ButtonSize::Xs,
                        Some(&format!("Restore hidden projects ({hidden_count})")),
                        Some(Icon::Eye),
                        false,
                    )
                    .w_full()
                    .justify_start()
                    .on_click(cx.listener(|this, _, _, cx| this.restore_all_hidden_projects(cx))),
                )
            })
            .child(
                button(
                    "scope-new-group",
                    p,
                    ButtonVariant::Ghost,
                    ButtonSize::Xs,
                    Some("New collection…"),
                    Some(Icon::Plus),
                    false,
                )
                .w_full()
                .justify_start()
                .on_click(cx.listener(|this, _, window, cx| this.begin_create_label(window, cx))),
            )
            .when(!self.backend.is_preview(), |col| {
                col.child(
                    button(
                        "scope-refresh-threads",
                        p,
                        ButtonVariant::Ghost,
                        ButtonSize::Xs,
                        Some("Refresh threads"),
                        Some(Icon::RefreshCw),
                        false,
                    )
                    .w_full()
                    .justify_start()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.close_popovers();
                        this.refresh_threads(cx);
                    })),
                )
            })
            .child(
                button(
                    "scope-add-project",
                    p,
                    ButtonVariant::Ghost,
                    ButtonSize::Xs,
                    Some("Add project folder…"),
                    Some(Icon::Folder),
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
