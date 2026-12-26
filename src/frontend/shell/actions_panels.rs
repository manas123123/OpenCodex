//! Docked right panel, terminal drawer, extensions, usage, and preview scenario actions.

use std::time::Duration;

use gpui::{Context, Focusable, Window};

use crate::frontend::{
    overlays::{ConfirmAction, ConfirmDialogState, ToastTone},
    panels::terminal::{TerminalLine, TerminalLineTone},
    preview::{self, PreviewScenario},
};

use super::{AppShell, BackendPort};

impl AppShell {
    /// Keeps docked panels mounted only while open or during their close spring (~350ms),
    /// unmounting them afterward so closed panels incur zero layout/diff-parsing cost.
    pub(crate) fn sync_panel_mounts(&mut self, cx: &mut Context<Self>) {
        if self.state.prefs.navigation {
            self.sidebar_mounted = true;
        }
        if self.right_panel.open {
            self.right_panel_mounted = true;
        }
        if self.terminal.open {
            self.terminal_mounted = true;
        }
        let any_closing = (!self.state.prefs.navigation && self.sidebar_mounted)
            || (!self.right_panel.open && self.right_panel_mounted)
            || (!self.terminal.open && self.terminal_mounted);
        if !any_closing {
            self.panel_unmount_task = None;
            return;
        }
        if self.state.prefs.reduced_motion {
            self.sidebar_mounted = self.state.prefs.navigation;
            self.right_panel_mounted = self.right_panel.open;
            self.terminal_mounted = self.terminal.open;
            self.panel_unmount_task = None;
            return;
        }
        self.panel_unmount_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(350))
                .await;
            let _ = this.update(cx, |this, cx| {
                let mut changed = false;
                if !this.state.prefs.navigation && this.sidebar_mounted {
                    this.sidebar_mounted = false;
                    changed = true;
                }
                if !this.right_panel.open && this.right_panel_mounted {
                    this.right_panel_mounted = false;
                    changed = true;
                }
                if !this.terminal.open && this.terminal_mounted {
                    this.terminal_mounted = false;
                    changed = true;
                }
                this.panel_unmount_task = None;
                if changed {
                    cx.notify();
                }
            });
        }));
    }

    pub(crate) fn set_right_panel_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.right_panel.open = open;
        self.sync_panel_mounts(cx);
        cx.notify();
    }

    pub(crate) fn set_terminal_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.terminal.open = open;
        self.sync_panel_mounts(cx);
        cx.notify();
    }

    pub(crate) fn toggle_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.terminal.open = !self.terminal.open;
        if self.terminal.open {
            self.terminal_input.focus_handle(cx).focus(window, cx);
        }
        self.sync_panel_mounts(cx);
        cx.notify();
    }

    pub(super) fn submit_terminal_command(&mut self, cmd: String, cx: &mut Context<Self>) {
        if cmd.trim().is_empty() {
            return;
        }
        if self.backend.is_preview() {
            preview::actions::submit_terminal_command(self, &cmd);
            cx.notify();
            return;
        }
        let Some(cwd) = self
            .state
            .active_project_path()
            .filter(|p| p.is_absolute())
            .map(ToOwned::to_owned)
        else {
            self.state.notice =
                Some("Select an absolute project folder before running commands.".into());
            cx.notify();
            return;
        };
        self.live.terminal_generation = self.live.terminal_generation.wrapping_add(1);
        let generation = self.live.terminal_generation;
        if let Some(tab) = self.terminal.active_tab_mut() {
            tab.lines.push(TerminalLine {
                tone: TerminalLineTone::Command,
                text: format!("$ {cmd}"),
            });
        }
        if let BackendPort::Live(client) = &self.backend
            && let Err(err) = client.run_command(cwd, cmd, generation)
            && let Some(tab) = self.terminal.active_tab_mut()
        {
            tab.lines.push(TerminalLine {
                tone: TerminalLineTone::Stderr,
                text: err,
            });
        }
        cx.notify();
    }

    pub(crate) fn refresh_extensions_view(&mut self, cx: &mut Context<Self>) {
        if let Some(scenario) = self.preview_scenario {
            preview::actions::refresh_extensions(self, scenario, cx);
        } else if let BackendPort::Live(client) = &self.backend {
            let cwd = self
                .state
                .active_project_path()
                .map(ToOwned::to_owned)
                .unwrap_or_default();
            for kind in [
                crate::codex::Library::Skills,
                crate::codex::Library::Plugins,
                crate::codex::Library::Mcp,
            ] {
                if let Err(err) = client.library(kind, cwd.clone()) {
                    self.state.notice = Some(format!("Could not refresh extensions: {err}"));
                }
            }
        }
        cx.notify();
    }

    pub(crate) fn toggle_skill_entry(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.backend.is_preview() {
            if let Some((name, enabled)) = self.extensions.toggle_skill(id) {
                self.push_toast(
                    if enabled {
                        ToastTone::Success
                    } else {
                        ToastTone::Info
                    },
                    format!("{} {name}", if enabled { "Enabled" } else { "Disabled" }),
                    None,
                    cx,
                );
            }
            cx.notify();
            return;
        }
        if let Some(action) = self.live.library_actions.get(id).cloned()
            && let BackendPort::Live(client) = &self.backend
            && let Err(err) = client.change_library(action)
        {
            self.push_toast(ToastTone::Error, "Could not update skill", Some(err), cx);
        }
        cx.notify();
    }

    pub(crate) fn install_plugin_entry(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.backend.is_preview() {
            if let Some(name) = self.extensions.install_plugin(id) {
                self.push_toast(
                    ToastTone::Success,
                    format!("Installed {name}"),
                    Some("Plugin enabled in preview state.".into()),
                    cx,
                );
            }
            cx.notify();
            return;
        }
        if let Some(action) = self.live.library_actions.get(id).cloned()
            && let BackendPort::Live(client) = &self.backend
            && let Err(err) = client.change_library(action)
        {
            self.push_toast(ToastTone::Error, "Could not install plugin", Some(err), cx);
        }
        cx.notify();
    }

    pub(crate) fn request_uninstall_plugin(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(name) = self
            .extensions
            .plugins
            .iter()
            .find(|p| p.id == id && p.installed)
            .map(|p| p.name.clone())
        else {
            return;
        };
        self.confirm_dialog = Some(ConfirmDialogState {
            title: format!("Uninstall {name}?"),
            description: "The plugin will be disabled and removed from this preview workspace."
                .into(),
            confirm_label: "Uninstall".into(),
            destructive: true,
            action: ConfirmAction::UninstallPlugin(id.to_owned()),
        });
        cx.notify();
    }

    pub(crate) fn refresh_usage_view(&mut self, cx: &mut Context<Self>) {
        if let Some(scenario) = self.preview_scenario {
            preview::actions::refresh_usage(self, scenario, cx);
        } else if let BackendPort::Live(client) = &self.backend
            && let Err(err) = client.usage()
        {
            self.push_toast(ToastTone::Error, "Could not refresh usage", Some(err), cx);
        }
        cx.notify();
    }

    pub(super) fn switch_preview_scenario(
        &mut self,
        scenario: PreviewScenario,
        cx: &mut Context<Self>,
    ) {
        if !self.backend.is_preview() {
            return;
        }
        preview::actions::switch_scenario(self, scenario, cx);
    }
}
