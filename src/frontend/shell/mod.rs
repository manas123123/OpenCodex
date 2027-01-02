//! Unified Application Shell powering BOTH the live app (`--new-app`)
//! and the isolated fixture preview (`--preview`).
//!
//! Layout structure mirrors T3 Code (`ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - Full-height two-column split (`Sidebar` | `SidebarInset`)
//! - Borderless `52px` `ChatHeader` aligned horizontally with `SidebarChromeHeader`
//! - M3 Virtualized `MessagesTimeline` (`ListState`), `WorkLog`, Markdown, diffs,
//!   Mermaid viewer modal, `ThreadFindBar` (`Ctrl+F`), and `ScrollToEndButton`

mod actions_composer;
mod actions_panels;
mod actions_workspace;
mod backend;
mod header;
mod menus;
mod shortcuts;
mod sidebar;
mod text_input;

use gpui::{
    AnimationExt, Context, Entity, FocusHandle, IntoElement, ListAlignment, ListState,
    MouseMoveEvent, MouseUpEvent, Render, Window, div, prelude::*, px, rgba,
};

use crate::{
    codex::Client,
    frontend::{
        composer::{
            self,
            editor::{ComposerEditor, ComposerEditorEvent},
            model::ComposerState,
        },
        extensions::{self, model::ExtensionsState},
        icons::Icon,
        motion::{Springs, drawer_animation, fade_backdrop, spring_rem, step_in_fill},
        overlays::{self, ConfirmDialogState, ToastQueue},
        panels::{
            self, RightPanelState, TerminalDrawerState, clamp_right_panel_width,
            clamp_terminal_height,
            terminal::{TerminalLine, TerminalLineTone},
        },
        preview::{
            PreviewScenario, build_scenario_state, populate_composer_fixtures,
            populate_extensions_fixtures, populate_usage_fixtures,
        },
        primitives::{ButtonSize, ButtonVariant, EmptySize, button, empty_state},
        settings::{self, SettingsSection},
        state::{
            AppState, ConnectionState, Preferences, SIDEBAR_OVERLAY_BREAKPOINT, ShellRoute,
            ThreadStatus, clamp_sidebar_width, should_collapse_sidebar_drag, ui_rem_px,
        },
        theme::{FONT_SANS, Palette, ThemeMode, rem},
        transcript::{
            self, markdown::MarkdownCache, mermaid::mermaid_modal, model::ThreadTranscript,
            model::TranscriptViewState, navigation::TranscriptNavigation,
        },
        usage::{self, model::UsageState},
    },
};

use backend::{BackendPort, LiveSessionState, settle_streaming_on_disconnect};
pub(crate) use header::caption_buttons;
pub(crate) use menus::ThreadMenuAnchor;
use text_input::{SingleLineInput, TextInputEvent};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum LabelEditMode {
    Create,
    Rename(String),
    RenameProject(String),
}

pub(crate) struct AppShell {
    pub(crate) state: AppState,
    pub(super) theme: ThemeMode,
    pub(in crate::frontend::shell) backend: BackendPort,
    pub(in crate::frontend::shell) live: LiveSessionState,
    pub(crate) preview_scenario: Option<PreviewScenario>,
    pub(crate) search_input: Entity<SingleLineInput>,
    pub(super) label_input: Entity<SingleLineInput>,
    pub(super) rename_input: Entity<SingleLineInput>,
    pub(crate) find_input: Entity<SingleLineInput>,
    pub(crate) review_arg_input: Entity<SingleLineInput>,
    pub(crate) terminal_input: Entity<SingleLineInput>,
    pub(crate) api_key_input: Entity<SingleLineInput>,
    pub(crate) onboarding: crate::frontend::onboarding::OnboardingState,
    pub(crate) terminal_focus: FocusHandle,
    pub(crate) extensions_search_input: Entity<SingleLineInput>,
    pub(crate) root_focus: FocusHandle,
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
    pub(super) resizing_right_panel: bool,
    pub(super) resizing_terminal: bool,
    pub(crate) transcript_list: ListState,
    pub(crate) transcript_nav: TranscriptNavigation,
    pub(crate) transcript_view: TranscriptViewState,
    pub(crate) markdown_cache: MarkdownCache,
    pub(super) copy_reset_task: Option<gpui::Task<()>>,
    pub(crate) preview_stream_task: Option<gpui::Task<()>>,
    pub(crate) preview_turn_seq: usize,
    pub(crate) renaming_thread: Option<String>,
    pub(super) abandon_rename_on_blur: bool,
    pub(super) thread_menu_target: Option<String>,
    pub(super) thread_menu_anchor: ThreadMenuAnchor,
    pub(super) label_menu_target: Option<String>,
    pub(super) project_menu_target: Option<String>,
    pub(super) editing_label: Option<LabelEditMode>,
    pub(super) hovered_label: Option<String>,
    pub(super) sidebar_scroll: gpui::ScrollHandle,
    pub(super) scope_menu_open: bool,
    pub(super) scenario_menu_open: bool,
    pub(super) title_hovered: bool,
    pub(super) hovered_thread: Option<String>,
    pub(super) hovered_project: Option<String>,
    pub(super) mobile_sidebar_open: bool,
    pub(super) resizing_sidebar: bool,
    pub(super) sidebar_mounted: bool,
    pub(super) right_panel_mounted: bool,
    pub(super) terminal_mounted: bool,
    pub(super) panel_unmount_task: Option<gpui::Task<()>>,
    pub(super) window_visible: bool,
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
        let gen_id = 0u64;
        window
            .spawn(cx, async move |cx| {
                while let Ok(first) = events.recv().await {
                    let mut batch = Vec::with_capacity(8);
                    batch.push(first);
                    while batch.len() < 64
                        && let Ok(more) = events.try_recv()
                    {
                        batch.push(more);
                    }
                    let keep_going = cx.update(|_, cx| {
                        this.update(cx, |this, cx| {
                            if this.live.connection_gen != gen_id {
                                return false;
                            }
                            for event in batch {
                                this.on_event(event, cx);
                            }
                            true
                        })
                    });
                    if !matches!(keep_going, Ok(Ok(true))) {
                        break;
                    }
                }
            })
            .detach();

        Self::init(state, BackendPort::Live(client), None, window, cx)
    }

    /// Replaces a disconnected `codex app-server` client with a fresh process,
    /// guarding against duplicate event streams via `live.connection_gen`.
    pub(crate) fn reconnect_live(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.backend.is_preview() {
            return;
        }
        self.live.connection_gen = self.live.connection_gen.wrapping_add(1);
        let gen_id = self.live.connection_gen;
        self.live.extensions_loaded = false;
        self.live.loaded_threads.clear();
        self.live.older_cursors.clear();
        self.live.active_turns.clear();
        self.composer.approvals.clear();
        self.state.connection = ConnectionState::Connecting;
        self.state.loading_threads = true;
        self.state.notice = None;
        self.state.archiving.clear();
        settle_streaming_on_disconnect(&mut self.state.transcripts);
        for meta in self.state.thread_meta.values_mut() {
            if matches!(meta.status, ThreadStatus::Working | ThreadStatus::Attention) {
                meta.status = ThreadStatus::Settled;
            }
        }

        let client = Client::launch();
        let events = client.events.clone();
        // Replacing `self.backend` drops the previous `Client`, terminating its job object.
        self.backend = BackendPort::Live(client);
        let this = cx.weak_entity();
        window
            .spawn(cx, async move |cx| {
                while let Ok(first) = events.recv().await {
                    let mut batch = Vec::with_capacity(8);
                    batch.push(first);
                    while batch.len() < 64
                        && let Ok(more) = events.try_recv()
                    {
                        batch.push(more);
                    }
                    let keep_going = cx.update(|_, cx| {
                        this.update(cx, |this, cx| {
                            if this.live.connection_gen != gen_id {
                                return false;
                            }
                            for event in batch {
                                this.on_event(event, cx);
                            }
                            true
                        })
                    });
                    if !matches!(keep_going, Ok(Ok(true))) {
                        break;
                    }
                }
            })
            .detach();

        self.sync_composer_editor_for_active_thread(cx);
        cx.notify();
    }

    pub(crate) fn refresh_threads(&mut self, cx: &mut Context<Self>) {
        if let BackendPort::Live(client) = &self.backend {
            match client.list() {
                Ok(()) => {
                    self.state.loading_threads = true;
                }
                Err(err) => {
                    self.state.notice = Some(format!("Could not refresh threads: {err}"));
                }
            }
            cx.notify();
        }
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
        let label_input = cx.new(|cx| {
            SingleLineInput::new("sidebar-label-input", p, "Group name…", "", window, cx)
        });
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
        let api_key_input = cx.new(|cx| {
            SingleLineInput::new("onboarding-api-key-input", p, "sk-...", "", window, cx)
        });
        let onboarding = if preview_scenario == Some(PreviewScenario::Onboarding) {
            crate::frontend::onboarding::OnboardingState::new_onboarding_preview(
                crate::frontend::onboarding::OnboardingStep::AuthRequired,
            )
        } else if preview_scenario.is_some() {
            crate::frontend::onboarding::OnboardingState::new_ready_preview()
        } else {
            crate::frontend::onboarding::OnboardingState::new_live()
        };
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
            &label_input,
            |this, input, event: &TextInputEvent, cx| match event {
                TextInputEvent::Submit => {
                    let value = input.read(cx).value().to_owned();
                    this.commit_label_input(&value, cx);
                }
                TextInputEvent::Cancel | TextInputEvent::Blur => {
                    if this.editing_label.is_some() {
                        this.editing_label = None;
                        cx.notify();
                    }
                }
                TextInputEvent::Changed => {}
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
                ComposerEditorEvent::PasteImage(bytes) => {
                    this.attach_pasted_image(bytes.clone(), cx);
                }
                ComposerEditorEvent::PastePaths(paths) => {
                    this.attach_pasted_paths(paths.clone(), cx);
                }
            },
        )
        .detach();

        let mut composer = ComposerState {
            enter_sends: state.prefs.enter_sends,
            ..ComposerState::default()
        };
        composer_editor.update(cx, |e, _| e.set_enter_sends(state.prefs.enter_sends));
        let mut usage = UsageState::default();
        let mut extensions = ExtensionsState::default();
        let mut right_panel = RightPanelState::default();
        if state.prefs.right_panel_width
            >= crate::frontend::panels::right_panel::RIGHT_PANEL_MIN_WIDTH
        {
            right_panel.width = state.prefs.right_panel_width;
        }
        let mut terminal = TerminalDrawerState::default();
        if state.prefs.terminal_height >= crate::frontend::panels::terminal::TERMINAL_MIN_HEIGHT {
            terminal.height = state.prefs.terminal_height;
        }
        if let Some(scenario) = preview_scenario {
            populate_composer_fixtures(scenario, &mut composer);
            populate_usage_fixtures(scenario, &mut usage);
            populate_extensions_fixtures(scenario, &mut extensions);
        } else {
            // Never display preview model fixtures or simulator banners in live mode.
            composer.catalog.clear();
            composer.selected_model.clear();
            composer.selected_effort.clear();
            usage.history = crate::frontend::usage::history::UsageHistory::load();
            if let Some(tab) = terminal.active_tab_mut() {
                tab.lines = vec![TerminalLine {
                    tone: TerminalLineTone::System,
                    text: "Interactive terminal — press Ctrl+` or open a tab to start a shell session.".into(),
                }];
            }
        }

        let initial_slots = state
            .selected_thread
            .as_deref()
            .and_then(|id| state.transcripts.get(id))
            .map_or(0, slot_count_for);
        let transcript_list = ListState::new(initial_slots, ListAlignment::Bottom, px(360.0));
        transcript_list.set_follow_mode(gpui::FollowMode::Tail);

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

        let terminal_focus = cx.focus_handle();
        let root_focus = cx.focus_handle();
        root_focus.focus(window, cx);
        let sidebar_mounted = state.prefs.navigation;
        let mut shell = Self {
            state,
            theme,
            backend,
            live: LiveSessionState::default(),
            preview_scenario,
            search_input,
            label_input,
            rename_input,
            find_input,
            review_arg_input,
            terminal_input,
            api_key_input,
            onboarding,
            terminal_focus,
            root_focus,
            extensions_search_input,
            composer_editor,
            composer,
            right_panel,
            terminal,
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
            label_menu_target: None,
            project_menu_target: None,
            editing_label: None,
            hovered_label: None,
            sidebar_scroll: gpui::ScrollHandle::new(),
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

    pub(crate) fn is_preview_mode(&self) -> bool {
        self.backend.is_preview()
    }

    pub(crate) fn is_fetching_extensions(&self) -> bool {
        self.live.extensions_fetching
    }

    /// Suppresses repeating scene animations when either user `reduced_motion`
    /// is enabled or the window is minimized/hidden/cloaked.
    pub(crate) fn effective_reduced_motion(&self) -> bool {
        self.state.prefs.reduced_motion || !self.window_visible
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
                "Return to the conversation view.",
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
            .min_w_0()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .bg(rgba(p.background))
            .when_some(self.state.notice.clone(), |col, msg| {
                col.child(
                    div()
                        .id("app-notice-banner")
                        .w_full()
                        .flex_shrink_0()
                        .px(rem(14.0))
                        .py(rem(8.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(rem(10.0))
                        .border_b_1()
                        .border_color(rgba(p.error_border))
                        .bg(rgba(p.error_surface))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(crate::frontend::theme::TypeScale::XS)
                                .text_color(rgba(p.error_foreground))
                                .child(msg),
                        )
                        .child(
                            button(
                                "app-notice-dismiss",
                                p,
                                ButtonVariant::GhostMuted,
                                ButtonSize::IconXs,
                                None,
                                Some(Icon::X),
                                false,
                            )
                            .aria_label("Dismiss notice")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.notice = None;
                                cx.notify();
                            })),
                        ),
                )
            })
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

pub(super) fn slot_count_for(transcript: &ThreadTranscript) -> usize {
    transcript.items.len() + usize::from(transcript.has_older || transcript.loading_older)
}

impl Render for AppShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = *self.theme.palette();
        if self.onboarding.is_blocking() {
            return div()
                .id("app-shell-root")
                .track_focus(&self.root_focus)
                .relative()
                .size_full()
                .overflow_hidden()
                .bg(rgba(p.background))
                .text_color(rgba(p.foreground))
                .font_family(FONT_SANS)
                .child(crate::frontend::onboarding::onboarding_view(
                    self, window, cx, &p,
                ))
                .children(overlays::toast_stack(self, &p, cx))
                .into_any_element();
        }
        let wide = f32::from(window.bounds().size.width) >= SIDEBAR_OVERLAY_BREAKPOINT;
        let show_docked = wide && self.state.prefs.navigation;
        let show_overlay = !wide && self.mobile_sidebar_open;
        let any_popover = self.thread_menu_target.is_some()
            || self.label_menu_target.is_some()
            || self.project_menu_target.is_some()
            || self.scope_menu_open
            || self.scenario_menu_open
            || self.composer.active_popover.is_some();

        div()
            .id("app-shell-root")
            .track_focus(&self.root_focus)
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
                let scale = (f32::from(this.state.prefs.ui_scale_percent) / 100.0).max(0.5);
                let x = f32::from(event.position.x) / scale;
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
                    let total_w = f32::from(window.bounds().size.width) / scale;
                    let next = clamp_right_panel_width(total_w - x);
                    if next != this.right_panel.width {
                        this.right_panel.width = next;
                        cx.notify();
                    }
                } else if this.resizing_terminal {
                    let y = f32::from(event.position.y) / scale;
                    let total_h = f32::from(window.bounds().size.height) / scale;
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
                cx.listener(|this, _: &MouseUpEvent, window, cx| {
                    if this.resizing_sidebar {
                        this.resizing_sidebar = false;
                        this.save_prefs(cx);
                    }
                    if this.resizing_right_panel {
                        this.resizing_right_panel = false;
                        this.state.prefs.right_panel_width = this.right_panel.width;
                        this.save_prefs(cx);
                    }
                    if this.resizing_terminal {
                        this.resizing_terminal = false;
                        this.state.prefs.terminal_height = this.terminal.height;
                        this.resize_active_live_terminal(window);
                        this.save_prefs(cx);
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
                    .top(rem(52.0))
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
                        .occlude()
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
            .children(self.label_menu(cx, &p))
            .children(self.project_menu(cx, &p))
            .children(self.scope_menu(cx, &p))
            .children(self.scenario_menu(cx, &p))
            .children(composer::composer_popovers(self, &p, cx))
            .children(overlays::toast_stack(self, &p, cx))
            .children(overlays::confirm_dialog(self, &p, cx))
            .children(overlays::shortcuts_dialog(self, &p, cx))
            .children(mermaid_modal(self, &p, cx))
            .into_any_element()
    }
}
