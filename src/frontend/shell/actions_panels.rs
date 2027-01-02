//! Docked right panel, terminal drawer, extensions, usage, and preview scenario actions.

use std::time::Duration;

use gpui::{Context, Focusable, Window};

use crate::frontend::{
    overlays::{ConfirmAction, ConfirmDialogState, ToastTone},
    panels::terminal::{
        LiveTerminalSession, TerminalLine, TerminalLineTone, estimate_grid_size,
        grid::TerminalEmulator,
        pty::{PtyEvent, PtySession, terminal_query_replies},
    },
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
            if self.backend.is_preview() {
                self.terminal_input.focus_handle(cx).focus(window, cx);
            } else {
                let id = self.terminal.active_tab_id.clone();
                self.ensure_live_terminal_tab(&id, window, cx);
                self.terminal_focus.focus(window, cx);
            }
        } else {
            self.root_focus.focus(window, cx);
        }
        self.sync_panel_mounts(cx);
        cx.notify();
    }

    /// Spawns a persistent ConPTY shell session for `tab_id` if not already running (live mode only).
    pub(crate) fn ensure_live_terminal_tab(
        &mut self,
        tab_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.backend.is_preview() {
            return;
        }
        let already_running = self
            .terminal
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .is_some_and(|t| t.live.is_some());
        if already_running {
            return;
        }
        let vp_w = f32::from(window.bounds().size.width);
        let (rows, cols) = estimate_grid_size(f32::from(self.terminal.height), vp_w);
        let cwd = self.state.active_project_path().map(ToOwned::to_owned);
        let preferred = (!self.state.prefs.terminal_shell.trim().is_empty())
            .then_some(self.state.prefs.terminal_shell.as_str());
        match PtySession::spawn(cwd.as_deref(), rows, cols, preferred) {
            Ok(pty) => {
                let rx = pty.rx.clone();
                let tab_id_owned = tab_id.to_owned();
                let entity = cx.weak_entity();
                let reader_task = window.spawn(cx, async move |cx| {
                    while let Ok(first) = rx.recv().await {
                        let mut chunks = Vec::with_capacity(4);
                        chunks.push(first);
                        let mut bytes_total = match &chunks[0] {
                            PtyEvent::Output(b) => b.len(),
                            PtyEvent::Exited => 0,
                        };
                        while chunks.len() < 32
                            && bytes_total < 64 * 1024
                            && let Ok(more) = rx.try_recv()
                        {
                            if let PtyEvent::Output(b) = &more {
                                bytes_total += b.len();
                            }
                            chunks.push(more);
                        }
                        let keep_going = cx.update(|_, cx| {
                            entity.update(cx, |this, cx| {
                                if let Some(tab) =
                                    this.terminal.tabs.iter_mut().find(|t| t.id == tab_id_owned)
                                    && let Some(live) = &mut tab.live
                                {
                                    for ev in chunks {
                                        match ev {
                                            PtyEvent::Output(bytes) => {
                                                live.emulator.process(&bytes);
                                                let (row, col) = live.emulator.cursor_position();
                                                for reply in
                                                    terminal_query_replies(&bytes, row, col)
                                                {
                                                    let _ = live.pty.write_bytes(&reply);
                                                }
                                            }
                                            PtyEvent::Exited => live.emulator.exited = true,
                                        }
                                    }
                                    if this.terminal.open && this.window_visible {
                                        cx.notify();
                                    }
                                }
                            })
                        });
                        if !matches!(keep_going, Ok(Ok(()))) {
                            break;
                        }
                    }
                });
                if let Some(tab) = self.terminal.tabs.iter_mut().find(|t| t.id == tab_id) {
                    tab.live = Some(LiveTerminalSession {
                        emulator: TerminalEmulator::new(rows, cols),
                        pty,
                        _reader_task: reader_task,
                    });
                }
            }
            Err(err) => {
                if let Some(tab) = self.terminal.tabs.iter_mut().find(|t| t.id == tab_id) {
                    tab.lines = vec![TerminalLine {
                        tone: TerminalLineTone::Stderr,
                        text: format!("Could not start interactive terminal: {err}"),
                    }];
                }
            }
        }
    }

    pub(crate) fn resize_active_live_terminal(&mut self, window: &Window) {
        if self.backend.is_preview() {
            return;
        }
        let vp_w = f32::from(window.bounds().size.width);
        let (rows, cols) = estimate_grid_size(f32::from(self.terminal.height), vp_w);
        for tab in &mut self.terminal.tabs {
            if let Some(live) = &mut tab.live {
                live.emulator.resize(rows, cols);
                live.pty.resize(rows, cols);
            }
        }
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
            self.live.extensions_fetching = true;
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
                    self.live.extensions_fetching = false;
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

    pub(crate) fn open_extensions(&mut self, cx: &mut Context<Self>) {
        self.state.route = crate::frontend::state::ShellRoute::Extensions;
        if !self.backend.is_preview() && !self.live.extensions_loaded {
            self.live.extensions_loaded = true;
            self.refresh_extensions_view(cx);
        } else {
            cx.notify();
        }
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
        let description = if self.backend.is_preview() {
            "The plugin will be disabled and removed from this preview workspace.".into()
        } else {
            "The plugin will be uninstalled via the connected Codex App Server.".into()
        };
        self.confirm_dialog = Some(ConfirmDialogState {
            title: format!("Uninstall {name}?"),
            description,
            confirm_label: "Uninstall".into(),
            destructive: true,
            action: ConfirmAction::UninstallPlugin(id.to_owned()),
        });
        cx.notify();
    }

    pub(crate) fn open_usage(&mut self, cx: &mut Context<Self>) {
        self.state.route = crate::frontend::state::ShellRoute::Usage;
        if !self.backend.is_preview() && self.usage.rate_limits.is_empty() {
            self.refresh_usage_view(cx);
        } else {
            cx.notify();
        }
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
