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
    codex::{Client, Event, ThreadSummary},
    frontend::{
        composer::{
            self,
            editor::{ComposerEditor, ComposerEditorEvent},
            model::{
                ActivePlanProgress, AttachmentKind, ComposerPopover, ComposerState,
                DraftAttachment, MAX_ATTACHMENTS, PlanStep, PlanStepStatus, ReviewTargetKind,
            },
            plan_card::PlanDecision,
        },
        extensions::{self, model::ExtensionsState},
        icons::Icon,
        motion::{Springs, drawer_animation, fade_backdrop, spring_rem, step_in_fill},
        overlays::{self, ConfirmAction, ConfirmDialogState, ToastQueue, ToastTone},
        panels::{
            self, RIGHT_PANEL_DEFAULT_WIDTH, RightPanelState, TerminalDrawerState,
            clamp_right_panel_width, clamp_terminal_height, run_preview_command,
        },
        preview::{
            PreviewScenario, build_scenario_state, older_fixture_items, populate_composer_fixtures,
            populate_extensions_fixtures, populate_usage_fixtures,
        },
        primitives::{
            ButtonSize, ButtonVariant, EmptySize, Orientation, animated_overlay, button,
            empty_state, popover_surface, separator,
        },
        settings::{self, SettingsSection},
        state::{
            AppState, Preferences, RenameCommit, SIDEBAR_DEFAULT_WIDTH, SIDEBAR_OVERLAY_BREAKPOINT,
            ShellRoute, ThemePreference, ThreadMeta, ThreadStatus, UI_SCALE_DEFAULT, UI_SCALE_STEP,
            clamp_sidebar_width, resolve_rename_commit, should_collapse_sidebar_drag,
            step_ui_scale, ui_rem_px,
        },
        theme::{FONT_SANS, Palette, ThemeMode, rem},
        transcript::{
            self,
            markdown::MarkdownCache,
            mermaid::mermaid_modal,
            model::{
                DividerTone, EntryStatus, ThreadTranscript, TranscriptItem, TranscriptViewState,
                WorkEntry, WorkEntryKind,
            },
            navigation::TranscriptNavigation,
        },
        usage::{self, model::UsageState},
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
    pub(crate) review_arg_input: Entity<SingleLineInput>,
    pub(crate) terminal_input: Entity<SingleLineInput>,
    pub(crate) extensions_search_input: Entity<SingleLineInput>,
    pub(crate) composer_editor: Entity<ComposerEditor>,
    pub(crate) composer: ComposerState,
    pub(crate) right_panel: RightPanelState,
    pub(crate) terminal: TerminalDrawerState,
    pub(crate) usage: UsageState,
    pub(crate) extensions: ExtensionsState,
    pub(crate) settings_section: SettingsSection,
    pub(crate) toasts: ToastQueue,
    pub(crate) confirm_dialog: Option<ConfirmDialogState>,
    pub(crate) shortcuts_open: bool,
    resizing_right_panel: bool,
    resizing_terminal: bool,
    pub(crate) transcript_list: ListState,
    pub(crate) transcript_nav: TranscriptNavigation,
    pub(crate) transcript_view: TranscriptViewState,
    pub(crate) markdown_cache: MarkdownCache,
    copy_reset_task: Option<gpui::Task<()>>,
    preview_stream_task: Option<gpui::Task<()>>,
    preview_turn_seq: usize,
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
    sidebar_mounted: bool,
    right_panel_mounted: bool,
    terminal_mounted: bool,
    panel_unmount_task: Option<gpui::Task<()>>,
    window_visible: bool,
    _visibility_sub: gpui::Subscription,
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
        window.set_rem_size(px(ui_rem_px(state.prefs.ui_scale_percent)));

        let search_input =
            cx.new(|cx| SingleLineInput::new("sidebar-search-input", p, "Search", "", window, cx));
        let rename_input = cx.new(|cx| {
            SingleLineInput::new("header-rename-input", p, "Thread title", "", window, cx)
        });
        let find_input = cx.new(|cx| {
            SingleLineInput::new("thread-find-input", p, "Find in thread", "", window, cx)
        });
        let review_arg_input =
            cx.new(|cx| SingleLineInput::new("review-arg-input", p, "main", "", window, cx));
        let terminal_input = cx.new(|cx| {
            SingleLineInput::new(
                "terminal-cmd-input",
                p,
                "Type a preview command (help, ls, git status)...",
                "",
                window,
                cx,
            )
        });
        let extensions_search_input = cx.new(|cx| {
            SingleLineInput::new(
                "extensions-search-input",
                p,
                "Filter extensions…",
                "",
                window,
                cx,
            )
        });
        let composer_editor = cx.new(|cx| ComposerEditor::new(p, cx));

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

        cx.subscribe(
            &review_arg_input,
            |this, input, event: &TextInputEvent, cx| match event {
                TextInputEvent::Changed => {
                    this.composer.review.argument = input.read(cx).value().to_owned();
                    cx.notify();
                }
                TextInputEvent::Submit => {
                    this.submit_inline_review(cx);
                }
                TextInputEvent::Cancel => {
                    this.composer.review.open = false;
                    cx.notify();
                }
                TextInputEvent::Blur => {}
            },
        )
        .detach();

        cx.subscribe(
            &terminal_input,
            |this, input, event: &TextInputEvent, cx| match event {
                TextInputEvent::Submit => {
                    let cmd = input.read(cx).value().to_owned();
                    input.update(cx, |i, cx| i.clear(cx));
                    this.submit_terminal_command(cmd, cx);
                }
                TextInputEvent::Cancel => {
                    this.set_terminal_open(false, cx);
                }
                TextInputEvent::Changed | TextInputEvent::Blur => {}
            },
        )
        .detach();

        cx.subscribe(
            &extensions_search_input,
            |this, input, event: &TextInputEvent, cx| match event {
                TextInputEvent::Changed => {
                    this.extensions.search_query = input.read(cx).value().to_owned();
                    cx.notify();
                }
                TextInputEvent::Cancel => {
                    input.update(cx, |i, cx| i.clear(cx));
                    this.extensions.search_query.clear();
                    cx.notify();
                }
                TextInputEvent::Submit | TextInputEvent::Blur => {}
            },
        )
        .detach();

        cx.subscribe(
            &composer_editor,
            |this, editor, event: &ComposerEditorEvent, cx| match event {
                ComposerEditorEvent::Changed => {
                    let text = editor.read(cx).value().to_owned();
                    this.on_composer_text_changed(text, cx);
                }
                ComposerEditorEvent::Submit => {
                    this.submit_composer(cx);
                }
                ComposerEditorEvent::Escape => {
                    if this.composer.active_popover.is_some() {
                        this.composer.active_popover = None;
                        cx.notify();
                    } else if this.composer.review.open {
                        this.composer.review.open = false;
                        cx.notify();
                    }
                }
                ComposerEditorEvent::OptionShortcut(opt_idx) => {
                    this.trigger_pending_question_shortcut(*opt_idx, cx);
                }
            },
        )
        .detach();

        let mut composer = ComposerState::default();
        let mut usage = UsageState::default();
        let mut extensions = ExtensionsState::default();
        if let Some(scenario) = preview_scenario {
            populate_composer_fixtures(scenario, &mut composer);
            populate_usage_fixtures(scenario, &mut usage);
            populate_extensions_fixtures(scenario, &mut extensions);
        }

        let initial_slots = state
            .selected_thread
            .as_deref()
            .and_then(|id| state.transcripts.get(id))
            .map_or(0, slot_count_for);
        let transcript_list = ListState::new(initial_slots, ListAlignment::Bottom, px(360.0));

        let window_visible = window.is_visible();
        let vis_entity = cx.weak_entity();
        let visibility_sub = window.observe_window_visibility(move |visibility, _window, cx| {
            let _ = vis_entity.update(cx, |this, cx| {
                let next = visibility.is_visible();
                if this.window_visible != next {
                    this.window_visible = next;
                    cx.notify();
                }
            });
        });

        let sidebar_mounted = state.prefs.navigation;
        let mut shell = Self {
            state,
            theme,
            backend,
            preview_scenario,
            search_input,
            rename_input,
            find_input,
            review_arg_input,
            terminal_input,
            extensions_search_input,
            composer_editor,
            composer,
            right_panel: RightPanelState::default(),
            terminal: TerminalDrawerState::default(),
            usage,
            extensions,
            settings_section: SettingsSection::default(),
            toasts: ToastQueue::default(),
            confirm_dialog: None,
            shortcuts_open: false,
            resizing_right_panel: false,
            resizing_terminal: false,
            transcript_list,
            transcript_nav: TranscriptNavigation::default(),
            transcript_view: TranscriptViewState::default(),
            markdown_cache: MarkdownCache::default(),
            copy_reset_task: None,
            preview_stream_task: None,
            preview_turn_seq: 0,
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
            sidebar_mounted,
            right_panel_mounted: false,
            terminal_mounted: false,
            panel_unmount_task: None,
            window_visible,
            _visibility_sub: visibility_sub,
        };
        shell.rebuild_transcript_prompts();
        shell.sync_composer_editor_for_active_thread(cx);
        shell
    }

    /// Suppresses repeating scene animations when either user `reduced_motion`
    /// is enabled or the window is minimized/hidden/cloaked.
    pub(crate) fn effective_reduced_motion(&self) -> bool {
        self.state.prefs.reduced_motion || !self.window_visible
    }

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

    pub(crate) fn active_transcript(&self) -> Option<&ThreadTranscript> {
        let id = self.state.selected_thread.as_deref()?;
        self.state.transcripts.get(id)
    }

    fn sync_transcript_list(&mut self) {
        let slots = self.active_transcript().map_or(0, slot_count_for);
        self.transcript_nav.cancel_jump();
        self.transcript_list.reset(slots);
        if slots > 0 {
            self.transcript_list.scroll_to_reveal_item(slots - 1);
        }
        self.rebuild_transcript_prompts();
        self.recompute_thread_find(false);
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
        self.rebuild_transcript_prompts();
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
        self.review_arg_input.update(cx, |i, _| i.set_palette(p));
        self.terminal_input.update(cx, |i, _| i.set_palette(p));
        self.extensions_search_input
            .update(cx, |i, _| i.set_palette(p));
        self.composer_editor.update(cx, |e, _| e.set_palette(p));
        self.save_prefs(cx);
    }

    pub(super) fn set_theme_preference(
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

    pub(super) fn adjust_ui_scale(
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

    pub(super) fn reset_ui_scale(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.prefs.ui_scale_percent != UI_SCALE_DEFAULT {
            self.state.prefs.ui_scale_percent = UI_SCALE_DEFAULT;
            window.set_rem_size(px(ui_rem_px(UI_SCALE_DEFAULT)));
            self.save_prefs(cx);
        }
    }

    pub(super) fn reset_panel_layout(&mut self, cx: &mut Context<Self>) {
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

    fn close_popovers(&mut self) {
        self.thread_menu_target = None;
        self.scope_menu_open = false;
        self.scenario_menu_open = false;
        self.composer.active_popover = None;
        self.composer.preview_access_hover = None;
    }

    // -------------------------------------------------------------------------
    // M4 Composer actions (unified across --preview and --new-app)
    // -------------------------------------------------------------------------

    pub(crate) fn is_active_turn_running(&self) -> bool {
        self.active_transcript().is_some_and(|t| {
            t.items.iter().any(|item| {
                matches!(
                    item,
                    TranscriptItem::AssistantMessage {
                        streaming: true,
                        ..
                    } | TranscriptItem::WorkGroup { running: true, .. }
                )
            })
        })
    }

    fn sync_composer_editor_for_active_thread(&mut self, cx: &mut Context<Self>) {
        let key = ComposerState::draft_key(self.state.selected_thread.as_deref());
        let connected = self.state.connection.is_connected();
        let approval = self.composer.approvals.get(&key);

        let (text, placeholder, disabled) = if !connected {
            (
                self.composer.draft(&key).text,
                "Reconnect to Codex to send a message".to_owned(),
                true,
            )
        } else if let Some(req) = approval {
            if let Some(q) = req.active_question() {
                let custom = req
                    .active_draft()
                    .map(|d| d.custom_text.clone())
                    .unwrap_or_default();
                let ph = if !q.free_text {
                    "Choose an option above"
                } else if q.options.is_empty() {
                    "Type your answer"
                } else {
                    "Type your own answer, or leave blank to use the selected option"
                };
                (custom, ph.to_owned(), !q.free_text || req.responding)
            } else {
                (
                    self.composer.draft(&key).text,
                    "Send feedback to decline this request".to_owned(),
                    req.responding,
                )
            }
        } else {
            let ph = if self.is_active_turn_running() {
                "Send a follow-up to steer Codex..."
            } else {
                "Ask anything..."
            };
            (self.composer.draft(&key).text, ph.to_owned(), false)
        };

        let enter_sends = self.composer.enter_sends;
        self.composer_editor.update(cx, |editor, cx| {
            editor.set_placeholder(placeholder);
            editor.set_disabled(disabled);
            editor.set_enter_sends(enter_sends);
            editor.set_value(text, cx);
        });
    }

    fn on_composer_text_changed(&mut self, text: String, cx: &mut Context<Self>) {
        let key = ComposerState::draft_key(self.state.selected_thread.as_deref());
        if let Some(req) = self.composer.approvals.get_mut(&key)
            && let Some(q_id) = req.active_question().map(|q| q.id.clone())
        {
            req.set_custom_answer(&q_id, text);
            cx.notify();
            return;
        }
        let has_content = {
            let draft = self.composer.draft_mut(&key);
            draft.text = text;
            draft.has_content()
        };
        if let Some(thread_id) = self.state.selected_thread.as_deref()
            && let Some(meta) = self.state.thread_meta.get_mut(thread_id)
        {
            meta.has_draft = has_content;
        }
        cx.notify();
    }

    pub(crate) fn toggle_composer_popover(
        &mut self,
        popover: ComposerPopover,
        cx: &mut Context<Self>,
    ) {
        if self.composer.active_popover == Some(popover) {
            self.composer.active_popover = None;
            self.composer.preview_access_hover = None;
        } else {
            self.close_popovers();
            self.composer.active_popover = Some(popover);
        }
        cx.notify();
    }

    pub(crate) fn apply_hero_suggestion(
        &mut self,
        prompt: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = ComposerState::draft_key(self.state.selected_thread.as_deref());
        self.composer.draft_mut(&key).text = prompt;
        self.sync_composer_editor_for_active_thread(cx);
        self.composer_editor.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    pub(crate) fn trigger_attach_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = ComposerState::draft_key(self.state.selected_thread.as_deref());
        self.composer.inline_notice = None;
        if matches!(self.backend, BackendPort::Preview) {
            const SAMPLES: [(&str, &str, usize, AttachmentKind); 4] = [
                (
                    "ui-diff-shot.png",
                    "image/png",
                    142 * 1024,
                    AttachmentKind::Image,
                ),
                (
                    "layout-spec.png",
                    "image/png",
                    268 * 1024,
                    AttachmentKind::Image,
                ),
                (
                    "cargo-trace.log",
                    "text/plain",
                    18 * 1024,
                    AttachmentKind::File,
                ),
                (
                    "bench-metrics.json",
                    "application/json",
                    44 * 1024,
                    AttachmentKind::File,
                ),
            ];
            let idx = self.composer.sample_attachment_seq % SAMPLES.len();
            self.composer.sample_attachment_seq += 1;
            let (name, mime, size_bytes, kind) = SAMPLES[idx];
            let att = DraftAttachment {
                id: format!("sample-att-{}", self.composer.sample_attachment_seq),
                name: name.into(),
                mime: mime.into(),
                size_bytes,
                kind,
                path: None,
                preview_caption: Some("Preview fixture attachment".into()),
            };
            if let Err(err) = self.composer.draft_mut(&key).try_add_attachment(att) {
                self.composer.inline_notice = Some(err);
            }
            cx.notify();
            return;
        }

        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Attach images".into()),
        });
        let entity = cx.weak_entity();
        window
            .spawn(cx, async move |cx| {
                let result = picker.await;
                let _ = cx.update(|_, cx| {
                    entity.update(cx, |this, cx| {
                        if let Ok(Ok(Some(paths))) = result {
                            for path in paths.into_iter().take(MAX_ATTACHMENTS) {
                                let name = path
                                    .file_name()
                                    .map(|n| n.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| "attachment".into());
                                let size_bytes = std::fs::metadata(&path)
                                    .map(|m| m.len() as usize)
                                    .unwrap_or(0);
                                let att = DraftAttachment {
                                    id: format!("file-{}", this.composer.sample_attachment_seq),
                                    name,
                                    mime: "application/octet-stream".into(),
                                    size_bytes,
                                    kind: AttachmentKind::Image,
                                    path: Some(path),
                                    preview_caption: None,
                                };
                                this.composer.sample_attachment_seq += 1;
                                if let Err(err) =
                                    this.composer.draft_mut(&key).try_add_attachment(att)
                                {
                                    this.composer.inline_notice = Some(err);
                                    break;
                                }
                            }
                            cx.notify();
                        }
                    })
                });
            })
            .detach();
    }

    pub(crate) fn toggle_review_setup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.composer.active_popover = None;
        self.composer.review.open = !self.composer.review.open;
        if self.composer.review.open && self.composer.review.target.needs_argument() {
            let ph = self.composer.review.target.placeholder();
            self.review_arg_input
                .update(cx, |i, _| i.set_placeholder(ph));
            self.review_arg_input.focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    pub(crate) fn select_review_target(
        &mut self,
        kind: ReviewTargetKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.composer.review.target = kind;
        let ph = kind.placeholder();
        self.review_arg_input.update(cx, |i, cx| {
            i.set_placeholder(ph);
            i.clear(cx);
        });
        self.composer.review.argument.clear();
        if kind.needs_argument() {
            self.review_arg_input.focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    pub(crate) fn submit_inline_review(&mut self, cx: &mut Context<Self>) {
        if !self.composer.review.can_start() {
            return;
        }
        let target_label = self.composer.review.summary_label();
        self.composer.review.open = false;
        self.composer.review.argument.clear();
        self.review_arg_input.update(cx, |i, cx| i.clear(cx));

        if !matches!(self.backend, BackendPort::Preview) {
            self.state.notice =
                Some("Inline review connects to codex app-server in Phase 2.".into());
            cx.notify();
            return;
        }

        let thread_id = self.ensure_preview_thread("Inline code review", cx);
        self.preview_turn_seq += 1;
        let seq = self.preview_turn_seq;
        let entry = WorkEntry {
            id: format!("prev-rev-{seq}"),
            status: EntryStatus::Completed,
            duration_ms: Some(1840),
            kind: WorkEntryKind::Review {
                target: target_label.clone(),
                findings: format!(
                    "Simulated preview review ({target_label}):\n\n1. Composer layout aligns with T3 Code's 46rem reading lane.\n2. All keyboard shortcuts respect active editor focus."
                ),
            },
        };
        if let Some(t) = self.state.transcripts.get_mut(&thread_id) {
            self.transcript_view.mark_recent(entry.id.clone());
            t.items.push(TranscriptItem::ActivityCard { entry });
        }
        self.sync_transcript_list();
        self.sync_composer_editor_for_active_thread(cx);
        cx.notify();
    }

    pub(crate) fn select_pending_question_option(
        &mut self,
        thread_key: &str,
        question_id: &str,
        option_val: &str,
        cx: &mut Context<Self>,
    ) {
        let auto_advance = if let Some(req) = self.composer.approvals.get_mut(thread_key) {
            let is_single = req
                .questions
                .iter()
                .find(|q| q.id == question_id)
                .is_some_and(|q| !q.multi_select);
            req.toggle_option(question_id, option_val);
            is_single && !req.is_last_question()
        } else {
            false
        };
        if auto_advance && let Some(req) = self.composer.approvals.get_mut(thread_key) {
            req.question_index += 1;
        }
        self.sync_composer_editor_for_active_thread(cx);
        cx.notify();
    }

    fn trigger_pending_question_shortcut(&mut self, opt_idx: usize, cx: &mut Context<Self>) {
        let key = ComposerState::draft_key(self.state.selected_thread.as_deref());
        let picked = self.composer.approvals.get(&key).and_then(|req| {
            let q = req.active_question()?;
            let opt = q.options.get(opt_idx)?;
            Some((q.id.clone(), opt.value.clone()))
        });
        if let Some((q_id, val)) = picked {
            self.select_pending_question_option(&key, &q_id, &val, cx);
        }
    }

    pub(crate) fn step_pending_question(
        &mut self,
        thread_key: &str,
        delta: isize,
        cx: &mut Context<Self>,
    ) {
        if let Some(req) = self.composer.approvals.get_mut(thread_key) {
            let max_idx = req.questions.len().saturating_sub(1);
            let next = (req.question_index as isize + delta).clamp(0, max_idx as isize) as usize;
            req.question_index = next;
            req.validation_error = None;
        }
        self.sync_composer_editor_for_active_thread(cx);
        cx.notify();
    }

    pub(crate) fn submit_pending_questions(&mut self, thread_key: &str, cx: &mut Context<Self>) {
        let result = self
            .composer
            .approvals
            .get_mut(thread_key)
            .map(|req| req.collect_validated_answers());

        let Some(Ok(answers)) = result else {
            self.sync_composer_editor_for_active_thread(cx);
            cx.notify();
            return;
        };

        self.composer.approvals.remove(thread_key);
        if matches!(self.backend, BackendPort::Preview) {
            self.preview_turn_seq += 1;
            let seq = self.preview_turn_seq;
            let detail = answers
                .iter()
                .map(|(h, a)| format!("{h}: {a}"))
                .collect::<Vec<_>>()
                .join("\n");
            if let Some(t) = self.state.transcripts.get_mut(thread_key) {
                let entry_id = format!("prev-q-ans-{seq}");
                self.transcript_view.mark_recent(entry_id.clone());
                t.items.push(TranscriptItem::ActivityCard {
                    entry: WorkEntry {
                        id: entry_id,
                        status: EntryStatus::Completed,
                        duration_ms: None,
                        kind: WorkEntryKind::ToolCall {
                            server: Some("codex".into()),
                            tool: "requestUserInput".into(),
                            summary: format!("Submitted {} answers", answers.len()),
                            detail,
                        },
                    },
                });
            }
            if let Some(meta) = self.state.thread_meta.get_mut(thread_key) {
                meta.status = ThreadStatus::Settled;
            }
            self.sync_transcript_list();
        }
        self.sync_composer_editor_for_active_thread(cx);
        cx.notify();
    }

    pub(crate) fn respond_to_approval(
        &mut self,
        thread_key: &str,
        decision: &str,
        cx: &mut Context<Self>,
    ) {
        self.composer.active_popover = None;
        let Some(req) = self.composer.approvals.remove(thread_key) else {
            return;
        };

        if !matches!(self.backend, BackendPort::Preview) {
            self.state.notice =
                Some("Live approval replies connect to codex app-server in Phase 2.".into());
            self.sync_composer_editor_for_active_thread(cx);
            cx.notify();
            return;
        }

        self.preview_turn_seq += 1;
        let seq = self.preview_turn_seq;
        if let Some(t) = self.state.transcripts.get_mut(thread_key) {
            match decision {
                "accept" | "acceptForSession" => {
                    let entry_id = format!("prev-appr-{seq}");
                    self.transcript_view.mark_recent(entry_id.clone());
                    t.items.push(TranscriptItem::ActivityCard {
                        entry: WorkEntry {
                            id: entry_id,
                            status: EntryStatus::Completed,
                            duration_ms: Some(1120),
                            kind: WorkEntryKind::Command {
                                command: req.title.clone(),
                                cwd: Some("C:/dev/OpenCodex".into()),
                                exit_code: Some(0),
                                output: format!(
                                    "Approved ({decision}) in preview mode.\nrunning 88 tests — 88 passed; 0 failed"
                                ),
                            },
                        },
                    });
                }
                _ => {
                    let div_id = format!("prev-appr-div-{seq}");
                    self.transcript_view.mark_recent(div_id.clone());
                    t.items.push(TranscriptItem::SystemDivider {
                        id: div_id,
                        label: if decision == "cancel" {
                            "Approval cancelled".into()
                        } else {
                            "Approval declined".into()
                        },
                        detail: Some(req.title),
                        tone: DividerTone::Danger,
                    });
                }
            }
        }
        if let Some(meta) = self.state.thread_meta.get_mut(thread_key) {
            meta.status = ThreadStatus::Settled;
        }
        self.sync_transcript_list();
        self.sync_composer_editor_for_active_thread(cx);
        cx.notify();
    }

    pub(crate) fn resolve_proposed_plan(
        &mut self,
        plan_id: &str,
        decision: PlanDecision,
        cx: &mut Context<Self>,
    ) {
        let Some(thread_id) = self.state.selected_thread.clone() else {
            return;
        };
        if let Some(transcript) = self.state.transcripts.get_mut(&thread_id) {
            for item in &mut transcript.items {
                if let TranscriptItem::ProposedPlan {
                    id, decision: slot, ..
                } = item
                    && id == plan_id
                {
                    *slot = decision;
                }
            }
            if matches!(self.backend, BackendPort::Preview) {
                if decision == PlanDecision::Approved {
                    self.composer.active_plans.insert(
                        thread_id.clone(),
                        ActivePlanProgress {
                            explanation: Some("Implementing approved plan".into()),
                            steps: vec![
                                PlanStep {
                                    label: "Wire prompt submission & attachments".into(),
                                    status: PlanStepStatus::InProgress,
                                },
                                PlanStep {
                                    label: "Bind models/list and workspace settings".into(),
                                    status: PlanStepStatus::Pending,
                                },
                                PlanStep {
                                    label: "Route approval requests and typed forms".into(),
                                    status: PlanStepStatus::Pending,
                                },
                            ],
                            expanded: true,
                        },
                    );
                } else {
                    self.composer.active_plans.remove(&thread_id);
                }
            }
        }
        cx.notify();
    }

    pub(crate) fn interrupt_active_turn(&mut self, cx: &mut Context<Self>) {
        self.preview_stream_task = None;
        let Some(thread_id) = self.state.selected_thread.clone() else {
            return;
        };
        if !matches!(self.backend, BackendPort::Preview) {
            self.state.notice =
                Some("Turn interrupt connects to codex app-server in Phase 2.".into());
            cx.notify();
            return;
        }
        self.preview_turn_seq += 1;
        let seq = self.preview_turn_seq;
        if let Some(transcript) = self.state.transcripts.get_mut(&thread_id) {
            for item in &mut transcript.items {
                match item {
                    TranscriptItem::AssistantMessage {
                        streaming,
                        interrupted,
                        ..
                    } if *streaming => {
                        *streaming = false;
                        *interrupted = true;
                    }
                    TranscriptItem::WorkGroup {
                        running, entries, ..
                    } if *running => {
                        *running = false;
                        for e in entries {
                            if e.status == EntryStatus::Running {
                                e.status = EntryStatus::Interrupted;
                            }
                        }
                    }
                    _ => {}
                }
            }
            let div_id = format!("prev-int-{seq}");
            self.transcript_view.mark_recent(div_id.clone());
            transcript.items.push(TranscriptItem::SystemDivider {
                id: div_id,
                label: "Turn interrupted".into(),
                detail: Some("Stopped from composer".into()),
                tone: DividerTone::Danger,
            });
        }
        if let Some(meta) = self.state.thread_meta.get_mut(&thread_id) {
            meta.status = ThreadStatus::Settled;
        }
        self.sync_transcript_list();
        self.sync_composer_editor_for_active_thread(cx);
        cx.notify();
    }

    pub(crate) fn submit_composer(&mut self, cx: &mut Context<Self>) {
        if !self.state.connection.is_connected() {
            return;
        }
        let key = ComposerState::draft_key(self.state.selected_thread.as_deref());

        // 1. Active question flow: Enter advances or submits validated answers.
        if let Some(req) = self.composer.approvals.get(&key)
            && req.is_question_flow()
        {
            if req.is_last_question() {
                self.submit_pending_questions(&key, cx);
            } else if req.can_advance_current() {
                self.step_pending_question(&key, 1, cx);
            }
            return;
        }

        let draft = self.composer.draft(&key);
        if !draft.has_content() || draft.exceeds_prompt_limit() {
            return;
        }

        if !matches!(self.backend, BackendPort::Preview) {
            self.state.notice =
                Some("Live prompt submission connects to codex app-server in Phase 2.".into());
            cx.notify();
            return;
        }

        let prompt_text = draft.text.trim().to_owned();
        let attachment_names: Vec<String> =
            draft.attachments.iter().map(|a| a.name.clone()).collect();

        // Clear the active draft before mutating the thread.
        self.composer.drafts.remove(&key);
        self.composer.inline_notice = None;
        self.composer.active_popover = None;

        // 2. If a non-question approval is pending, submitting text declines with feedback.
        if let Some(req) = self.composer.approvals.remove(&key) {
            self.preview_turn_seq += 1;
            let seq = self.preview_turn_seq;
            if let Some(t) = self.state.transcripts.get_mut(&key) {
                let div_id = format!("prev-decl-fb-{seq}");
                let user_id = format!("prev-u-{seq}");
                self.transcript_view.mark_recent(div_id.clone());
                self.transcript_view.mark_recent(user_id.clone());
                t.items.push(TranscriptItem::SystemDivider {
                    id: div_id,
                    label: "Approval declined with feedback".into(),
                    detail: Some(req.title),
                    tone: DividerTone::Danger,
                });
                t.items.push(TranscriptItem::UserMessage {
                    id: user_id,
                    text: prompt_text,
                    timestamp: Some("Just now".into()),
                    attachments: attachment_names,
                });
            }
            if let Some(meta) = self.state.thread_meta.get_mut(&key) {
                meta.status = ThreadStatus::Settled;
                meta.has_draft = false;
            }
            self.sync_transcript_list();
            self.sync_composer_editor_for_active_thread(cx);
            cx.notify();
            return;
        }

        // 3. Normal send or Steer (creating a new thread if submitted from DraftHero).
        let is_steer = self.is_active_turn_running();
        let thread_id = self.ensure_preview_thread(&prompt_text, cx);
        self.preview_turn_seq += 1;
        let seq = self.preview_turn_seq;
        let assistant_id = format!("prev-a-{seq}");
        let model_name = self
            .composer
            .active_model()
            .map_or("GPT-5.4", |m| m.short_name.as_str())
            .to_owned();
        let effort = self.composer.selected_effort.clone();
        let access_label = composer::model::access_descriptor(self.composer.access).label;

        if let Some(t) = self.state.transcripts.get_mut(&thread_id) {
            // Settle any previous running indicator when steering.
            if is_steer {
                for item in &mut t.items {
                    if let TranscriptItem::AssistantMessage { streaming, .. } = item {
                        *streaming = false;
                    }
                }
            }
            let user_id = format!("prev-u-{seq}");
            self.transcript_view.mark_recent(user_id.clone());
            self.transcript_view.mark_recent(assistant_id.clone());
            t.items.push(TranscriptItem::UserMessage {
                id: user_id,
                text: prompt_text.clone(),
                timestamp: Some("Just now".into()),
                attachments: attachment_names,
            });
            t.items.push(TranscriptItem::AssistantMessage {
                id: assistant_id.clone(),
                text: if is_steer {
                    format!(
                        "Steering active turn with **{model_name}** (`{effort}`, {access_label})…"
                    )
                } else {
                    format!("Working with **{model_name}** (`{effort}`, {access_label})…")
                },
                timestamp: None,
                streaming: true,
                interrupted: false,
            });
        }
        if let Some(meta) = self.state.thread_meta.get_mut(&thread_id) {
            meta.status = ThreadStatus::Working;
            meta.relative_time = Some("now".into());
            meta.has_draft = false;
        }

        self.sync_transcript_list();
        self.sync_composer_editor_for_active_thread(cx);

        // Simulated incremental preview streaming (stoppable via Stop button).
        let chunks = [
            format!(
                "Received your prompt in **isolated preview mode** using `{model_name}` (`{effort}` effort, *{access_label}*).\n\n"
            ),
            format!(
                "> Prompt preview: *{}*\n\n",
                prompt_text.chars().take(120).collect::<String>()
            ),
            "You can test **Stop** mid-stream, **Steer** with a follow-up message, or switch threads while preserving drafts.\n\n".to_owned(),
            "Live `codex app-server` streaming connects in **Phase 2** once the full frontend is approved.".to_owned(),
        ];

        let target_thread = thread_id.clone();
        let target_msg = assistant_id.clone();
        self.preview_stream_task = Some(cx.spawn(async move |this, cx| {
            let mut acc = String::new();
            for (idx, chunk) in chunks.into_iter().enumerate() {
                cx.background_executor()
                    .timer(Duration::from_millis(320))
                    .await;
                acc.push_str(&chunk);
                let done = idx == 3;
                let text_now = acc.clone();
                let t_id = target_thread.clone();
                let m_id = target_msg.clone();
                let updated = this.update(cx, |this, cx| {
                    if let Some(transcript) = this.state.transcripts.get_mut(&t_id) {
                        for item in &mut transcript.items {
                            if let TranscriptItem::AssistantMessage {
                                id,
                                text,
                                streaming,
                                timestamp,
                                ..
                            } = item
                                && id == &m_id
                            {
                                *text = text_now.clone();
                                if done {
                                    *streaming = false;
                                    *timestamp = Some("Just now".into());
                                }
                            }
                        }
                    }
                    if done {
                        if let Some(meta) = this.state.thread_meta.get_mut(&t_id) {
                            meta.status = ThreadStatus::Settled;
                        }
                        this.sync_composer_editor_for_active_thread(cx);
                    }
                    cx.notify();
                });
                if updated.is_err() {
                    break;
                }
            }
        }));
        cx.notify();
    }

    fn ensure_preview_thread(&mut self, title_seed: &str, _cx: &mut Context<Self>) -> String {
        if let Some(existing) = self.state.selected_thread.clone() {
            return existing;
        }
        self.preview_turn_seq += 1;
        let id = format!("prev-new-{}", self.preview_turn_seq);
        let title: String = title_seed
            .lines()
            .next()
            .unwrap_or("New thread")
            .trim()
            .chars()
            .take(56)
            .collect();
        let title = if title.is_empty() {
            "New thread".to_owned()
        } else {
            title
        };
        let cwd = self.state.active_project_path().map(ToOwned::to_owned);
        self.state.threads.insert(
            0,
            ThreadSummary {
                id: id.clone(),
                title,
                cwd,
            },
        );
        self.state.thread_meta.insert(
            id.clone(),
            ThreadMeta {
                status: ThreadStatus::Working,
                relative_time: Some("now".into()),
                branch: Some("feat/gpui-frontend-rewrite".into()),
                has_draft: false,
            },
        );
        self.state
            .transcripts
            .insert(id.clone(), ThreadTranscript::default());
        self.state.navigate_to(Some(id.clone()));
        id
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

    pub(super) fn toggle_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.terminal.open = !self.terminal.open;
        if self.terminal.open {
            self.terminal_input.focus_handle(cx).focus(window, cx);
        }
        self.sync_panel_mounts(cx);
        cx.notify();
    }

    fn submit_terminal_command(&mut self, cmd: String, cx: &mut Context<Self>) {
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

    fn switch_preview_scenario(&mut self, scenario: PreviewScenario, cx: &mut Context<Self>) {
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
            } else if self.confirm_dialog.is_some() {
                self.confirm_dialog = None;
            } else if self.shortcuts_open {
                self.shortcuts_open = false;
            } else if self.transcript_view.find.open {
                self.transcript_view.find.open = false;
            } else if self.thread_menu_target.is_some()
                || self.scope_menu_open
                || self.scenario_menu_open
                || self.composer.active_popover.is_some()
            {
                self.close_popovers();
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

        if mods.control && !mods.alt && mods.shift {
            match key {
                "u" | "U" => {
                    self.state.route = ShellRoute::Usage;
                    cx.notify();
                    cx.stop_propagation();
                }
                "e" | "E" => {
                    self.state.route = ShellRoute::Extensions;
                    cx.notify();
                    cx.stop_propagation();
                }
                _ => {}
            }
            return;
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
            || self.rename_input.focus_handle(cx).is_focused(window)
            || self.find_input.focus_handle(cx).is_focused(window)
            || self.review_arg_input.focus_handle(cx).is_focused(window)
            || self.terminal_input.focus_handle(cx).is_focused(window)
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
                    this.request_archive_thread(id_archive.clone(), cx);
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

        surface = surface
            .child(separator(p, Orientation::Horizontal))
            .child(
                button(
                    "prev-shortcuts",
                    p,
                    ButtonVariant::Ghost,
                    ButtonSize::Xs,
                    Some("Keyboard shortcuts"),
                    Some(Icon::Code),
                    false,
                )
                .w_full()
                .justify_start()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.scenario_menu_open = false;
                    this.shortcuts_open = true;
                    cx.notify();
                })),
            )
            .child(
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
        let rm = self.state.prefs.reduced_motion;
        let route_tag: usize = match self.state.route {
            ShellRoute::Thread => 0,
            ShellRoute::Settings => 1,
            ShellRoute::Usage => 2,
            ShellRoute::Extensions => 3,
        };
        let body = if self.state.route == ShellRoute::Usage {
            usage::usage_full_view(self, cx, p).into_any_element()
        } else if self.state.route == ShellRoute::Settings {
            settings::settings_view(self, cx, p).into_any_element()
        } else if self.state.route == ShellRoute::Extensions {
            extensions::extensions_view(self, cx, p).into_any_element()
        } else if self.state.route.is_utility() {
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
                "This view lands in the next M5 increment.",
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
            .into_any_element()
        } else if self.state.selected().is_some() {
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .flex_col()
                .child(transcript::timeline_view(self, window, cx, p))
                .child(composer::composer_dock(self, window, cx, p))
                .into_any_element()
        } else {
            composer::draft_hero(self, window, cx, p).into_any_element()
        };

        let animated_body = step_in_fill(("route-view", route_tag), body, 4.0, rm);

        let term_target_h = if self.terminal.open {
            rem(f32::from(self.terminal.height))
        } else {
            rem(0.0)
        };
        let term_instant = rm || self.resizing_terminal;

        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .bg(rgba(p.background))
            .child(animated_body)
            .when(self.terminal.open, |col| {
                col.child(
                    div()
                        .id("terminal-resize-handle")
                        .h(px(4.0))
                        .mb(px(-2.0))
                        .w_full()
                        .flex_shrink_0()
                        .cursor(gpui::CursorStyle::ResizeUpDown)
                        .hover(|s| s.bg(rgba(p.ring)))
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.resizing_terminal = true;
                                cx.notify();
                            }),
                        ),
                )
            })
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .overflow_hidden()
                    .with_spring(
                        "terminal-drawer-height",
                        spring_rem(Springs::DRAWER, term_target_h, term_instant),
                        |el, h| el.h(h),
                    )
                    .when(self.terminal.open || self.terminal_mounted, |d| {
                        d.child(panels::terminal_drawer(self, window, cx, p))
                    }),
            )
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
        let any_popover = self.thread_menu_target.is_some()
            || self.scope_menu_open
            || self.scenario_menu_open
            || self.composer.active_popover.is_some();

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
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                let x = f32::from(event.position.x);
                if this.resizing_sidebar {
                    if should_collapse_sidebar_drag(x) {
                        this.state.prefs.navigation = false;
                        this.resizing_sidebar = false;
                        this.sync_panel_mounts(cx);
                        this.save_prefs(cx);
                    } else {
                        let next = clamp_sidebar_width(x);
                        if next != this.state.prefs.left_width {
                            this.state.prefs.left_width = next;
                            cx.notify();
                        }
                    }
                } else if this.resizing_right_panel {
                    let total_w = f32::from(window.bounds().size.width);
                    let next = clamp_right_panel_width(total_w - x);
                    if next != this.right_panel.width {
                        this.right_panel.width = next;
                        cx.notify();
                    }
                } else if this.resizing_terminal {
                    let y = f32::from(event.position.y);
                    let total_h = f32::from(window.bounds().size.height);
                    let next = clamp_terminal_height(total_h - y, total_h);
                    if next != this.terminal.height {
                        this.terminal.height = next;
                        cx.notify();
                    }
                } else if this.transcript_nav.is_dragging() {
                    this.drag_transcript_scrollbar(event, cx);
                }
            }))
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    if this.resizing_sidebar {
                        this.resizing_sidebar = false;
                        this.save_prefs(cx);
                    }
                    if this.resizing_right_panel {
                        this.resizing_right_panel = false;
                        cx.notify();
                    }
                    if this.resizing_terminal {
                        this.resizing_terminal = false;
                        cx.notify();
                    }
                    this.finish_transcript_scrollbar(cx);
                }),
            )
            .when(wide, |root| {
                let rm = self.state.prefs.reduced_motion;
                let sb_target_w = if show_docked {
                    rem(f32::from(self.state.prefs.left_width))
                } else {
                    rem(0.0)
                };
                let sb_instant = rm || self.resizing_sidebar;
                root.child(
                    div()
                        .h_full()
                        .flex_shrink_0()
                        .overflow_hidden()
                        .with_spring(
                            "docked-sidebar-width",
                            spring_rem(Springs::DRAWER, sb_target_w, sb_instant),
                            |el, w| el.w(w),
                        )
                        .when(show_docked || self.sidebar_mounted, |d| {
                            d.child(sidebar::sidebar(self, window, cx, &p, show_docked))
                        }),
                )
                .when(show_docked, |r| {
                    r.child(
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
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .flex()
                            .flex_row()
                            .child(self.main_canvas(window, cx, &p))
                            .when(wide, |row| {
                                let rm = self.state.prefs.reduced_motion;
                                let rp_target_w = if self.right_panel.open {
                                    rem(f32::from(self.right_panel.width))
                                } else {
                                    rem(0.0)
                                };
                                let rp_instant = rm || self.resizing_right_panel;
                                row.when(self.right_panel.open, |r| {
                                    r.child(
                                        div()
                                            .id("right-panel-resize-handle")
                                            .w(px(4.0))
                                            .mr(px(-2.0))
                                            .h_full()
                                            .flex_shrink_0()
                                            .cursor(gpui::CursorStyle::ResizeLeftRight)
                                            .hover(|s| s.bg(rgba(p.ring)))
                                            .on_mouse_down(
                                                gpui::MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    this.resizing_right_panel = true;
                                                    cx.notify();
                                                }),
                                            ),
                                    )
                                })
                                .child(
                                    div()
                                        .h_full()
                                        .flex_shrink_0()
                                        .overflow_hidden()
                                        .with_spring(
                                            "docked-right-panel-width",
                                            spring_rem(Springs::DRAWER, rp_target_w, rp_instant),
                                            |el, w| el.w(w),
                                        )
                                        .when(
                                            self.right_panel.open || self.right_panel_mounted,
                                            |d| d.child(panels::right_panel(self, cx, &p)),
                                        ),
                                )
                            }),
                    ),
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
                    .child(sidebar::sidebar(self, window, cx, &p, true));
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
                let backdrop = fade_backdrop("anim-overlay-backdrop", backdrop_base, rm);
                root.child(backdrop).child(sheet)
            })
            .when(self.right_panel.open && !wide, |root| {
                let width_px = f32::from(self.right_panel.width);
                let rm = self.state.prefs.reduced_motion;
                let sheet_base = div()
                    .id("right-panel-overlay-sheet")
                    .occlude()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right_0()
                    .child(panels::right_panel(self, cx, &p));
                let sheet = if let Some(anim) = drawer_animation(rm) {
                    sheet_base
                        .with_animation("anim-overlay-right-panel", anim, move |el, delta| {
                            el.mr(rem(-width_px * (1.0 - delta)))
                        })
                        .into_any_element()
                } else {
                    sheet_base.into_any_element()
                };
                let backdrop_base = div()
                    .id("right-panel-overlay-backdrop")
                    .occlude()
                    .absolute()
                    .inset_0()
                    .bg(rgba(p.backdrop))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.right_panel.open = false;
                        cx.notify();
                    }));
                let backdrop = fade_backdrop("anim-overlay-rp-backdrop", backdrop_base, rm);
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
            .children(composer::composer_popovers(self, &p, cx))
            .children(overlays::toast_stack(self, &p, cx))
            .children(overlays::confirm_dialog(self, &p, cx))
            .children(overlays::shortcuts_dialog(self, &p, cx))
            .children(mermaid_modal(self, &p, cx))
    }
}
