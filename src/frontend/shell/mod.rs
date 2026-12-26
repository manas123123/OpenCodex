//! Unified Application Shell powering BOTH the live app (`--new-app`)
//! and the isolated fixture preview (`--preview`).
//!
//! Layout structure mirrors T3 Code (`ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - Full-height two-column split (`Sidebar` | `SidebarInset`)
//! - Borderless `52px` `ChatHeader` aligned horizontally with `SidebarChromeHeader`
//! - M3 Virtualized `MessagesTimeline` (`ListState`), `WorkLog`, Markdown, diffs,
//!   Mermaid viewer modal, `ThreadFindBar` (`Ctrl+F`), and `ScrollToEndButton`

mod header;
mod sidebar;
mod text_input;

use std::time::Duration;

use gpui::{
    AnimationExt, AnyElement, ClipboardItem, Context, Entity, Focusable, IntoElement, KeyDownEvent,
    ListAlignment, ListState, MouseMoveEvent, MouseUpEvent, PathPromptOptions, Render, Window, div,
    prelude::*, px, rgba,
};

use crate::{
    codex::{Client, Event},
    frontend::{
        icons::{Icon, icon},
        motion::drawer_animation,
        preview::{PreviewScenario, build_scenario_state, older_fixture_items},
        primitives::{
            ButtonSize, ButtonVariant, EmptySize, Orientation, animated_overlay, button,
            empty_state, popover_surface, separator,
        },
        state::{
            AppState, Preferences, RenameCommit, SIDEBAR_OVERLAY_BREAKPOINT, ShellRoute,
            ThemePreference, clamp_sidebar_width, project_display_name, resolve_rename_commit,
            should_collapse_sidebar_drag,
        },
        theme::{FONT_SANS, Palette, ThemeMode, TypeScale, rem},
        transcript::{
            self,
            markdown::MarkdownCache,
            mermaid::mermaid_modal,
            model::{ThreadTranscript, TranscriptViewState},
        },
    },
};

use text_input::{SingleLineInput, TextInputEvent};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ThreadMenuAnchor {
    Header,
    Sidebar,
}

enum BackendPort {
    /// Production live connection to the official `codex app-server`.
    Live(Client),
    /// Strictly isolated in-memory preview (zero child process, zero disk writes).
    Preview,
}

pub(crate) struct AppShell {
    pub(super) state: AppState,
    pub(super) theme: ThemeMode,
    backend: BackendPort,
    pub(super) preview_scenario: Option<PreviewScenario>,
    pub(super) search_input: Entity<SingleLineInput>,
    pub(super) rename_input: Entity<SingleLineInput>,
    pub(crate) find_input: Entity<SingleLineInput>,
    pub(crate) transcript_list: ListState,
    pub(crate) transcript_view: TranscriptViewState,
    pub(crate) markdown_cache: MarkdownCache,
    copy_reset_task: Option<gpui::Task<()>>,
    pub(super) renaming_thread: Option<String>,
    pub(super) abandon_rename_on_blur: bool,
    pub(super) thread_menu_target: Option<String>,
    thread_menu_anchor: ThreadMenuAnchor,
    pub(super) scope_menu_open: bool,
    pub(super) scenario_menu_open: bool,
    pub(super) title_hovered: bool,
    pub(super) hovered_thread: Option<String>,
    pub(super) hovered_project: Option<String>,
    mobile_sidebar_open: bool,
    resizing_sidebar: bool,
}

impl AppShell {
    /// Launches the unified shell wired to the real `codex app-server` (`--new-app`).
    pub(crate) fn new_live(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let client = Client::launch();
        let prefs = Preferences::load();
        let default_workspace = client.workspace();
        let state = AppState::new(prefs, default_workspace);

        let events = client.events.clone();
        let this = cx.weak_entity();
        window
            .spawn(cx, async move |cx| {
                while let Ok(event) = events.recv().await {
                    if !matches!(
                        cx.update(|_, cx| this.update(cx, |this, cx| this.on_event(event, cx))),
                        Ok(Ok(()))
                    ) {
                        break;
                    }
                }
            })
            .detach();

        Self::init(state, BackendPort::Live(client), None, window, cx)
    }

    /// Launches the exact same shell driven by isolated deterministic fixtures (`--preview`).
    pub(crate) fn new_preview(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let scenario = PreviewScenario::Workspace;
        let state = build_scenario_state(scenario, Preferences::default());
        Self::init(state, BackendPort::Preview, Some(scenario), window, cx)
    }

    fn init(
        state: AppState,
        backend: BackendPort,
        preview_scenario: Option<PreviewScenario>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let system_dark = matches!(
            window.appearance(),
            gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark
        );
        let theme = state.prefs.theme.resolve(system_dark);
        let p = *theme.palette();

        let search_input =
            cx.new(|cx| SingleLineInput::new("sidebar-search-input", p, "Search", "", window, cx));
        let rename_input = cx.new(|cx| {
            SingleLineInput::new("header-rename-input", p, "Thread title", "", window, cx)
        });
        let find_input = cx.new(|cx| {
            SingleLineInput::new("thread-find-input", p, "Find in thread", "", window, cx)
        });

        cx.subscribe(
            &search_input,
            |this, input, event: &TextInputEvent, cx| match event {
                TextInputEvent::Changed => {
                    this.state.search_query = input.read(cx).value().to_owned();
                    cx.notify();
                }
                TextInputEvent::Cancel => {
                    this.clear_search(cx);
                }
                TextInputEvent::Submit | TextInputEvent::Blur => {
                    cx.notify();
                }
            },
        )
        .detach();

        cx.subscribe(
            &rename_input,
            |this, input, event: &TextInputEvent, cx| match event {
                TextInputEvent::Submit => {
                    let value = input.read(cx).value().to_owned();
                    this.commit_rename(&value, cx);
                }
                TextInputEvent::Blur => {
                    if this.abandon_rename_on_blur {
                        this.abandon_rename_on_blur = false;
                        this.renaming_thread = None;
                        cx.notify();
                    } else if this.renaming_thread.is_some() {
                        let value = input.read(cx).value().to_owned();
                        this.commit_rename(&value, cx);
                    }
                }
                TextInputEvent::Cancel => {
                    this.renaming_thread = None;
                    cx.notify();
                }
                TextInputEvent::Changed => {}
            },
        )
        .detach();

        cx.subscribe(
            &find_input,
            |this, input, event: &TextInputEvent, cx| match event {
                TextInputEvent::Changed => {
                    this.transcript_view.find.query = input.read(cx).value().to_owned();
                    this.recompute_thread_find(true);
                    cx.notify();
                }
                TextInputEvent::Submit => {
                    this.step_thread_find(1, cx);
                }
                TextInputEvent::Cancel => {
                    this.close_thread_find(cx);
                }
                TextInputEvent::Blur => {}
            },
        )
        .detach();

        let initial_slots = state
            .selected_thread
            .as_deref()
            .and_then(|id| state.transcripts.get(id))
            .map_or(0, slot_count_for);
        let transcript_list = ListState::new(initial_slots, ListAlignment::Bottom, px(360.0));

        Self {
            state,
            theme,
            backend,
            preview_scenario,
            search_input,
            rename_input,
            find_input,
            transcript_list,
            transcript_view: TranscriptViewState::default(),
            markdown_cache: MarkdownCache::default(),
            copy_reset_task: None,
            renaming_thread: None,
            abandon_rename_on_blur: false,
            thread_menu_target: None,
            thread_menu_anchor: ThreadMenuAnchor::Header,
            scope_menu_open: false,
            scenario_menu_open: false,
            title_hovered: false,
            hovered_thread: None,
            hovered_project: None,
            mobile_sidebar_open: false,
            resizing_sidebar: false,
        }
    }

    pub(crate) fn active_transcript(&self) -> Option<&ThreadTranscript> {
        let id = self.state.selected_thread.as_deref()?;
        self.state.transcripts.get(id)
    }

    fn sync_transcript_list(&mut self) {
        let slots = self.active_transcript().map_or(0, slot_count_for);
        self.transcript_list.reset(slots);
        if slots > 0 {
            self.transcript_list.scroll_to_reveal_item(slots - 1);
        }
        self.recompute_thread_find(false);
    }

    pub(crate) fn scroll_transcript_to_end(&mut self, cx: &mut Context<Self>) {
        let slots = self.transcript_list.item_count();
        if slots > 0 {
            self.transcript_list.scroll_to_reveal_item(slots - 1);
        }
        cx.notify();
    }

    pub(crate) fn copy_text_with_feedback(
        &mut self,
        id: String,
        text: String,
        cx: &mut Context<Self>,
    ) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.transcript_view.copied_id = Some(id.clone());
        let timer = cx.background_executor().timer(Duration::from_millis(1200));
        self.copy_reset_task = Some(cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |this, cx| {
                if this.transcript_view.copied_id.as_deref() == Some(id.as_str()) {
                    this.transcript_view.copied_id = None;
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    pub(crate) fn load_older_turns(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.backend, BackendPort::Preview) {
            return;
        }
        let Some(thread_id) = self.state.selected_thread.clone() else {
            return;
        };
        let older = older_fixture_items(&thread_id);
        let added = older.len();
        if let Some(transcript) = self.state.transcripts.get_mut(&thread_id) {
            if !transcript.has_older {
                return;
            }
            let prev_top = self.transcript_list.logical_scroll_top();
            let mut next = older;
            next.append(&mut transcript.items);
            transcript.items = next;
            transcript.has_older = false;
            transcript.loading_older = false;
            // Remove the "Load older" header slot (index 0) and insert the prepended turns
            // while keeping the reader's scroll anchor on the exact same item.
            self.transcript_list.splice(0..1, added);
            let shifted = gpui::ListOffset {
                item_ix: prev_top.item_ix.saturating_add(added.saturating_sub(1)),
                offset_in_item: prev_top.offset_in_item,
            };
            self.transcript_list.scroll_to(shifted);
            self.recompute_thread_find(false);
        }
        cx.notify();
    }

    fn open_thread_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_transcript().is_none() || self.state.route.is_utility() {
            return;
        }
        self.transcript_view.find.open = true;
        let current = self.transcript_view.find.query.clone();
        self.find_input
            .update(cx, |input, cx| input.set_value_selected(current, cx));
        self.find_input.focus_handle(cx).focus(window, cx);
        self.recompute_thread_find(true);
        cx.notify();
    }

    pub(crate) fn close_thread_find(&mut self, cx: &mut Context<Self>) {
        self.transcript_view.find.open = false;
        cx.notify();
    }

    fn recompute_thread_find(&mut self, reveal_active: bool) {
        let Some(transcript) = self.active_transcript() else {
            self.transcript_view.find.matched_indices.clear();
            return;
        };
        let has_older_slot = transcript.has_older || transcript.loading_older;
        let items = transcript.items.clone();
        self.transcript_view.find.recompute(&items);
        if reveal_active && let Some(item_ix) = self.transcript_view.find.active_item_index() {
            let slot_ix = item_ix + usize::from(has_older_slot);
            self.transcript_list.scroll_to_reveal_item(slot_ix);
        }
    }

    pub(crate) fn step_thread_find(&mut self, delta: isize, cx: &mut Context<Self>) {
        let has_older_slot = self
            .active_transcript()
            .is_some_and(|t| t.has_older || t.loading_older);
        if let Some(item_ix) = self.transcript_view.find.step(delta) {
            let slot_ix = item_ix + usize::from(has_older_slot);
            self.transcript_list.scroll_to_reveal_item(slot_ix);
        }
        cx.notify();
    }

    fn on_event(&mut self, event: Event, cx: &mut Context<Self>) {
        let should_save = self.state.apply_event(event);
        if should_save {
            self.save_prefs(cx);
        } else {
            cx.notify();
        }
    }

    pub(super) fn save_prefs(&mut self, cx: &mut Context<Self>) {
        if matches!(self.backend, BackendPort::Live(_))
            && let Err(error) = self.state.prefs.save()
        {
            self.state.notice = Some(format!("Could not save preferences: {error}"));
        }
        cx.notify();
    }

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
        self.save_prefs(cx);
    }

    pub(super) fn toggle_reduced_motion(&mut self, cx: &mut Context<Self>) {
        self.state.prefs.reduced_motion = !self.state.prefs.reduced_motion;
        self.save_prefs(cx);
    }

    pub(super) fn toggle_sidebar(&mut self, window: &Window, cx: &mut Context<Self>) {
        if f32::from(window.bounds().size.width) < SIDEBAR_OVERLAY_BREAKPOINT {
            self.mobile_sidebar_open = !self.mobile_sidebar_open;
            cx.notify();
        } else {
            self.state.prefs.navigation = !self.state.prefs.navigation;
            self.save_prefs(cx);
        }
    }

    pub(super) fn go_back(&mut self, cx: &mut Context<Self>) {
        if self.state.go_back() {
            self.close_popovers();
            self.sync_transcript_list();
            cx.notify();
        }
    }

    pub(super) fn go_forward(&mut self, cx: &mut Context<Self>) {
        if self.state.go_forward() {
            self.close_popovers();
            self.sync_transcript_list();
            cx.notify();
        }
    }

    pub(super) fn start_new_thread(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.state.navigate_to(None);
        self.renaming_thread = None;
        self.close_popovers();
        self.mobile_sidebar_open = false;
        self.sync_transcript_list();
        cx.notify();
    }

    pub(super) fn select_thread(&mut self, id: String, cx: &mut Context<Self>) {
        self.state.navigate_to(Some(id));
        self.renaming_thread = None;
        self.close_popovers();
        self.mobile_sidebar_open = false;
        self.sync_transcript_list();
        cx.notify();
    }

    pub(super) fn clear_search(&mut self, cx: &mut Context<Self>) {
        self.search_input.update(cx, |input, cx| input.clear(cx));
        self.state.search_query.clear();
        cx.notify();
    }

    pub(super) fn toggle_pin(&mut self, id: &str, cx: &mut Context<Self>) {
        self.state.toggle_pin(id);
        self.close_popovers();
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

    fn close_popovers(&mut self) {
        self.thread_menu_target = None;
        self.scope_menu_open = false;
        self.scenario_menu_open = false;
    }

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

    fn commit_rename(&mut self, next: &str, cx: &mut Context<Self>) {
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
                    self.state
                        .apply_event(Event::ThreadRenamed { id, name: title });
                }
            },
            RenameCommit::RejectEmpty => {
                self.state.notice = Some("Thread title cannot be empty".into());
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
            }
        }
        cx.notify();
    }

    fn switch_preview_scenario(&mut self, scenario: PreviewScenario, cx: &mut Context<Self>) {
        if !matches!(self.backend, BackendPort::Preview) {
            return;
        }
        self.preview_scenario = Some(scenario);
        self.state = build_scenario_state(scenario, self.state.prefs.clone());
        self.transcript_view = TranscriptViewState::default();
        self.renaming_thread = None;
        self.close_popovers();
        self.search_input.update(cx, |i, cx| i.clear(cx));
        self.find_input.update(cx, |i, cx| i.clear(cx));
        self.sync_transcript_list();
        cx.notify();
    }

    pub(super) fn prompt_add_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    fn handle_key_down(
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
            } else if self.transcript_view.find.open {
                self.transcript_view.find.open = false;
            } else if self.thread_menu_target.is_some()
                || self.scope_menu_open
                || self.scenario_menu_open
            {
                self.close_popovers();
            } else if self.renaming_thread.is_some() {
                self.renaming_thread = None;
            } else if self.mobile_sidebar_open {
                self.mobile_sidebar_open = false;
            } else if self.state.route.is_utility() {
                self.state.route = ShellRoute::Thread;
            } else {
                return;
            }
            cx.notify();
            cx.stop_propagation();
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

        if mods.control && !mods.alt && !mods.shift {
            match key {
                "b" => self.toggle_sidebar(window, cx),
                "n" => self.start_new_thread(window, cx),
                "f" => self.open_thread_find(window, cx),
                "k" => {
                    if f32::from(window.bounds().size.width) < SIDEBAR_OVERLAY_BREAKPOINT {
                        self.mobile_sidebar_open = true;
                    } else if !self.state.prefs.navigation {
                        self.state.prefs.navigation = true;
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
            || self.rename_input.focus_handle(cx).is_focused(window)
            || self.find_input.focus_handle(cx).is_focused(window);
        if !editing_text && !mods.control && !mods.alt && !mods.platform {
            match key {
                "up" => {
                    if self.state.step_thread_selection(-1) {
                        self.sync_transcript_list();
                        cx.notify();
                    }
                    cx.stop_propagation();
                }
                "down" => {
                    if self.state.step_thread_selection(1) {
                        self.sync_transcript_list();
                        cx.notify();
                    }
                    cx.stop_propagation();
                }
                _ => {}
            }
        }
    }

    fn thread_menu(&self, cx: &mut Context<Self>, p: &Palette) -> Option<AnyElement> {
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
            .w(rem(184.0))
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
                    this.archive_thread(id_archive.clone(), cx);
                })),
            );

        Some(animated_overlay("anim-thread-menu", surface, rm))
    }

    fn scope_menu(&self, cx: &mut Context<Self>, p: &Palette) -> Option<AnyElement> {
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

        surface = surface.child(separator(p, Orientation::Horizontal)).child(
            button(
                "scope-add-project",
                p,
                ButtonVariant::Ghost,
                ButtonSize::Xs,
                Some("Add project folder…"),
                Some(Icon::Plus),
                false,
            )
            .w_full()
            .justify_start()
            .on_click(cx.listener(|this, _, window, cx| this.prompt_add_project(window, cx))),
        );

        Some(animated_overlay("anim-scope-menu", surface, rm))
    }

    fn scenario_menu(&self, cx: &mut Context<Self>, p: &Palette) -> Option<AnyElement> {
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

        surface = surface.child(separator(p, Orientation::Horizontal)).child(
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

    fn main_canvas(&self, window: &Window, cx: &mut Context<Self>, p: &Palette) -> gpui::Div {
        let body = if self.state.route.is_utility() {
            empty_state(
                p,
                EmptySize::Default,
                Some(match self.state.route {
                    ShellRoute::Settings => Icon::Settings,
                    ShellRoute::Usage => Icon::ChartNoAxesColumn,
                    ShellRoute::Extensions => Icon::Plug,
                    ShellRoute::Thread => Icon::MessageSquare,
                }),
                self.state.route.label(),
                "Utility views (Settings, Usage, Skills/Plugins/MCP) land in M5.",
                Some(
                    button(
                        "utility-back-btn",
                        p,
                        ButtonVariant::Outline,
                        ButtonSize::Sm,
                        Some("Return to threads"),
                        Some(Icon::ArrowLeft),
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.route = ShellRoute::Thread;
                        cx.notify();
                    }))
                    .into_any_element(),
                ),
            )
        } else if self.state.selected().is_some() {
            transcript::timeline_view(self, window, cx, p)
        } else {
            let project_label = self
                .state
                .active_project_path()
                .map(project_display_name)
                .unwrap_or_else(|| "No folder selected".into());
            empty_state(
                p,
                EmptySize::Hero,
                Some(Icon::Sparkles),
                "Open Codex",
                format!(
                    "Workspace: {project_label} · Select a thread to inspect the M3 transcript or start a draft (M4 composer next)."
                ),
                None,
            )
        };

        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .bg(rgba(p.background))
            .child(body)
            .when_some(self.state.notice.clone(), |d, note| {
                d.child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(rem(16.0))
                        .py(rem(8.0))
                        .border_t_1()
                        .border_color(rgba(p.border))
                        .text_size(TypeScale::XS)
                        .text_color(rgba(p.muted_foreground))
                        .child(note)
                        .child(
                            div()
                                .id("dismiss-notice")
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.notice = None;
                                    cx.notify();
                                }))
                                .child(icon(Icon::X, rem(12.0), p.muted_foreground)),
                        ),
                )
            })
    }
}

fn slot_count_for(transcript: &ThreadTranscript) -> usize {
    transcript.items.len() + usize::from(transcript.has_older || transcript.loading_older)
}

impl Render for AppShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = *self.theme.palette();
        let wide = f32::from(window.bounds().size.width) >= SIDEBAR_OVERLAY_BREAKPOINT;
        let show_docked = wide && self.state.prefs.navigation;
        let show_overlay = !wide && self.mobile_sidebar_open;
        let any_popover =
            self.thread_menu_target.is_some() || self.scope_menu_open || self.scenario_menu_open;

        div()
            .id("app-shell-root")
            .relative()
            .size_full()
            .flex()
            .flex_row()
            .overflow_hidden()
            .bg(rgba(p.background))
            .text_color(rgba(p.foreground))
            .font_family(FONT_SANS)
            .on_key_down(cx.listener(Self::handle_key_down))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if !this.resizing_sidebar {
                    return;
                }
                let x = f32::from(event.position.x);
                if should_collapse_sidebar_drag(x) {
                    this.state.prefs.navigation = false;
                    this.resizing_sidebar = false;
                    this.save_prefs(cx);
                } else {
                    let next = clamp_sidebar_width(x);
                    if next != this.state.prefs.left_width {
                        this.state.prefs.left_width = next;
                        cx.notify();
                    }
                }
            }))
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    if this.resizing_sidebar {
                        this.resizing_sidebar = false;
                        this.save_prefs(cx);
                    }
                }),
            )
            .when(show_docked, |root| {
                root.child(sidebar::sidebar(self, window, cx, &p)).child(
                    div()
                        .id("sidebar-resize-handle")
                        .w(px(4.0))
                        .ml(px(-2.0))
                        .h_full()
                        .flex_shrink_0()
                        .cursor(gpui::CursorStyle::ResizeLeftRight)
                        .hover(|s| s.bg(rgba(p.ring)))
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.resizing_sidebar = true;
                                cx.notify();
                            }),
                        ),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .bg(rgba(p.background))
                    .child(header::chat_header(self, window, cx, &p, show_docked))
                    .child(self.main_canvas(window, cx, &p)),
            )
            .when(show_overlay, |root| {
                let width_px = f32::from(self.state.prefs.left_width);
                let rm = self.state.prefs.reduced_motion;
                let sheet_base = div()
                    .id("sidebar-overlay-sheet")
                    .occlude()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left_0()
                    .child(sidebar::sidebar(self, window, cx, &p));
                let sheet = if let Some(anim) = drawer_animation(rm) {
                    sheet_base
                        .with_animation("anim-overlay-sidebar", anim, move |el, delta| {
                            el.ml(rem(-width_px * (1.0 - delta)))
                        })
                        .into_any_element()
                } else {
                    sheet_base.into_any_element()
                };
                let backdrop_base = div()
                    .id("sidebar-overlay-backdrop")
                    .occlude()
                    .absolute()
                    .inset_0()
                    .bg(rgba(p.backdrop))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.mobile_sidebar_open = false;
                        cx.notify();
                    }));
                let backdrop = if let Some(anim) = drawer_animation(rm) {
                    backdrop_base
                        .with_animation("anim-overlay-backdrop", anim, |el, delta| {
                            el.opacity(delta)
                        })
                        .into_any_element()
                } else {
                    backdrop_base.into_any_element()
                };
                root.child(backdrop).child(sheet)
            })
            .when(any_popover, |root| {
                root.child(
                    div()
                        .id("popover-dismiss-layer")
                        .absolute()
                        .inset_0()
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.close_popovers();
                                cx.notify();
                            }),
                        ),
                )
            })
            .children(self.thread_menu(cx, &p))
            .children(self.scope_menu(cx, &p))
            .children(self.scenario_menu(cx, &p))
            .children(mermaid_modal(self, &p, cx))
    }
}
