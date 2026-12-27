//! Resizable bottom Terminal Drawer (`ThreadTerminalDrawer`).
//!
//! - In **live mode**, each tab hosts a persistent native interactive shell
//!   via Windows ConPTY (`portable-pty`) + `vt100` screen buffer with full ANSI
//!   colors, alternate screen support, keyboard control sequences, scrollback,
//!   clipboard copy/paste, dynamic resize, and automatic process cleanup on close.
//! - In **`--preview` mode**, commands run strictly against an in-memory simulator
//!   with ZERO OS process execution.
//!
//! Reference (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/ThreadTerminalDrawer.tsx` (`MIN_DRAWER_HEIGHT = 180`, `MAX_DRAWER_HEIGHT_RATIO = 0.75`)

pub(crate) mod grid;
pub(crate) mod pty;

use gpui::{
    AnimationExt, Bounds, ClipboardItem, Context, Div, Focusable, KeyDownEvent, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollDelta, ScrollEvent, SharedString, Window,
    canvas, div, prelude::*, px, rgba,
};

use crate::frontend::{
    icons::{Icon, icon},
    motion::{Springs, spring_bg_layer, spring_bool, step_in, step_in_block},
    overlays::ToastTone,
    primitives::{ButtonSize, ButtonVariant, icon_button, panel_tab_close_button},
    shell::AppShell,
    theme::{FONT_MONO, Palette, Radius, TypeScale, rem, with_alpha},
};

use grid::TerminalEmulator;
use pty::{PtySession, encode_keystroke};

pub(crate) const TERMINAL_DEFAULT_HEIGHT: u16 = 236;
pub(crate) const TERMINAL_MIN_HEIGHT: u16 = 180;
pub(crate) const TERMINAL_MAX_RATIO: f32 = 0.75;
pub(crate) const MAX_TERMINAL_TABS: usize = 4;

pub(crate) fn clamp_terminal_height(height: f32, viewport_height: f32) -> u16 {
    let max_h = (viewport_height * TERMINAL_MAX_RATIO).max(TERMINAL_MIN_HEIGHT as f32);
    height.round().clamp(TERMINAL_MIN_HEIGHT as f32, max_h) as u16
}

/// Estimates terminal character cell dimensions from drawer height & viewport width.
pub(crate) fn estimate_grid_size(drawer_height_px: f32, viewport_width_px: f32) -> (u16, u16) {
    let usable_h = (drawer_height_px - 34.0 - 16.0).max(68.0);
    let rows = (usable_h / 17.0).floor().max(4.0) as u16;
    let usable_w = (viewport_width_px - 280.0 - 24.0).max(160.0);
    let cols = (usable_w / 7.2).floor().max(16.0) as u16;
    (rows, cols)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TerminalLineTone {
    Command,
    Stdout,
    Stderr,
    System,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct TerminalLine {
    pub tone: TerminalLineTone,
    pub text: String,
}

/// Live PTY + `vt100` emulator session owned by a single `TerminalTab`.
pub(crate) struct LiveTerminalSession {
    pub emulator: TerminalEmulator,
    pub pty: PtySession,
    pub _reader_task: gpui::Task<()>,
}

pub(crate) struct TerminalTab {
    pub id: String,
    pub title: String,
    pub cwd: String,
    pub lines: Vec<TerminalLine>,
    pub live: Option<LiveTerminalSession>,
}

pub(crate) struct TerminalDrawerState {
    pub open: bool,
    pub height: u16,
    pub tabs: Vec<TerminalTab>,
    pub active_tab_id: String,
    pub hovered_tab_id: Option<String>,
    pub last_grid_bounds: Option<Bounds<Pixels>>,
    pub selecting: bool,
    tab_seq: usize,
}

impl Default for TerminalDrawerState {
    fn default() -> Self {
        let initial_id = "term-1".to_owned();
        Self {
            open: false,
            height: TERMINAL_DEFAULT_HEIGHT,
            tabs: vec![TerminalTab {
                id: initial_id.clone(),
                title: "Shell 1".into(),
                cwd: "C:/dev/OpenCodex".into(),
                lines: vec![
                    TerminalLine {
                        tone: TerminalLineTone::System,
                        text: "Preview terminal (isolated in-memory simulator — no commands execute on host)."
                            .into(),
                    },
                    TerminalLine {
                        tone: TerminalLineTone::System,
                        text: "Type `help` for available simulated commands.".into(),
                    },
                ],
                live: None,
            }],
            active_tab_id: initial_id,
            hovered_tab_id: None,
            last_grid_bounds: None,
            selecting: false,
            tab_seq: 1,
        }
    }
}

fn point_to_cell(
    pos: Point<Pixels>,
    bounds: Bounds<Pixels>,
    rem_px: f32,
    rows: u16,
    cols: u16,
) -> (u16, u16) {
    let scale = rem_px / 16.0;
    let pad_x = 12.0 * scale;
    let pad_y = 8.0 * scale;
    let cell_h = (17.0 * scale).max(1.0);
    let cell_w = (7.2 * scale).max(1.0);
    let rel_x = (f32::from(pos.x) - f32::from(bounds.origin.x) - pad_x).max(0.0);
    let rel_y = (f32::from(pos.y) - f32::from(bounds.origin.y) - pad_y).max(0.0);
    let col = ((rel_x / cell_w).floor() as u16).min(cols.saturating_sub(1));
    let row = ((rel_y / cell_h).floor() as u16).min(rows.saturating_sub(1));
    (row, col)
}

impl TerminalDrawerState {
    pub(crate) fn active_tab(&self) -> Option<&TerminalTab> {
        self.tabs
            .iter()
            .find(|t| t.id == self.active_tab_id)
            .or_else(|| self.tabs.first())
    }

    pub(crate) fn active_tab_mut(&mut self) -> Option<&mut TerminalTab> {
        let id = self.active_tab_id.clone();
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub(crate) fn add_tab(&mut self, cwd: String) -> bool {
        if self.tabs.len() >= MAX_TERMINAL_TABS {
            return false;
        }
        self.tab_seq += 1;
        let id = format!("term-{}", self.tab_seq);
        let title = format!("Shell {}", self.tab_seq);
        self.tabs.push(TerminalTab {
            id: id.clone(),
            title,
            cwd,
            lines: vec![TerminalLine {
                tone: TerminalLineTone::System,
                text: "Opened new preview shell session. Type `help` for commands.".into(),
            }],
            live: None,
        });
        self.active_tab_id = id;
        true
    }

    pub(crate) fn close_tab(&mut self, id: &str) -> bool {
        if self.tabs.len() <= 1 {
            return false;
        }
        let Some(pos) = self.tabs.iter().position(|t| t.id == id) else {
            return false;
        };
        // Dropping the removed `TerminalTab` drops `PtySession`, killing the shell cleanly.
        self.tabs.remove(pos);
        if self.active_tab_id == id {
            let next_idx = pos.min(self.tabs.len() - 1);
            self.active_tab_id = self.tabs[next_idx].id.clone();
        }
        true
    }

    pub(crate) fn clear_active(&mut self) {
        if let Some(tab) = self.active_tab_mut() {
            tab.lines.clear();
            if let Some(live) = &mut tab.live {
                live.emulator.clear();
                let _ = live.pty.write_bytes(b"\x0c");
            }
        }
    }
}

/// Strictly in-memory preview command simulator (never spawns a subprocess).
pub(crate) fn run_preview_command(tab: &mut TerminalTab, raw_cmd: &str) {
    let cmd = raw_cmd.trim();
    if cmd.is_empty() {
        return;
    }
    if cmd == "clear" || cmd == "cls" {
        tab.lines.clear();
        return;
    }

    tab.lines.push(TerminalLine {
        tone: TerminalLineTone::Command,
        text: format!("$ {cmd}"),
    });

    match cmd {
        "help" => {
            for line in [
                "Available preview commands:",
                "  help          Show this help text",
                "  pwd           Print simulated workspace path",
                "  ls            List top-level project files",
                "  git status    Show simulated repository status",
                "  git branch    Show active branch",
                "  cargo test    Show simulated test summary",
                "  echo <text>   Echo text back",
                "  clear         Clear terminal output",
            ] {
                tab.lines.push(TerminalLine {
                    tone: TerminalLineTone::Stdout,
                    text: line.into(),
                });
            }
        }
        "pwd" => {
            tab.lines.push(TerminalLine {
                tone: TerminalLineTone::Stdout,
                text: tab.cwd.clone(),
            });
        }
        "ls" | "dir" => {
            tab.lines.push(TerminalLine {
                tone: TerminalLineTone::Stdout,
                text: "Cargo.toml  PROJECT.md  THIRD_PARTY_NOTICES.md  assets/  src/".into(),
            });
        }
        "git status" => {
            tab.lines.push(TerminalLine {
                tone: TerminalLineTone::Stdout,
                text: "On branch feat/gpui-frontend-rewrite\nnothing to commit, working tree clean (simulated)".into(),
            });
        }
        "git branch" => {
            tab.lines.push(TerminalLine {
                tone: TerminalLineTone::Stdout,
                text: "* feat/gpui-frontend-rewrite\n  main".into(),
            });
        }
        "cargo test" => {
            tab.lines.push(TerminalLine {
                tone: TerminalLineTone::Stdout,
                text: "running preview check...\ntest result: ok. 96 passed; 0 failed; 1 ignored (simulated)".into(),
            });
        }
        _ if cmd.starts_with("echo ") => {
            tab.lines.push(TerminalLine {
                tone: TerminalLineTone::Stdout,
                text: cmd.trim_start_matches("echo ").to_owned(),
            });
        }
        _ => {
            tab.lines.push(TerminalLine {
                tone: TerminalLineTone::Stderr,
                text: format!(
                    "[preview] Command `{cmd}` is simulated only; run live mode for native ConPTY."
                ),
            });
        }
    }

    if tab.lines.len() > 240 {
        let drop_n = tab.lines.len() - 240;
        tab.lines.drain(0..drop_n);
    }
}

/// Renders the docked bottom terminal drawer (`34px` tab bar + live ConPTY grid or preview simulator).
pub(crate) fn terminal_drawer(
    shell: &AppShell,
    window: &Window,
    cx: &mut Context<AppShell>,
    p: &Palette,
) -> Div {
    let rm = shell.state.prefs.reduced_motion;
    let is_preview = shell.is_preview_mode();
    let at_tab_limit = shell.terminal.tabs.len() >= MAX_TERMINAL_TABS;
    let can_close_tabs = shell.terminal.tabs.len() > 1;
    let active_id = shell.terminal.active_tab_id.clone();

    let mut tab_strip = div().flex().flex_1().min_w_0().items_center().gap(px(4.0));
    for (idx, tab) in shell.terminal.tabs.iter().enumerate() {
        let is_active = tab.id == active_id;
        let is_hovered = shell.terminal.hovered_tab_id.as_deref() == Some(tab.id.as_str());
        let id_select = tab.id.clone();
        let id_hover = tab.id.clone();
        let id_close = tab.id.clone();
        let tab_anim_id = SharedString::from(format!("term-tab-in:{}", tab.id));
        let hover_bg = p.sidebar_row_hover;
        let focus_ring = p.focus_ring_inset();

        tab_strip = tab_strip.child(step_in(
            tab_anim_id,
            div()
                .id(("term-tab", idx))
                .role(gpui::Role::Button)
                .aria_label(tab.title.clone())
                .relative()
                .h(rem(24.0))
                .px(rem(8.0))
                .rounded(Radius::MD)
                .cursor_pointer()
                .focus_visible(move |s| s.shadow(focus_ring.clone()))
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(rem(6.0))
                .text_size(TypeScale::XS2)
                .font_weight(if is_active {
                    TypeScale::WEIGHT_MEDIUM
                } else {
                    TypeScale::WEIGHT_NORMAL
                })
                .text_color(rgba(if is_active {
                    p.foreground
                } else {
                    p.muted_foreground
                }))
                .child(spring_bg_layer(
                    ("term-tab-bg", idx),
                    Radius::MD,
                    is_active,
                    0x0000_0000,
                    p.sidebar_row_selected,
                    rm,
                ))
                .when(!is_active, |el| el.hover(move |s| s.bg(rgba(hover_bg))))
                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                    if *hovered {
                        this.terminal.hovered_tab_id = Some(id_hover.clone());
                    } else if this.terminal.hovered_tab_id.as_deref() == Some(id_hover.as_str()) {
                        this.terminal.hovered_tab_id = None;
                    }
                    cx.notify();
                }))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.terminal.active_tab_id = id_select.clone();
                    if !this.is_preview_mode() {
                        this.ensure_live_terminal_tab(&id_select, window, cx);
                        this.terminal_focus.focus(window, cx);
                    }
                    cx.notify();
                }))
                .child(if can_close_tabs {
                    panel_tab_close_button(
                        ("term-tab-close", idx),
                        p,
                        Icon::Terminal,
                        is_hovered,
                        "Close terminal tab",
                        rm,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.terminal.close_tab(&id_close);
                        cx.stop_propagation();
                        cx.notify();
                    }))
                    .into_any_element()
                } else {
                    icon(Icon::Terminal, rem(12.0), p.muted_foreground).into_any_element()
                })
                .child(tab.title.clone()),
            3.0,
            rm,
        ));
    }

    let mut drawer = div()
        .w_full()
        .h(rem(f32::from(shell.terminal.height)))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(rgba(p.code_background))
        .border_t_1()
        .border_color(rgba(p.border))
        // Header bar (`34px`)
        .child(
            div()
                .h(rem(34.0))
                .w_full()
                .flex_shrink_0()
                .px(rem(10.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(rem(6.0))
                .bg(rgba(p.sidebar))
                .border_b_1()
                .border_color(rgba(p.border))
                .child(tab_strip)
                .child(
                    div()
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .gap(px(2.0))
                        .child(
                            icon_button(
                                "term-add-tab",
                                p,
                                ButtonVariant::GhostMuted,
                                ButtonSize::IconXs,
                                Icon::Plus,
                                "New terminal tab",
                                at_tab_limit,
                            )
                            .on_click(cx.listener(
                                |this, _, window, cx| {
                                    let cwd = this
                                        .state
                                        .active_project_path()
                                        .map(|path| path.to_string_lossy().into_owned())
                                        .unwrap_or_else(|| "C:/dev/OpenCodex".into());
                                    if this.terminal.add_tab(cwd) && !this.is_preview_mode() {
                                        let id = this.terminal.active_tab_id.clone();
                                        this.ensure_live_terminal_tab(&id, window, cx);
                                        this.terminal_focus.focus(window, cx);
                                    }
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            icon_button(
                                "term-clear",
                                p,
                                ButtonVariant::GhostMuted,
                                ButtonSize::IconXs,
                                Icon::Trash,
                                "Clear output",
                                false,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.terminal.clear_active();
                                cx.notify();
                            })),
                        )
                        .child(
                            icon_button(
                                "term-close-drawer",
                                p,
                                ButtonVariant::GhostMuted,
                                ButtonSize::IconXs,
                                Icon::X,
                                "Close terminal (Ctrl+`)",
                                false,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_terminal_open(false, cx);
                            })),
                        ),
                ),
        );

    if is_preview {
        let input_focused = shell.terminal_input.focus_handle(cx).is_focused(window);
        let mut lines_col = div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .font_family(FONT_MONO)
            .text_size(TypeScale::XS)
            .line_height(rem(17.0));

        if let Some(tab) = shell.terminal.active_tab() {
            for line in &tab.lines {
                let color = match line.tone {
                    TerminalLineTone::Command => p.foreground,
                    TerminalLineTone::Stdout => with_alpha(p.foreground, 0xD8),
                    TerminalLineTone::Stderr => p.error_foreground,
                    TerminalLineTone::System => p.muted_foreground,
                };
                lines_col = lines_col.child(div().text_color(rgba(color)).child(line.text.clone()));
            }
        }

        drawer = drawer
            .child(
                div()
                    .id("terminal-output-scroll")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scroll()
                    .px(rem(12.0))
                    .py(rem(8.0))
                    .child(step_in_block(
                        SharedString::from(format!("term-out:{active_id}")),
                        lines_col,
                        3.0,
                        rm,
                    )),
            )
            .child(
                div()
                    .h(rem(32.0))
                    .w_full()
                    .flex_shrink_0()
                    .px(rem(12.0))
                    .border_t_1()
                    .flex()
                    .items_center()
                    .gap(rem(8.0))
                    .font_family(FONT_MONO)
                    .text_size(TypeScale::XS)
                    .child(div().text_color(rgba(p.success_foreground)).child("$"))
                    .child(shell.terminal_input.clone())
                    .with_spring(
                        "term-input-focus-border",
                        spring_bool(Springs::SNAPPY, input_focused, rm),
                        {
                            let rest = rgba(p.border);
                            let active = rgba(p.ring);
                            move |el, phase| {
                                el.border_color(phase.interpolate_clamped(rest, active))
                            }
                        },
                    ),
            );
    } else {
        let focused = shell.terminal_focus.is_focused(window);
        let mut grid_col = div()
            .flex()
            .flex_col()
            .w_full()
            .font_family(FONT_MONO)
            .text_size(TypeScale::XS)
            .line_height(rem(17.0));

        if let Some(tab) = shell.terminal.active_tab() {
            if let Some(live) = &tab.live {
                for styled_row in live.emulator.render_rows(p, focused) {
                    grid_col = grid_col.child(
                        div()
                            .h(rem(17.0))
                            .w_full()
                            .whitespace_nowrap()
                            .text_color(rgba(p.foreground))
                            .child(styled_row),
                    );
                }
                if live.emulator.exited {
                    grid_col = grid_col.child(
                        div()
                            .pt(rem(4.0))
                            .text_color(rgba(p.muted_foreground))
                            .child("[Process exited — close tab or open a new tab]"),
                    );
                }
            } else {
                for line in &tab.lines {
                    let color = match line.tone {
                        TerminalLineTone::Stderr => p.error_foreground,
                        _ => p.muted_foreground,
                    };
                    grid_col =
                        grid_col.child(div().text_color(rgba(color)).child(line.text.clone()));
                }
            }
        }

        drawer = drawer.child(
            div()
                .id("terminal-live-surface")
                .relative()
                .track_focus(&shell.terminal_focus)
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_hidden()
                .px(rem(12.0))
                .py(rem(8.0))
                .cursor_text()
                .child({
                    let entity = cx.entity().clone();
                    canvas(
                        move |bounds, _, cx| {
                            entity.update(cx, |this, _| {
                                this.terminal.last_grid_bounds = Some(bounds);
                            });
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0()
                })
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                        this.terminal_focus.focus(window, cx);
                        if let Some(bounds) = this.terminal.last_grid_bounds
                            && let Some(tab) = this.terminal.active_tab_mut()
                            && let Some(live) = &mut tab.live
                        {
                            let (r, c) = point_to_cell(
                                ev.position,
                                bounds,
                                f32::from(window.rem_size()),
                                live.emulator.rows,
                                live.emulator.cols,
                            );
                            live.emulator.start_selection(r, c);
                            this.terminal.selecting = true;
                        }
                        cx.notify();
                    }),
                )
                .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, window, cx| {
                    if this.terminal.selecting
                        && let Some(bounds) = this.terminal.last_grid_bounds
                        && let Some(tab) = this.terminal.active_tab_mut()
                        && let Some(live) = &mut tab.live
                    {
                        let (r, c) = point_to_cell(
                            ev.position,
                            bounds,
                            f32::from(window.rem_size()),
                            live.emulator.rows,
                            live.emulator.cols,
                        );
                        if live.emulator.update_selection(r, c) {
                            cx.notify();
                        }
                    }
                }))
                .on_mouse_up(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _: &MouseUpEvent, _, _| {
                        this.terminal.selecting = false;
                    }),
                )
                .on_scroll(cx.listener(|this, ev: &ScrollEvent, _, cx| {
                    let lines = match ev.delta {
                        ScrollDelta::Lines(pt) => pt.y.round() as isize,
                        ScrollDelta::Pixels(pt) => (f32::from(pt.y) / 17.0).round() as isize,
                    };
                    if lines != 0
                        && let Some(tab) = this.terminal.active_tab_mut()
                        && let Some(live) = &mut tab.live
                    {
                        live.emulator.scroll_by(lines);
                        cx.notify();
                    }
                }))
                .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                    let mods = ev.keystroke.modifiers;
                    let key = ev.keystroke.key.as_str();

                    // Allow toggling drawer via Ctrl+`.
                    if mods.control && !mods.alt && !mods.shift && key == "`" {
                        this.toggle_terminal(window, cx);
                        cx.stop_propagation();
                        return;
                    }

                    // Smart Ctrl+C: copy active selection without sending SIGINT.
                    if mods.control
                        && !mods.shift
                        && !mods.alt
                        && key.eq_ignore_ascii_case("c")
                        && let Some(tab) = this.terminal.active_tab_mut()
                        && let Some(live) = &mut tab.live
                        && let Some(txt) = live.emulator.selected_text()
                    {
                        live.emulator.clear_selection();
                        cx.write_to_clipboard(ClipboardItem::new_string(txt));
                        this.push_toast(ToastTone::Info, "Copied selection", None, cx);
                        cx.stop_propagation();
                        cx.notify();
                        return;
                    }

                    // Ctrl+Shift+C copies selection if present, else visible buffer text.
                    if mods.control && mods.shift && !mods.alt && key.eq_ignore_ascii_case("c") {
                        if let Some(tab) = this.terminal.active_tab()
                            && let Some(live) = &tab.live
                        {
                            let txt = live
                                .emulator
                                .selected_text()
                                .unwrap_or_else(|| live.emulator.visible_text());
                            cx.write_to_clipboard(ClipboardItem::new_string(txt));
                            this.push_toast(ToastTone::Info, "Copied terminal output", None, cx);
                        }
                        cx.stop_propagation();
                        return;
                    }

                    // Ctrl+Shift+V pastes clipboard text (honoring bracketed paste mode).
                    if mods.control && mods.shift && !mods.alt && key.eq_ignore_ascii_case("v") {
                        if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text())
                            && let Some(tab) = this.terminal.active_tab_mut()
                            && let Some(live) = &mut tab.live
                        {
                            live.emulator.reset_scrollback();
                            let payload = if live.emulator.bracketed_paste() {
                                format!("\x1b[200~{text}\x1b[201~")
                            } else {
                                text
                            };
                            let _ = live.pty.write_bytes(payload.as_bytes());
                        }
                        cx.stop_propagation();
                        return;
                    }

                    if let Some(tab) = this.terminal.active_tab_mut()
                        && let Some(live) = &mut tab.live
                        && let Some(bytes) = encode_keystroke(
                            key,
                            ev.keystroke.key_char.as_deref(),
                            mods.control,
                            mods.alt,
                            mods.shift,
                            live.emulator.application_cursor(),
                        )
                    {
                        live.emulator.reset_scrollback();
                        let _ = live.pty.write_bytes(&bytes);
                        cx.stop_propagation();
                    }
                }))
                .child(grid_col),
        );
    }

    drawer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_height_clamps_to_min_and_75_percent_viewport() {
        assert_eq!(clamp_terminal_height(80.0, 900.0), TERMINAL_MIN_HEIGHT);
        assert_eq!(clamp_terminal_height(850.0, 800.0), 600);
        assert_eq!(clamp_terminal_height(260.2, 900.0), 260);
    }

    #[test]
    fn terminal_tabs_enforce_max_count_and_fall_back_on_close() {
        let mut state = TerminalDrawerState::default();
        assert_eq!(state.tabs.len(), 1);
        assert!(!state.close_tab("term-1")); // cannot close last tab
        assert!(state.add_tab("C:/a".into()));
        assert!(state.add_tab("C:/b".into()));
        assert!(state.add_tab("C:/c".into()));
        assert!(!state.add_tab("C:/d".into())); // capped at 4
        assert_eq!(state.active_tab_id, "term-4");
        assert!(state.close_tab("term-4"));
        assert_eq!(state.active_tab_id, "term-3");
    }

    #[test]
    fn preview_command_simulator_handles_builtin_commands_and_clear() {
        let mut state = TerminalDrawerState::default();
        let tab = state.active_tab_mut().expect("active tab");
        run_preview_command(tab, "echo hello world");
        assert!(tab.lines.iter().any(|l| l.text == "hello world"));
        run_preview_command(tab, "git branch");
        assert!(
            tab.lines
                .iter()
                .any(|l| l.text.contains("feat/gpui-frontend-rewrite"))
        );
        run_preview_command(tab, "clear");
        assert!(tab.lines.is_empty());
    }
}
