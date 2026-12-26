//! Workspace, theme, layout, navigation, thread lifecycle, and rename actions.

use std::time::Duration;

use gpui::{Context, Focusable, PathPromptOptions, Window, px};

use crate::{
    codex::Event,
    frontend::{
        overlays::{ConfirmAction, ConfirmDialogState, ToastTone},
        panels::RIGHT_PANEL_DEFAULT_WIDTH,
        state::{
            RenameCommit, SIDEBAR_DEFAULT_WIDTH, SIDEBAR_OVERLAY_BREAKPOINT, ThemePreference,
            UI_SCALE_DEFAULT, resolve_rename_commit, step_ui_scale, ui_rem_px,
        },
    },
};

use super::{AppShell, BackendPort, ThreadMenuAnchor};

impl AppShell {
    pub(super) fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.theme = self.theme.toggled();
        self.state.prefs.theme = if self.theme.is_dark() {
            ThemePreference::Dark
        } else {
            ThemePreference::Light
        };
        let p = *self.theme.palette();
        self.search_input.update(cx, |i, _| i.set_palette(p));
        self.rename_input.update(cx, |i, _| i.set_palette(p));
        self.find_input.update(cx, |i, _| i.set_palette(p));
        self.review_arg_input.update(cx, |i, _| i.set_palette(p));
        self.terminal_input.update(cx, |i, _| i.set_palette(p));
        self.extensions_search_input
            .update(cx, |i, _| i.set_palette(p));
        self.composer_editor.update(cx, |e, _| e.set_palette(p));
        self.save_prefs(cx);
    }

    pub(crate) fn set_theme_preference(
        &mut self,
        pref: ThemePreference,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.state.prefs.theme = pref;
        let system_dark = matches!(
            window.appearance(),
            gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark
        );
        self.theme = pref.resolve(system_dark);
        let p = *self.theme.palette();
        self.search_input.update(cx, |i, _| i.set_palette(p));
        self.rename_input.update(cx, |i, _| i.set_palette(p));
        self.find_input.update(cx, |i, _| i.set_palette(p));
        self.review_arg_input.update(cx, |i, _| i.set_palette(p));
        self.terminal_input.update(cx, |i, _| i.set_palette(p));
        self.extensions_search_input
            .update(cx, |i, _| i.set_palette(p));
        self.composer_editor.update(cx, |e, _| e.set_palette(p));
        self.save_prefs(cx);
    }

    pub(crate) fn adjust_ui_scale(
        &mut self,
        delta: i16,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let next = step_ui_scale(self.state.prefs.ui_scale_percent, delta);
        if next != self.state.prefs.ui_scale_percent {
            self.state.prefs.ui_scale_percent = next;
            window.set_rem_size(px(ui_rem_px(next)));
            self.save_prefs(cx);
        }
    }

    pub(crate) fn reset_ui_scale(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.prefs.ui_scale_percent != UI_SCALE_DEFAULT {
            self.state.prefs.ui_scale_percent = UI_SCALE_DEFAULT;
            window.set_rem_size(px(ui_rem_px(UI_SCALE_DEFAULT)));
            self.save_prefs(cx);
        }
    }

    pub(crate) fn reset_panel_layout(&mut self, cx: &mut Context<Self>) {
        self.state.prefs.left_width = SIDEBAR_DEFAULT_WIDTH;
        self.right_panel.width = RIGHT_PANEL_DEFAULT_WIDTH;
        self.push_toast(
            ToastTone::Success,
            "Panel layout reset",
            Some("Restored default sidebar and right panel widths.".into()),
            cx,
        );
        self.save_prefs(cx);
    }

    pub(crate) fn push_toast(
        &mut self,
        tone: ToastTone,
        title: impl Into<String>,
        description: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let id = self.toasts.push(tone, title, description);
        let timer = cx.background_executor().timer(Duration::from_millis(4500));
        cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |this, cx| {
                if this.toasts.dismiss(id) {
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn accept_confirm_dialog(&mut self, cx: &mut Context<Self>) {
        let Some(dialog) = self.confirm_dialog.take() else {
            return;
        };
        match dialog.action {
            ConfirmAction::ArchiveThread(id) => {
                self.archive_thread(id, cx);
            }
            ConfirmAction::UninstallPlugin(id) => {
                if let Some(name) = self.extensions.uninstall_plugin(&id) {
                    self.push_toast(
                        ToastTone::Info,
                        format!("Uninstalled {name}"),
                        Some("Plugin removed in preview state.".into()),
                        cx,
                    );
                }
                cx.notify();
            }
        }
    }

    pub(super) fn request_archive_thread(&mut self, id: String, cx: &mut Context<Self>) {
        let title = self
            .state
            .threads
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.title.clone())
            .unwrap_or_else(|| "this thread".into());
        self.close_popovers();
        self.confirm_dialog = Some(ConfirmDialogState {
            title: "Archive thread?".into(),
            description: format!(
                "\"{title}\" will be moved out of the active sidebar list. You can restore archived threads in Phase 2."
            ),
            confirm_label: "Archive".into(),
            destructive: true,
            action: ConfirmAction::ArchiveThread(id),
        });
        cx.notify();
    }

    pub(crate) fn toggle_reduced_motion(&mut self, cx: &mut Context<Self>) {
        self.state.prefs.reduced_motion = !self.state.prefs.reduced_motion;
        self.save_prefs(cx);
    }

    pub(super) fn toggle_sidebar(&mut self, window: &Window, cx: &mut Context<Self>) {
        if f32::from(window.bounds().size.width) < SIDEBAR_OVERLAY_BREAKPOINT {
            self.mobile_sidebar_open = !self.mobile_sidebar_open;
            cx.notify();
        } else {
            self.state.prefs.navigation = !self.state.prefs.navigation;
            self.sync_panel_mounts(cx);
            self.save_prefs(cx);
        }
    }

    pub(super) fn go_back(&mut self, cx: &mut Context<Self>) {
        if self.state.go_back() {
            self.close_popovers();
            self.sync_transcript_list();
            self.sync_composer_editor_for_active_thread(cx);
            cx.notify();
        }
    }

    pub(super) fn go_forward(&mut self, cx: &mut Context<Self>) {
        if self.state.go_forward() {
            self.close_popovers();
            self.sync_transcript_list();
            self.sync_composer_editor_for_active_thread(cx);
            cx.notify();
        }
    }

    pub(super) fn start_new_thread(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.navigate_to(None);
        self.renaming_thread = None;
        self.close_popovers();
        self.mobile_sidebar_open = false;
        self.sync_transcript_list();
        self.sync_composer_editor_for_active_thread(cx);
        self.composer_editor.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    pub(super) fn select_thread(&mut self, id: String, cx: &mut Context<Self>) {
        self.state.navigate_to(Some(id));
        self.renaming_thread = None;
        self.close_popovers();
        self.mobile_sidebar_open = false;
        self.sync_transcript_list();
        self.sync_composer_editor_for_active_thread(cx);
        cx.notify();
    }

    pub(super) fn clear_search(&mut self, cx: &mut Context<Self>) {
        self.search_input.update(cx, |input, cx| input.clear(cx));
        self.state.search_query.clear();
        cx.notify();
    }

    pub(super) fn toggle_pin(&mut self, id: &str, cx: &mut Context<Self>) {
        let pinned = self.state.toggle_pin(id);
        self.close_popovers();
        self.push_toast(
            ToastTone::Info,
            if pinned {
                "Thread pinned"
            } else {
                "Thread unpinned"
            },
            None,
            cx,
        );
        self.save_prefs(cx);
    }

    pub(super) fn toggle_thread_menu(
        &mut self,
        id: String,
        anchor: ThreadMenuAnchor,
        cx: &mut Context<Self>,
    ) {
        if self.thread_menu_target.as_deref() == Some(id.as_str())
            && self.thread_menu_anchor == anchor
        {
            self.thread_menu_target = None;
        } else {
            self.thread_menu_target = Some(id);
            self.thread_menu_anchor = anchor;
            self.scope_menu_open = false;
            self.scenario_menu_open = false;
        }
        cx.notify();
    }

    pub(super) fn close_popovers(&mut self) {
        self.thread_menu_target = None;
        self.scope_menu_open = false;
        self.scenario_menu_open = false;
        self.composer.active_popover = None;
        self.composer.preview_access_hover = None;
    }

    // -------------------------------------------------------------------------
    // M4 Composer actions (unified across --preview and --new-app)
    // -------------------------------------------------------------------------

    pub(super) fn begin_rename(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(title) = self
            .state
            .threads
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.title.clone())
        else {
            return;
        };
        self.state.navigate_to(Some(id.clone()));
        self.sync_transcript_list();
        self.renaming_thread = Some(id);
        self.abandon_rename_on_blur = false;
        self.close_popovers();
        self.rename_input
            .update(cx, |input, cx| input.set_value_selected(title, cx));
        self.rename_input.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    pub(super) fn commit_rename(&mut self, next: &str, cx: &mut Context<Self>) {
        let Some(id) = self.renaming_thread.take() else {
            return;
        };
        let Some(original) = self
            .state
            .threads
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.title.as_str())
        else {
            return;
        };
        match resolve_rename_commit(next, original) {
            RenameCommit::Commit(title) => match &self.backend {
                BackendPort::Live(client) => {
                    if let Err(err) = client.rename(id, title) {
                        self.state.notice = Some(err);
                    }
                }
                BackendPort::Preview => {
                    self.state.apply_event(Event::ThreadRenamed {
                        id,
                        name: title.clone(),
                    });
                    self.push_toast(ToastTone::Success, "Thread renamed", Some(title), cx);
                }
            },
            RenameCommit::RejectEmpty => {
                self.push_toast(ToastTone::Warning, "Thread title cannot be empty", None, cx);
            }
            RenameCommit::Noop => {}
        }
        cx.notify();
    }

    pub(super) fn archive_thread(&mut self, id: String, cx: &mut Context<Self>) {
        if self.state.archiving.contains(&id) {
            return;
        }
        self.close_popovers();
        match &self.backend {
            BackendPort::Live(client) => match client.archive(id.clone()) {
                Ok(()) => {
                    self.state.archiving.insert(id);
                }
                Err(err) => {
                    self.state.notice = Some(err);
                }
            },
            BackendPort::Preview => {
                self.state.apply_event(Event::ThreadArchived(id));
                self.sync_transcript_list();
                self.push_toast(
                    ToastTone::Info,
                    "Thread archived",
                    Some("Removed from preview sidebar.".into()),
                    cx,
                );
            }
        }
        cx.notify();
    }

    pub(crate) fn prompt_add_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_popovers();
        if matches!(self.backend, BackendPort::Preview) {
            let idx = self.state.prefs.projects.len() + 1;
            let sample = std::path::PathBuf::from(format!("C:/dev/preview-project-{idx}"));
            self.state.add_project(sample);
            self.state.notice = Some("Added preview project folder (fixture only)".into());
            self.sync_transcript_list();
            cx.notify();
            return;
        }
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Add a project folder".into()),
        });
        let entity = cx.weak_entity();
        window
            .spawn(cx, async move |cx| {
                let result = picker.await;
                let _ = cx.update(|_, cx| {
                    entity.update(cx, |this, cx| match result {
                        Ok(Ok(Some(paths))) => {
                            if let Some(path) = paths.into_iter().next().filter(|p| p.is_dir()) {
                                this.state.add_project(path);
                                this.sync_transcript_list();
                                this.save_prefs(cx);
                            }
                        }
                        Ok(Err(error)) => {
                            this.state.notice = Some(format!("Could not select folder: {error}"));
                            cx.notify();
                        }
                        _ => {}
                    })
                });
            })
            .detach();
    }
}
