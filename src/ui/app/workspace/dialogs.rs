use gpui::{Context, Div, Entity, Window, div, prelude::*, rgb};

use crate::ui::{
    chat_sidebar,
    components::{button, on_activate},
    composer_input::ComposerInput,
    design::{Colors, ui_size},
};

use super::{AppPreview, Screen, focus_input, project_name};

pub(super) enum Dialog {
    Search(Entity<ComposerInput>),
    Rename {
        id: String,
        editor: Entity<ComposerInput>,
    },
    Archive {
        id: String,
        title: String,
    },
    RemoveProject(std::path::PathBuf),
    Image(crate::codex::ImageAttachment),
    Library {
        title: String,
        action: crate::codex::LibraryAction,
    },
}

impl AppPreview {
    pub(super) fn open_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let editor = cx.new(|cx| ComposerInput::named(self.colors(), "Search recent threads", cx));
        cx.observe(&editor, |_, _, cx| cx.notify()).detach();
        focus_input(&editor, window, cx);
        self.model_picker.dismiss();
        self.workspace.dialog = Some(Dialog::Search(editor));
        cx.notify();
    }

    pub(in crate::ui::app) fn show_attachment(
        &mut self,
        image: crate::codex::ImageAttachment,
        cx: &mut Context<Self>,
    ) {
        self.model_picker.dismiss();
        self.workspace.dialog = Some(Dialog::Image(image));
        cx.notify();
    }

    pub(super) fn close_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Dialog::Image(image)) = self.workspace.dialog.take() {
            gpui::ImageSource::from(image.path().to_path_buf()).remove_asset(cx);
        }
        window.focus(&self.transcript_focus, cx);
        cx.notify();
    }

    fn rename_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, title)) = self
            .selected_chat()
            .map(|chat| (chat.id.clone(), chat.title.clone()))
        else {
            return;
        };
        let editor = cx.new(|cx| ComposerInput::named(self.colors(), "Thread name", cx));
        editor.update(cx, |input, cx| input.set_text(&title, window, cx));
        focus_input(&editor, window, cx);
        self.workspace.thread_menu = false;
        self.workspace.dialog = Some(Dialog::Rename { id, editor });
        cx.notify();
    }

    fn confirm_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_navigate() {
            return;
        }
        let result = match self.workspace.dialog.as_ref() {
            Some(Dialog::Rename { id, editor }) => {
                let normalized = editor
                    .read(cx)
                    .text
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                if normalized.is_empty() || normalized.len() > 300 {
                    self.status = "Enter a thread name between 1 and 300 bytes".into();
                    cx.notify();
                    return;
                }
                self.client.rename(id.clone(), normalized)
            }
            Some(Dialog::Archive { id, .. }) if self.archiving.is_none() => {
                let result = self.client.archive(id.clone());
                if result.is_ok() {
                    self.archiving = Some(id.clone());
                }
                result
            }
            Some(Dialog::Library { action, .. }) => self.client.change_library(action.clone()),
            Some(Dialog::RemoveProject(path)) => {
                let path = path.clone();
                if self.preferences.project.as_ref() == Some(&path) {
                    self.select_chat(None, window, cx);
                    let outgoing = self.draft_target();
                    self.preferences.project = None;
                    self.switch_draft(outgoing, window, cx);
                    self.refresh_project_settings();
                    self.reset_terminal(cx);
                }
                self.preferences.projects.retain(|project| project != &path);
                self.save_preferences(cx);
                Ok(())
            }
            _ => return,
        };
        if let Err(error) = result {
            self.status = error;
        }
        self.close_dialog(window, cx);
    }

    fn pin_thread(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.selected_thread.clone() {
            if let Some(index) = self.preferences.pinned.iter().position(|item| item == &id) {
                self.preferences.pinned.remove(index);
            } else if self.preferences.pinned.len() < 100 {
                self.preferences.pinned.push(id);
            }
            self.workspace.thread_menu = false;
            self.save_preferences(cx);
        }
    }

    pub(in crate::ui::app) fn workspace_overlay(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
        colors: Colors,
    ) -> Option<Div> {
        if let Some(dialog) = &self.workspace.dialog {
            return Some(self.dialog_view(dialog, cx, colors));
        }
        if self.workspace.thread_menu {
            let id = self.selected_thread.as_ref()?;
            let pin = if self.preferences.pinned.contains(id) {
                "Unpin thread"
            } else {
                "Pin thread"
            };
            return Some(
                menu(colors)
                    .right(
                        if self.preferences.usage && super::chrome::rail_fits(true, window) {
                            ui_size(286.)
                        } else {
                            ui_size(18.)
                        },
                    )
                    .child(on_activate(
                        chat_sidebar::row("pin-thread", pin, false, true, colors),
                        cx.listener(|this, _, _, cx| this.pin_thread(cx)),
                    ))
                    .child(on_activate(
                        chat_sidebar::row("rename-thread", "Rename thread", false, true, colors),
                        cx.listener(|this, _, window, cx| this.rename_dialog(window, cx)),
                    ))
                    .child(on_activate(
                        chat_sidebar::row("archive-thread", "Archive thread…", false, true, colors),
                        cx.listener(|this, _, _, cx| {
                            if let Some(thread) = this.selected_chat() {
                                this.workspace.dialog = Some(Dialog::Archive {
                                    id: thread.id.clone(),
                                    title: thread.title.clone(),
                                });
                                this.workspace.thread_menu = false;
                                cx.notify();
                            }
                        }),
                    )),
            );
        }
        if self.workspace.projects_menu {
            let active = self.project();
            let mut projects = self.preferences.projects.clone();
            if let Some(initial) = self
                .client
                .workspace()
                .filter(|path| !projects.contains(path))
            {
                projects.insert(0, initial);
            }
            return Some(
                menu(colors)
                    .left(ui_size(11.))
                    .top(ui_size(46.))
                    .child(
                        div()
                            .px_2()
                            .py_1()
                            .text_size(ui_size(11.))
                            .text_color(rgb(colors.secondary_text))
                            .child("PROJECT FOLDERS"),
                    )
                    .children(projects.into_iter().enumerate().map(|(index, project)| {
                        let remove = self.preferences.projects.contains(&project);
                        let path = project.clone();
                        div()
                            .flex()
                            .gap_1()
                            .child(on_activate(
                                chat_sidebar::row(
                                    ("choose-project", index),
                                    project_name(&project),
                                    active.as_ref() == Some(&project),
                                    true,
                                    colors,
                                )
                                .w_auto()
                                .flex_1()
                                .aria_description(project.display().to_string()),
                                cx.listener(move |this, _, window, cx| {
                                    this.choose_project(project.clone(), window, cx)
                                }),
                            ))
                            .when(remove, |row| {
                                row.child(on_activate(
                                    button(("remove-project", index), "×", colors, false)
                                        .aria_label("Remove project from navigation")
                                        .size(ui_size(31.))
                                        .px_0(),
                                    cx.listener(move |this, _, _, cx| {
                                        this.workspace.projects_menu = false;
                                        this.workspace.dialog =
                                            Some(Dialog::RemoveProject(path.clone()));
                                        cx.notify();
                                    }),
                                ))
                            })
                    }))
                    .child(on_activate(
                        chat_sidebar::row(
                            "choose-another-project",
                            "Add project…",
                            false,
                            true,
                            colors,
                        ),
                        cx.listener(|this, _, window, cx| this.add_project(window, cx)),
                    )),
            );
        }
        None
    }

    fn dialog_view(&self, dialog: &Dialog, cx: &mut Context<Self>, colors: Colors) -> Div {
        let title = match dialog {
            Dialog::Search(_) => "Search threads",
            Dialog::Rename { .. } => "Rename thread",
            Dialog::Archive { .. } => "Archive thread",
            Dialog::RemoveProject(_) => "Remove project",
            Dialog::Image(_) => "Image attachment",
            Dialog::Library { .. } => "Manage extension",
        };
        let mut content = div().id("workspace-dialog").role(gpui::Role::Dialog).aria_label(title)
            .w_full().max_w(ui_size(510.)).max_h(ui_size(510.)).p_4().gap_3().flex().flex_col()
            .bg(rgb(colors.code)).border_1().border_color(rgb(colors.border)).rounded(ui_size(11.))
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                if event.keystroke.key == "enter" && !event.keystroke.modifiers.shift
                    && matches!(&this.workspace.dialog, Some(Dialog::Rename { editor, .. }) if editor.read(cx).can_submit_from(window)) {
                    this.confirm_dialog(window, cx);
                    cx.stop_propagation();
                }
            }))
            .child(div().flex().items_center().justify_between()
                .child(div().text_size(ui_size(16.)).font_weight(gpui::FontWeight::SEMIBOLD).child(title))
                .child(on_activate(button("close-workspace-dialog", "×", colors, false).aria_label("Close dialog").size(ui_size(28.)).px_0(),
                    cx.listener(|this, _, window, cx| this.close_dialog(window, cx)))));
        content = match dialog {
            Dialog::Search(editor) => {
                let query = editor.read(cx).text.trim().to_lowercase();
                let matching: Vec<_> = self
                    .threads
                    .iter()
                    .filter(|thread| thread.title.to_lowercase().contains(&query))
                    .take(30)
                    .collect();
                content.child(dialog_input(editor, colors)).child(
                    div()
                        .id("thread-search-results")
                        .max_h(ui_size(330.))
                        .overflow_y_scroll()
                        .when(matching.is_empty(), |list| {
                            list.child("No matching recent threads")
                        })
                        .children(matching.into_iter().map(|thread| {
                            let id = thread.id.clone();
                            on_activate(
                                chat_sidebar::row(
                                    format!("search-result-{id}"),
                                    thread.title.clone(),
                                    false,
                                    true,
                                    colors,
                                ),
                                cx.listener(move |this, _, window, cx| {
                                    this.close_dialog(window, cx);
                                    this.change_screen(Screen::Thread, cx);
                                    this.select_chat(Some(id.clone()), window, cx);
                                }),
                            )
                        })),
                )
            }
            Dialog::Rename { editor, .. } => content.child(dialog_input(editor, colors)),
            Dialog::Archive { title, .. } => {
                content.child(format!("Move “{title}” out of recent threads?"))
            }
            Dialog::Image(image) => content
                .child(div().text_size(ui_size(12.)).child(image.name().to_owned()))
                .child(
                    gpui::img(image.path().to_path_buf())
                        .object_fit(gpui::ObjectFit::Contain)
                        .w_full()
                        .h(ui_size(350.)),
                ),
            Dialog::Library { title, .. } => {
                content.child(format!("{title} through the Codex App Server?"))
            }
            Dialog::RemoveProject(path) => content.child(format!(
                "Remove “{}” from navigation? Files and threads stay on disk.",
                project_name(path)
            )),
        };
        div().child(
            div()
                .id("workspace-dialog-backdrop")
                .occlude()
                .absolute()
                .inset_0()
                .bg(gpui::rgba(0x00000066))
                .flex()
                .items_center()
                .justify_center()
                .p_4()
                .child(content.when(
                    !matches!(dialog, Dialog::Search(_) | Dialog::Image(_)),
                    |content| {
                        content.child(
                            div()
                                .flex()
                                .justify_end()
                                .gap_2()
                                .child(on_activate(
                                    button("cancel-workspace-dialog", "Cancel", colors, false),
                                    cx.listener(|this, _, window, cx| {
                                        this.close_dialog(window, cx)
                                    }),
                                ))
                                .child(on_activate(
                                    button(
                                        "confirm-workspace-dialog",
                                        match dialog {
                                            Dialog::Rename { .. } => "Rename",
                                            Dialog::Archive { .. } => "Archive",
                                            Dialog::RemoveProject(_) => "Remove",
                                            Dialog::Library { action, .. } => action.label(),
                                            _ => unreachable!(),
                                        },
                                        colors,
                                        true,
                                    ),
                                    cx.listener(|this, _, window, cx| {
                                        this.confirm_dialog(window, cx)
                                    }),
                                )),
                        )
                    },
                )),
        )
    }
}

fn menu(colors: Colors) -> Div {
    div()
        .absolute()
        .top(ui_size(104.))
        .w(ui_size(218.))
        .p_1()
        .rounded(ui_size(8.))
        .border_1()
        .border_color(rgb(colors.border))
        .bg(rgb(colors.code))
}

fn dialog_input(editor: &Entity<ComposerInput>, colors: Colors) -> Div {
    div()
        .px_2()
        .py_1()
        .rounded_md()
        .border_1()
        .border_color(rgb(colors.border))
        .bg(rgb(colors.content))
        .child(editor.clone())
}
