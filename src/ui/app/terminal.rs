//! The workspace terminal delegates bounded, read-only commands to App Server.

use gpui::{Context, Div, Entity, Window, div, prelude::*, rgb};

use crate::ui::{
    components::{button, on_activate},
    composer_input::ComposerInput,
    design::{Colors, ui_size},
};

use super::{
    AppPreview,
    workspace::{Screen, resize::Edge},
};

pub(super) struct Terminal {
    open: bool,
    generation: u64,
    input: Entity<ComposerInput>,
    running: bool,
    output: String,
}

impl Terminal {
    pub fn new(colors: Colors, cx: &mut Context<AppPreview>) -> Self {
        Self {
            open: true,
            generation: 0,
            input: cx.new(|cx| ComposerInput::named(colors, "Command", cx)),
            running: false,
            output: String::new(),
        }
    }

    pub fn set_colors(&self, colors: Colors, cx: &mut Context<AppPreview>) {
        self.input
            .update(cx, |editor, cx| editor.set_colors(colors, cx));
    }

    pub fn visible(&self) -> bool {
        self.open
    }
}

impl AppPreview {
    pub(super) fn reset_terminal(&mut self, cx: &mut Context<Self>) {
        let mut next = Terminal::new(self.colors(), cx);
        next.open = self.workspace.terminal.open;
        next.generation = self.workspace.terminal.generation.wrapping_add(1);
        self.workspace.terminal = next;
    }

    pub(super) fn toggle_terminal(&mut self, cx: &mut Context<Self>) {
        let open = self.workspace.screen != Screen::Thread || !self.workspace.terminal.open;
        if self.workspace.screen != Screen::Thread {
            self.change_screen(Screen::Thread, cx);
        }
        self.workspace.terminal.open = open;
        cx.notify();
    }

    #[cfg(windows)]
    fn open_powershell(&mut self, cx: &mut Context<Self>) {
        use std::{os::windows::process::CommandExt, path::PathBuf, process::Command};
        use windows::Win32::System::Threading::CREATE_NEW_CONSOLE;

        let Some(folder) = self.workspace_path() else {
            self.workspace.terminal.output =
                "Choose a project folder before opening PowerShell.".into();
            cx.notify();
            return;
        };
        let result = std::env::var_os("SystemRoot")
            .ok_or_else(|| std::io::Error::other("Windows system folder is unavailable"))
            .and_then(|root| {
                Command::new(
                    PathBuf::from(root).join("System32/WindowsPowerShell/v1.0/powershell.exe"),
                )
                .arg("-NoLogo")
                .current_dir(folder)
                .creation_flags(CREATE_NEW_CONSOLE.0)
                .spawn()
            });
        if let Err(error) = result {
            self.workspace.terminal.output = format!("Could not open PowerShell: {error}");
            cx.notify();
        }
    }

    fn run_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.workspace.terminal.input.clone();
        let command = input.read(cx).text.trim().to_owned();
        if command.is_empty() || self.workspace.terminal.running {
            return;
        }
        let Some(cwd) = self.workspace_path() else {
            self.workspace.terminal.output =
                "Choose a project folder before running a command.".into();
            cx.notify();
            return;
        };
        let state = &mut self.workspace.terminal;
        match self
            .client
            .run_command(cwd, command.clone(), state.generation)
        {
            Ok(()) => {
                state.running = true;
                state.output = format!("> {command}\nRunning…");
                input.update(cx, |input, cx| input.clear(window, cx));
            }
            Err(error) => state.output = error,
        }
        cx.notify();
    }

    pub(super) fn terminal_disconnected(&mut self) {
        let state = &mut self.workspace.terminal;
        if state.running {
            state.running = false;
            state.output = "App Server disconnected while the command was running".into();
        }
    }

    pub(super) fn record_terminal(&mut self, generation: u64, output: Result<String, String>) {
        let state = &mut self.workspace.terminal;
        if generation == state.generation {
            state.running = false;
            state.output = output.unwrap_or_else(|error| error);
        }
    }

    pub(super) fn terminal_panel(&self, cx: &mut Context<Self>, colors: Colors) -> Option<Div> {
        let terminal = &self.workspace.terminal;
        if !terminal.open {
            return None;
        }
        let input = terminal.input.clone();
        Some(
            div()
                .h(ui_size(f32::from(self.preferences.panel_height)))
                .max_h(gpui::relative(0.55))
                .flex_none()
                .flex()
                .flex_col()
                .border_t_1()
                .border_color(rgb(colors.border))
                .bg(rgb(colors.chrome))
                .child(self.splitter(Edge::Terminal, cx, colors))
                .child(
                    div()
                        .h(ui_size(35.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_2()
                        .border_b_1()
                        .border_color(rgb(colors.border))
                        .child(
                            div()
                                .text_size(ui_size(13.))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .child("Terminal"),
                        )
                        .child(div().flex_1())
                        .when(cfg!(windows) && self.workspace_path().is_some(), |header| {
                            #[cfg(windows)]
                            let header = header.child(on_activate(
                                button("open-powershell", "Open PowerShell", colors, false)
                                    .aria_description(
                                        "Opens an interactive PowerShell window for the workspace",
                                    )
                                    .h(ui_size(27.))
                                    .mr_1(),
                                cx.listener(|this, _, _, cx| this.open_powershell(cx)),
                            ));
                            header
                        })
                        .child(on_activate(
                            button("close-terminal", "×", colors, false)
                                .aria_label("Close terminal")
                                .h(ui_size(27.)),
                            cx.listener(|this, _, _, cx| this.toggle_terminal(cx)),
                        )),
                )
                .child(self.terminal_view(input, cx, colors)),
        )
    }

    fn terminal_view(
        &self,
        input: Entity<ComposerInput>,
        cx: &mut Context<Self>,
        colors: Colors,
    ) -> Div {
        let state = &self.workspace.terminal;
        div()
            .flex_1()
            .min_h(ui_size(0.))
            .flex()
            .flex_col()
            .p_2()
            .gap_1()
            .child(
                div()
                    .text_size(ui_size(11.))
                    .text_color(rgb(colors.secondary_text))
                    .child(if self.connected {
                        "Codex read-only shell · 10 second limit"
                    } else {
                        "Connect to Codex to run commands here."
                    }),
            )
            .child(terminal_output(state.output.clone(), colors))
            .child({
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                        if event.keystroke.key == "enter"
                            && !event.keystroke.modifiers.shift
                            && this.connected
                            && this
                                .workspace
                                .terminal
                                .input
                                .read(cx)
                                .can_submit_from(window)
                        {
                            this.run_terminal(window, cx);
                            cx.stop_propagation();
                        }
                    }))
                    .child(
                        div()
                            .flex_1()
                            .px_2()
                            .border_1()
                            .border_color(rgb(colors.border))
                            .rounded_md()
                            .child(input),
                    )
                    .when(self.connected && !state.running, |row| {
                        row.child(on_activate(
                            button("run-command", "Run", colors, true),
                            cx.listener(|this, _, window, cx| this.run_terminal(window, cx)),
                        ))
                    })
            })
    }
}

fn terminal_output(value: String, colors: Colors) -> gpui::Stateful<Div> {
    div()
        .id("terminal-output")
        .flex_1()
        .min_w_0()
        .min_h(ui_size(0.))
        .overflow_y_scroll()
        .px_3()
        .py_2()
        .bg(rgb(colors.content))
        .font_family("Geist Mono")
        .font_weight(gpui::FontWeight::NORMAL)
        .text_size(ui_size(11.))
        .child(value)
}
