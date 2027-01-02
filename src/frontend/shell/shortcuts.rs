//! Keyboard shortcut dispatch for `AppShell`.

use gpui::{Context, Focusable, KeyDownEvent, Window};

use crate::frontend::state::{SIDEBAR_OVERLAY_BREAKPOINT, ShellRoute, UI_SCALE_STEP};

use super::AppShell;

impl AppShell {
    pub(super) fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mods = event.keystroke.modifiers;
        let key = event.keystroke.key.as_str();

        if key == "escape" {
            if self.transcript_view.modal_mermaid.is_some() {
                self.transcript_view.modal_mermaid = None;
            } else if self.confirm_dialog.is_some() {
                self.confirm_dialog = None;
            } else if self.shortcuts_open {
                self.shortcuts_open = false;
            } else if self.transcript_view.selected_range.is_some() {
                self.transcript_view.clear_selection();
            } else if self.transcript_view.find.open {
                self.close_thread_find(cx);
                self.root_focus.focus(window, cx);
                cx.stop_propagation();
                return;
            } else if self.thread_menu_target.is_some()
                || self.label_menu_target.is_some()
                || self.project_menu_target.is_some()
                || self.scope_menu_open
                || self.scenario_menu_open
                || self.composer.active_popover.is_some()
            {
                self.close_popovers();
            } else if self.editing_label.is_some() {
                self.editing_label = None;
            } else if self.composer.review.open {
                self.composer.review.open = false;
            } else if self.renaming_thread.is_some() {
                self.renaming_thread = None;
            } else if self.mobile_sidebar_open {
                self.mobile_sidebar_open = false;
            } else if self.right_panel.open
                && f32::from(window.bounds().size.width) < SIDEBAR_OVERLAY_BREAKPOINT
            {
                self.right_panel.open = false;
                self.sync_panel_mounts(cx);
            } else if self.state.route.is_utility() {
                self.state.route = ShellRoute::Thread;
            } else {
                return;
            }
            self.root_focus.focus(window, cx);
            cx.notify();
            cx.stop_propagation();
            return;
        }

        // Gate all non-Escape shortcuts while a modal dialog or diagram viewer is open.
        if self.confirm_dialog.is_some() {
            if key == "enter" && !mods.control && !mods.alt && !mods.shift {
                self.accept_confirm_dialog(cx);
                self.root_focus.focus(window, cx);
                cx.stop_propagation();
            }
            return;
        }
        if self.shortcuts_open || self.transcript_view.modal_mermaid.is_some() {
            return;
        }

        if mods.alt && !mods.control && !mods.shift {
            match key {
                "left" => {
                    self.go_back(cx);
                    cx.stop_propagation();
                }
                "right" => {
                    self.go_forward(cx);
                    cx.stop_propagation();
                }
                _ => {}
            }
            return;
        }

        if mods.control && !mods.alt && mods.shift {
            match key {
                "u" | "U" => {
                    self.open_usage(cx);
                    cx.stop_propagation();
                }
                "e" | "E" => {
                    self.open_extensions(cx);
                    cx.stop_propagation();
                }
                _ => {}
            }
            return;
        }

        if mods.control && !mods.alt && !mods.shift && key == "c" {
            let editing_text = self.search_input.focus_handle(cx).is_focused(window)
                || self.label_input.focus_handle(cx).is_focused(window)
                || self.rename_input.focus_handle(cx).is_focused(window)
                || self.find_input.focus_handle(cx).is_focused(window)
                || self.review_arg_input.focus_handle(cx).is_focused(window)
                || self.terminal_input.focus_handle(cx).is_focused(window)
                || self.terminal_focus.is_focused(window)
                || self
                    .extensions_search_input
                    .focus_handle(cx)
                    .is_focused(window)
                || self.composer_editor.focus_handle(cx).is_focused(window);
            if !editing_text
                && let Some(range) = self.transcript_view.selected_range
                && let Some(transcript) = self.active_transcript()
            {
                let text = crate::frontend::transcript::model::extract_selected_items_text(
                    &transcript.items,
                    range,
                );
                if !text.is_empty() {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                    self.push_toast(
                        crate::frontend::overlays::ToastTone::Info,
                        "Copied selected messages",
                        None,
                        cx,
                    );
                    cx.stop_propagation();
                    return;
                }
            }
        }

        if mods.control && !mods.alt && !mods.shift {
            match key {
                "b" => self.toggle_sidebar(window, cx),
                "]" => {
                    let next = !self.right_panel.open;
                    self.set_right_panel_open(next, cx);
                }
                "`" => self.toggle_terminal(window, cx),
                "," => {
                    self.state.route = if self.state.route == ShellRoute::Settings {
                        ShellRoute::Thread
                    } else {
                        ShellRoute::Settings
                    };
                    cx.notify();
                }
                "/" | "?" => {
                    self.shortcuts_open = !self.shortcuts_open;
                    cx.notify();
                }
                "=" | "+" => self.adjust_ui_scale(UI_SCALE_STEP, window, cx),
                "-" => self.adjust_ui_scale(-UI_SCALE_STEP, window, cx),
                "0" => self.reset_ui_scale(window, cx),
                "n" => self.start_new_thread(window, cx),
                "f" => self.open_thread_find(window, cx),
                "k" => {
                    if f32::from(window.bounds().size.width) < SIDEBAR_OVERLAY_BREAKPOINT {
                        self.mobile_sidebar_open = true;
                    } else if !self.state.prefs.navigation {
                        self.state.prefs.navigation = true;
                        self.sync_panel_mounts(cx);
                    }
                    self.search_input.focus_handle(cx).focus(window, cx);
                    cx.notify();
                }
                _ => return,
            }
            cx.stop_propagation();
            return;
        }

        let editing_text = self.search_input.focus_handle(cx).is_focused(window)
            || self.label_input.focus_handle(cx).is_focused(window)
            || self.rename_input.focus_handle(cx).is_focused(window)
            || self.find_input.focus_handle(cx).is_focused(window)
            || self.review_arg_input.focus_handle(cx).is_focused(window)
            || self.terminal_input.focus_handle(cx).is_focused(window)
            || self.terminal_focus.is_focused(window)
            || self
                .extensions_search_input
                .focus_handle(cx)
                .is_focused(window)
            || self.composer_editor.focus_handle(cx).is_focused(window);
        if !editing_text && !mods.control && !mods.alt && !mods.platform {
            match key {
                "f2" => {
                    if let Some(id) = self.state.selected_thread.clone() {
                        self.begin_rename(id, window, cx);
                        cx.stop_propagation();
                    }
                }
                "up" => {
                    if self.state.step_thread_selection(-1) {
                        self.sync_transcript_list();
                        self.sync_composer_editor_for_active_thread(cx);
                        cx.notify();
                    }
                    cx.stop_propagation();
                }
                "down" => {
                    if self.state.step_thread_selection(1) {
                        self.sync_transcript_list();
                        self.sync_composer_editor_for_active_thread(cx);
                        cx.notify();
                    }
                    cx.stop_propagation();
                }
                _ => {}
            }
        }
    }
}
