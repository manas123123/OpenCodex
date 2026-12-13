use std::path::{Path, PathBuf};

use gpui::{Context, Entity, Focusable, KeyDownEvent, PathPromptOptions, Window};

use crate::{
    codex::{Library, LibraryEntry, ThreadSummary},
    ui::composer_input::ComposerInput,
};

use super::{AppPreview, preferences::Shortcut, terminal::Terminal};

mod chrome;
mod dialogs;
mod library;
mod navigation;
pub(super) mod resize;
mod settings;

#[derive(Clone, Copy, Default, Eq, PartialEq)]
pub(super) enum Screen {
    #[default]
    Thread,
    Settings,
    Skills,
    Plugins,
    Mcp,
    Automations,
}

pub(super) struct Workspace {
    pub screen: Screen,
    pub terminal: Terminal,
    settings: settings::Tab,
    catalog: Option<(Library, Result<Vec<LibraryEntry>, String>)>,
    dialog: Option<dialogs::Dialog>,
    thread_menu: bool,
    projects_menu: bool,
    mobile_panel: Option<bool>,
    resize: Option<resize::Resize>,
    editing_shortcut: Option<Shortcut>,
}

impl Workspace {
    pub fn new(terminal: Terminal) -> Self {
        Self {
            screen: Screen::default(),
            terminal,
            settings: settings::Tab::default(),
            catalog: None,
            dialog: None,
            thread_menu: false,
            projects_menu: false,
            mobile_panel: None,
            resize: None,
            editing_shortcut: None,
        }
    }
}

impl AppPreview {
    pub(super) fn project(&self) -> Option<PathBuf> {
        self.preferences
            .project
            .clone()
            .or_else(|| self.client.workspace())
    }

    pub(super) fn selected_chat(&self) -> Option<&ThreadSummary> {
        let id = self.selected_thread.as_ref()?;
        self.threads.iter().find(|thread| &thread.id == id)
    }

    pub(super) fn workspace_path(&self) -> Option<PathBuf> {
        self.selected_chat()
            .and_then(|thread| thread.cwd.clone())
            .or_else(|| self.project())
    }

    pub(super) fn save_preferences(&mut self, cx: &mut Context<Self>) {
        if let Err(error) = self.preferences.save() {
            self.status = format!("Could not save preferences: {error}");
        }
        cx.notify();
    }

    pub(super) fn can_navigate(&self) -> bool {
        !self.turn.is_busy() && !self.loading && !self.loading_older
    }

    pub(super) fn change_screen(&mut self, screen: Screen, cx: &mut Context<Self>) {
        self.workspace.screen = screen;
        self.workspace.thread_menu = false;
        self.workspace.projects_menu = false;
        self.workspace.mobile_panel = None;
        self.workspace.editing_shortcut = None;
        self.model_picker.dismiss();
        if let Some(kind) = match screen {
            Screen::Skills => Some(Library::Skills),
            Screen::Plugins => Some(Library::Plugins),
            Screen::Mcp => Some(Library::Mcp),
            _ => None,
        } {
            self.refresh_library(kind, cx);
        }
        cx.notify();
    }

    pub(super) fn record_library(
        &mut self,
        kind: Library,
        entries: Result<Vec<LibraryEntry>, String>,
    ) {
        let active = match self.workspace.screen {
            Screen::Skills => Some(Library::Skills),
            Screen::Plugins => Some(Library::Plugins),
            Screen::Mcp => Some(Library::Mcp),
            Screen::Settings if self.workspace.settings == settings::Tab::Account => {
                Some(Library::Account)
            }
            _ => None,
        };
        if active == Some(kind) {
            self.workspace.catalog = Some((kind, entries));
        }
    }

    fn refresh_library(&mut self, kind: Library, cx: &mut Context<Self>) {
        self.workspace.catalog = None;
        if let Err(error) = self
            .client
            .library(kind, self.workspace_path().unwrap_or_default())
        {
            self.record_library(kind, Err(error));
        }
        cx.notify();
    }

    pub(super) fn workspace_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let key = event.keystroke.key.as_str();
        if key == "escape" {
            if self.workspace.dialog.is_some() {
                self.close_dialog(window, cx);
            } else if self.workspace.thread_menu || self.workspace.projects_menu {
                self.workspace.thread_menu = false;
                self.workspace.projects_menu = false;
            } else if self.workspace.mobile_panel.take().is_some() {
                window.focus(&self.transcript_focus, cx);
            } else if self.workspace.screen != Screen::Thread {
                self.change_screen(Screen::Thread, cx);
            } else {
                return false;
            }
        } else if event.keystroke.modifiers.control
            && !event.keystroke.modifiers.alt
            && !event.keystroke.modifiers.shift
            && self.workspace.dialog.is_none()
        {
            match self.preferences.shortcut(key) {
                Some(Shortcut::New) if self.can_navigate() => self.new_chat(window, cx),
                Some(Shortcut::Search) if self.can_navigate() => self.open_search(window, cx),
                Some(Shortcut::Sidebar) => self.toggle_workspace_rail(false, window, cx),
                Some(Shortcut::Terminal) => self.toggle_terminal(cx),
                Some(Shortcut::Settings) => self.open_settings(settings::Tab::General, cx),
                _ => return false,
            }
        } else {
            return false;
        }
        cx.notify();
        true
    }

    pub(super) fn new_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.can_navigate() {
            self.change_screen(Screen::Thread, cx);
            self.select_chat(None, window, cx);
            self.draft.focus_handle(cx).focus(window, cx);
        }
    }

    pub(super) fn toggle_rail(&mut self, usage: bool, cx: &mut Context<Self>) {
        if usage {
            self.preferences.usage = !self.preferences.usage;
        } else {
            self.preferences.navigation = !self.preferences.navigation;
        }
        self.transcript.remeasure();
        self.save_preferences(cx);
    }

    fn choose_project(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_navigate() {
            return;
        }
        self.workspace.projects_menu = false;
        self.select_chat(None, window, cx);
        let outgoing = self.draft_target();
        self.preferences.project = Some(path);
        self.switch_draft(outgoing, window, cx);
        self.refresh_project_settings();
        self.reset_terminal(cx);
        self.change_screen(Screen::Thread, cx);
        self.save_preferences(cx);
    }

    fn refresh_project_settings(&mut self) {
        self.model_picker.choice = Default::default();
        self.model_picker.workspace = None;
        let _ = self.client.read_workspace(self.project());
    }

    fn add_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_navigate() {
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
                let _ = cx.update(|window, cx| {
                    entity.update(cx, |this, cx| match result {
                        Ok(Ok(Some(paths))) => {
                            if let Some(path) =
                                paths.into_iter().next().filter(|path| path.is_dir())
                            {
                                if !this.preferences.projects.contains(&path) {
                                    if this.preferences.projects.len() >= 32 {
                                        this.status =
                                            "The project list already has 32 folders".into();
                                        cx.notify();
                                        return;
                                    }
                                    this.preferences.projects.push(path.clone());
                                }
                                this.choose_project(path, window, cx);
                            }
                        }
                        Ok(Err(error)) => {
                            this.status = format!("Could not choose a project: {error}");
                            cx.notify();
                        }
                        _ => {}
                    })
                });
            })
            .detach();
    }
}

fn project_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn focus_input(input: &Entity<ComposerInput>, window: &mut Window, cx: &mut Context<AppPreview>) {
    input.focus_handle(cx).focus(window, cx);
}
