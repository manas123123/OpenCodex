//! Docked right panel, terminal drawer, extensions, usage, and preview scenario actions.

use std::time::Duration;

use gpui::{Context, Focusable, Window};

use crate::frontend::{
    overlays::{ConfirmAction, ConfirmDialogState, ToastQueue, ToastTone},
    panels::run_preview_command,
    preview::{
        PreviewScenario, build_scenario_state, populate_composer_fixtures,
        populate_extensions_fixtures, populate_usage_fixtures,
    },
    transcript::model::TranscriptViewState,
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
        if matches!(self.backend, BackendPort::Preview) {
            if let Some(tab) = self.terminal.active_tab_mut() {
                run_preview_command(tab, &cmd);
            }
        } else {
            self.state.notice = Some("Interactive host PTY connects in Phase 2.".into());
        }
        cx.notify();
    }

    pub(crate) fn refresh_extensions_view(&mut self, cx: &mut Context<Self>) {
        if let Some(scenario) = self.preview_scenario {
            populate_extensions_fixtures(scenario, &mut self.extensions);
            self.push_toast(
                ToastTone::Success,
                "Extensions refreshed",
                Some("Loaded preview Skills, Plugins, and MCP fixtures.".into()),
                cx,
            );
        } else {
            self.push_toast(
                ToastTone::Info,
                "Phase 2 required",
                Some("Live skills/plugins/MCP queries connect in Phase 2.".into()),
                cx,
            );
        }
        cx.notify();
    }

    pub(crate) fn toggle_skill_entry(&mut self, id: &str, cx: &mut Context<Self>) {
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
    }

    pub(crate) fn install_plugin_entry(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(name) = self.extensions.install_plugin(id) {
            self.push_toast(
                ToastTone::Success,
                format!("Installed {name}"),
                Some("Plugin enabled in preview state.".into()),
                cx,
            );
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
            populate_usage_fixtures(scenario, &mut self.usage);
            self.usage.last_refreshed = "Refreshed just now (preview)".into();
            self.push_toast(ToastTone::Success, "Usage telemetry refreshed", None, cx);
        } else {
            self.push_toast(
                ToastTone::Info,
                "Phase 2 required",
                Some("Live usage polling connects to codex app-server in Phase 2.".into()),
                cx,
            );
        }
        cx.notify();
    }

    pub(super) fn switch_preview_scenario(
        &mut self,
        scenario: PreviewScenario,
        cx: &mut Context<Self>,
    ) {
        if !matches!(self.backend, BackendPort::Preview) {
            return;
        }
        self.preview_stream_task = None;
        self.preview_scenario = Some(scenario);
        self.state = build_scenario_state(scenario, self.state.prefs.clone());
        populate_composer_fixtures(scenario, &mut self.composer);
        populate_usage_fixtures(scenario, &mut self.usage);
        populate_extensions_fixtures(scenario, &mut self.extensions);
        self.transcript_view = TranscriptViewState::default();
        self.renaming_thread = None;
        self.confirm_dialog = None;
        self.shortcuts_open = false;
        self.toasts = ToastQueue::default();
        if scenario == PreviewScenario::Showcase {
            self.right_panel.open = true;
            self.terminal.open = true;
            if let Some(tab) = self.terminal.active_tab_mut() {
                tab.lines.clear();
                run_preview_command(tab, "git status");
                run_preview_command(tab, "cargo test");
            }
        } else if matches!(
            scenario,
            PreviewScenario::Empty | PreviewScenario::Disconnected
        ) {
            self.right_panel.open = false;
            self.terminal.open = false;
        }
        self.sync_panel_mounts(cx);
        self.close_popovers();
        self.search_input.update(cx, |i, cx| i.clear(cx));
        self.find_input.update(cx, |i, cx| i.clear(cx));
        self.review_arg_input.update(cx, |i, cx| i.clear(cx));
        self.sync_transcript_list();
        self.sync_composer_editor_for_active_thread(cx);
        self.push_toast(
            ToastTone::Info,
            format!("Preview: {}", scenario.label()),
            None,
            cx,
        );
        cx.notify();
    }
}
