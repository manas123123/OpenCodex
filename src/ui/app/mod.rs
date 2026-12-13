//! Native conversation UI for App Server chat and review turns.

mod approvals;
mod composer;
mod conversation;
mod diagram;
mod markdown;
mod navigation;
mod preferences;
mod review;
mod selection;
mod sidebar;
mod terminal;
mod turn;
mod usage;
mod workspace;

use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*, rgb};

use super::composer_input::ComposerInput;
use super::design::{BASE_REM, CHROME_WEIGHT, Colors, DARK, LIGHT};
use crate::codex::{Client, Event, Message, Prompt, Role, ThreadSummary, TurnStatus};

use conversation::DisplayMessage;
use sidebar::DraftTarget;

pub(crate) struct AppPreview {
    dark: bool,
    preferences: preferences::Preferences,
    workspace: workspace::Workspace,
    zoom_percent: u16,
    transcript: gpui::ListState,
    navigation: navigation::Navigation,
    formatted: markdown::Cache,
    diagram: Option<Entity<diagram::Viewer>>,
    selection: selection::Selection,
    transcript_focus: gpui::FocusHandle,
    client: Client,
    connected: bool,
    loading: bool,
    history_failed: bool,
    chat_drafts: std::collections::HashMap<DraftTarget, super::composer_input::Draft>,
    loading_older: bool,
    turn: turn::Turn,
    model_picker: composer::ModelPicker,
    attachments: composer::Attachments,
    archiving: Option<String>,
    threads: Vec<ThreadSummary>,
    selected_thread: Option<String>,
    messages: Vec<DisplayMessage>,
    older_cursor: Option<String>,
    status: String,
    draft: Entity<ComposerInput>,
    usage: usage::Usage,
    approvals: approvals::Approvals,
    review: review::Review,
}

impl AppPreview {
    pub fn new(window: &Window, cx: &mut Context<Self>) -> Self {
        Self::with_client(window, Client::launch(), cx)
    }

    fn with_client(window: &Window, client: Client, cx: &mut Context<Self>) -> Self {
        let events = client.events.clone();
        let this = cx.weak_entity();
        let preferences = preferences::Preferences::load();
        let dark = preferences.theme.dark(window);
        let colors = if dark { DARK } else { LIGHT };
        let draft = cx.new(|cx| ComposerInput::new(colors, cx));
        if !preferences.enter_sends {
            draft.update(cx, |input, cx| input.set_enter_newline(true, cx));
        }
        cx.subscribe(
            &draft,
            |this, _, images: &super::composer_input::PastedImages, cx| {
                this.paste_images(images.clone(), cx);
            },
        )
        .detach();
        window
            .spawn(cx, async move |cx| {
                while let Ok(event) = events.recv().await {
                    if !matches!(
                        cx.update(|window, cx| {
                            this.update(cx, |this, cx| this.on_event(event, window, cx))
                        }),
                        Ok(Ok(()))
                    ) {
                        break;
                    }
                }
            })
            .detach();
        Self {
            dark,
            preferences,
            workspace: workspace::Workspace::new(terminal::Terminal::new(colors, cx)),
            zoom_percent: 100,
            transcript: Self::transcript_state(cx),
            navigation: Default::default(),
            formatted: Default::default(),
            diagram: None,
            selection: selection::Selection::default(),
            transcript_focus: cx.focus_handle(),
            client,
            connected: false,
            loading: false,
            history_failed: false,
            chat_drafts: Default::default(),
            loading_older: false,
            turn: Default::default(),
            model_picker: Default::default(),
            attachments: Default::default(),
            archiving: None,
            threads: Vec::new(),
            selected_thread: None,
            messages: Vec::new(),
            older_cursor: None,
            status: "Connecting to Codex…".into(),
            draft,
            usage: Default::default(),
            approvals: Default::default(),
            review: Default::default(),
        }
    }

    fn colors(&self) -> Colors {
        if self.dark { DARK } else { LIGHT }
    }

    fn on_event(&mut self, event: Event, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            Event::Connected => {
                self.connected = true;
                let _ = self.client.usage();
                let _ = self.client.read_workspace(self.project());
                if let Err(error) = self.client.models() {
                    self.model_picker.catalog = Some(Err(error));
                }
                self.status = "Loading chats…".into();
            }
            Event::Threads(threads) => {
                let first_list = self.threads.is_empty() && !self.turn.is_busy();
                self.threads = threads;
                self.connected = true;
                if first_list {
                    self.status = if self.threads.len() == 50 {
                        "Showing 50 recent chats · read-only turns".into()
                    } else {
                        "Connected · read-only turns".into()
                    };
                }
            }
            Event::ThreadRenamed { id, name } => {
                if let Some(thread) = self.threads.iter_mut().find(|thread| thread.id == id) {
                    thread.title = name;
                }
                self.status = "Thread renamed".into();
            }
            Event::ThreadArchiveFailed(id, message) => {
                if self.archiving.as_ref() == Some(&id) {
                    self.archiving = None;
                }
                self.status = format!("Could not confirm thread archive: {message}");
            }
            Event::ThreadArchived(id) => {
                if self.archiving.as_ref() == Some(&id) {
                    self.archiving = None;
                }
                self.threads.retain(|thread| thread.id != id);
                self.preferences.pinned.retain(|thread| thread != &id);
                if self.selected_thread.as_deref() == Some(id.as_str()) && self.can_navigate() {
                    self.select_chat(None, window, cx);
                }
                self.status = "Thread archived".into();
                self.save_preferences(cx);
            }
            Event::LibraryChanged(kind) => self.library_changed(kind, cx),
            Event::Library { kind, entries } => self.record_library(kind, entries),
            Event::CommandOutput { generation, output } => self.record_terminal(generation, output),
            Event::Models(models) => self.model_picker.catalog = Some(models),
            Event::WorkspaceSettings(cwd, settings) if cwd == self.project() => {
                self.model_picker.workspace = Some(settings)
            }
            Event::WorkspaceSettings(..) => {}
            Event::Approval(request) => self.receive_approval(request, cx),
            Event::ApprovalResolved(key) => self.resolve_approval(key, cx),
            Event::ApprovalRejected(key) => self.approval_rejected(key),
            Event::RateLimits(Ok(limits)) => {
                self.record_rate_limits(limits, cx);
            }
            Event::RateLimits(Err(_)) => self.usage.rates_unavailable = true,
            Event::AccountTokens(Ok(Some(total))) => {
                self.usage.account_tokens = Some(total);
                self.usage.totals_unavailable = false;
            }
            Event::AccountTokens(_) => self.usage.totals_unavailable = true,
            Event::ThreadTokens { thread_id, usage } => {
                if self.selected_thread.as_deref() == Some(thread_id.as_str())
                    || (self.selected_thread.is_none() && self.turn.is_busy())
                {
                    self.record_thread_usage(thread_id, usage);
                }
            }
            Event::History {
                thread_id,
                turns,
                older_cursor,
                prepend,
            } if self.selected_thread.as_deref() == Some(&thread_id) => {
                self.selection.clear();
                self.formatted.clear();
                let messages = conversation::history_messages(turns);
                if prepend {
                    let count = messages.len();
                    self.messages.splice(0..0, messages);
                    self.transcript.splice(0..0, count);
                    self.loading_older = false;
                } else {
                    self.messages = messages;
                    self.loading = false;
                    self.transcript.reset(self.messages.len());
                    self.transcript.set_follow_mode(gpui::FollowMode::Tail);
                }
                self.rebuild_prompt_index();
                self.older_cursor = older_cursor;
                self.status = "Connected · read-only turns".into();
            }
            Event::History { .. } => {}
            Event::HistoryFailed {
                thread_id,
                prepend,
                message,
            } if self.selected_thread.as_deref() == Some(&thread_id) => {
                if prepend {
                    self.loading_older = false;
                } else {
                    self.loading = false;
                    self.history_failed = true;
                }
                self.status = format!("Could not load chat history: {message}");
            }
            Event::HistoryFailed { .. } => {}
            Event::TurnAccepted {
                thread_id,
                turn_id,
                thread,
                settings,
            } => {
                if let Some(draft) = self.turn.accept(turn_id) {
                    let has_images = self.attachments.accepted(&self.draft_target());
                    if let Some(thread) = thread {
                        self.selected_thread = Some(thread.id.clone());
                        self.threads.retain(|existing| existing.id != thread.id);
                        self.threads.insert(0, thread);
                        self.threads.truncate(50);
                    }
                    self.model_picker.resolved.insert(thread_id, settings);
                    self.clear_unowned_approvals(cx);
                    self.push_message(DisplayMessage::from(Message {
                        role: Role::User,
                        text: if draft.trim().is_empty() && has_images {
                            "Image attachment".into()
                        } else {
                            draft.trim().to_owned()
                        },
                    }));
                    self.navigation.cancel_jump();
                    self.transcript.set_follow_mode(gpui::FollowMode::Tail);
                    if self.draft.read(cx).text == draft {
                        self.draft.update(cx, |input, cx| input.clear(window, cx));
                    }
                    self.status = "Codex is responding…".into();
                    if self.turn.is_stopping() {
                        self.status = "Stopping…".into();
                        self.interrupt_active();
                    }
                }
            }
            Event::SendRejected(error) => {
                if self.turn.reject() {
                    self.clear_unowned_approvals(cx);
                    self.status = format!("Message not sent: {error}");
                }
            }
            Event::ReviewAccepted { thread_id, turn_id }
                if self.selected_thread.as_deref() == Some(&thread_id) =>
            {
                if self.turn.accept(turn_id).is_some() {
                    self.clear_unowned_approvals(cx);
                    self.transcript.set_follow_mode(gpui::FollowMode::Tail);
                    if self.turn.is_stopping() {
                        self.interrupt_active();
                    } else {
                        self.status = "Review in progress…".into();
                    }
                }
            }
            Event::ReviewAccepted { .. } => {}
            Event::ReviewRejected(error) => {
                if self.turn.reject() {
                    self.clear_unowned_approvals(cx);
                    self.status = format!("Review not started: {error}");
                }
            }
            Event::ActivityOutput {
                thread_id,
                turn_id,
                item_id,
                text,
            } if self.selected_thread.as_deref() == Some(&thread_id)
                && self.turn.id() == Some(&turn_id) =>
            {
                self.append_activity_output(&item_id, &text);
            }
            Event::ActivityOutput { .. } => {}
            Event::Delta {
                item_id,
                thread_id,
                turn_id,
                text,
            } if self.selected_thread.as_deref() == Some(&thread_id)
                && self.turn.is_busy()
                && self.turn.id() == Some(&turn_id) =>
            {
                if let Some(index) = self
                    .messages
                    .iter()
                    .rposition(|m| m.item_id.as_ref() == Some(&item_id))
                {
                    let message = &mut self.messages[index];
                    if message.streaming {
                        let preview_changed = message.text.len() <= markdown::MAX_PREVIEW_BYTES;
                        message.text.push_str(&text);
                        if preview_changed {
                            self.transcript.remeasure_items(index..index + 1);
                        }
                    }
                } else {
                    self.push_message(DisplayMessage::streaming(item_id, text));
                }
            }
            Event::Delta { .. } => {}
            Event::AgentMessage {
                item_id,
                thread_id,
                turn_id,
                text,
                role,
            } if self.selected_thread.as_deref() == Some(&thread_id)
                && self.turn.id() == Some(&turn_id) =>
            {
                let mut message = DisplayMessage::from(Message { role, text });
                message.item_id = Some(item_id);
                if let Some(index) = self
                    .messages
                    .iter()
                    .rposition(|m| m.item_id == message.item_id)
                {
                    message.inherit_activity_expansion(&self.messages[index]);
                    self.messages[index] = message;
                    self.formatted.invalidate(index);
                    self.transcript.remeasure_items(index..index + 1);
                } else {
                    self.push_message(message);
                }
            }
            Event::AgentMessage { .. } => {}
            Event::TurnFinished {
                thread_id,
                turn_id,
                status,
                duration_ms,
            } if self.selected_thread.as_deref() == Some(&thread_id) => {
                if !self.turn.finish(&turn_id) {
                    return;
                }
                self.attachments.finished();
                self.clear_unowned_approvals(cx);
                self.finish_activity(&status);
                self.status = if status == TurnStatus::Completed {
                    "Connected · read-only turns".into()
                } else {
                    format!("Turn {}", status.label())
                };
                if status == TurnStatus::Completed
                    && self.messages.last().is_some_and(DisplayMessage::is_user)
                {
                    self.status = "Turn completed without a text reply".into();
                }
                self.summarize_finished_turn(duration_ms, status == TurnStatus::Interrupted);
                let _ = self.client.list();
            }
            Event::TurnFinished { .. } => {}
            Event::InterruptAccepted { thread_id, turn_id }
                if self.is_stopping_turn(&thread_id, &turn_id) =>
            {
                self.check_stop_after_grace_period(thread_id, turn_id, cx);
            }
            Event::InterruptAccepted { .. } => {}
            Event::InterruptFailed {
                thread_id,
                turn_id,
                message,
            } if self.is_stopping_turn(&thread_id, &turn_id) => {
                self.turn.stop_failed();
                self.status = format!("Could not confirm stop: {message}");
            }
            Event::InterruptFailed { .. } => {}
            Event::Notice(message) => self.status = message,
            Event::Disconnected(error) => {
                self.archiving = None;
                self.terminal_disconnected();
                self.attachments.finished();
                self.approvals = Default::default();
                self.connected = false;
                let uncertain = self.turn.is_busy() && self.turn.id().is_none();
                self.turn.fail();
                self.loading = false;
                self.loading_older = false;
                self.status = if uncertain {
                    format!("{error} · Check chat history before resending.")
                } else {
                    error
                };
            }
        }
        cx.notify();
    }

    fn push_message(&mut self, message: DisplayMessage) {
        let index = self.messages.len();
        let user = message.is_user();
        self.messages.push(message);
        if user {
            self.record_prompt(index);
        }
        self.transcript.splice(index..index, 1);
    }

    fn send_current(&mut self, cx: &mut Context<Self>) {
        if !self.can_send() {
            return;
        }
        let draft = self.draft.read(cx).text.clone();
        let text = draft.trim().to_owned();
        let images = self.attachments.draft(&self.draft_target()).to_vec();
        if text.is_empty() && images.is_empty() {
            return;
        }
        let settings = self.model_picker.choice.clone();
        if let Err(error) = self.client.send(
            self.selected_thread.clone(),
            self.project(),
            Prompt { text, images },
            settings,
            self.approvals.access,
        ) {
            self.status = error;
            cx.notify();
            return;
        }
        self.model_picker.dismiss();
        self.review = Default::default();
        self.turn.begin(draft);
        self.status = "Starting turn…".into();
        cx.notify();
    }
}

impl Render for AppPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = self.preferences.theme.dark(window);
        if self.dark != dark {
            self.dark = dark;
            let colors = self.colors();
            self.draft
                .update(cx, |input, cx| input.set_colors(colors, cx));
            self.workspace.terminal.set_colors(colors, cx);
        }
        let colors = self.colors();
        window.set_rem_size(gpui::px(BASE_REM * f32::from(self.zoom_percent) / 100.));
        if window.focused(cx).is_none() {
            let focus = self.transcript_focus.clone();
            window.defer(cx, move |window, cx| {
                if window.focused(cx).is_none() {
                    focus.focus(window, cx);
                }
            });
        }
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(rgb(colors.chrome))
            .text_color(rgb(colors.text))
            .font_family("Geist")
            .font_weight(CHROME_WEIGHT)
            .on_key_down(super::handle_tab)
            .on_mouse_move(
                cx.listener(|this, event, window, cx| this.drag_splitter(event, window, cx)),
            )
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _, cx| this.finish_resize(cx)),
            )
            .on_mouse_up_out(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _, cx| this.finish_resize(cx)),
            )
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                if this.diagram.is_some() {
                    if event.keystroke.key == "escape" {
                        this.diagram = None;
                        cx.notify();
                    }
                    cx.stop_propagation();
                    return;
                }
                if event.keystroke.key == "escape" && this.model_picker.dismiss() {
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                if this.workspace_key(event, window, cx) {
                    cx.stop_propagation();
                    return;
                }
                if !event.keystroke.modifiers.control {
                    return;
                }
                match event.keystroke.key.as_str() {
                    "+" | "=" | "-" | "_" | "0" => {
                        let next = match event.keystroke.key.as_str() {
                            "+" | "=" => (this.zoom_percent + 10).min(160),
                            "-" | "_" => (this.zoom_percent - 10).max(80),
                            _ => 100,
                        };
                        if next != this.zoom_percent {
                            this.zoom_percent = next;
                            this.transcript.remeasure();
                        }
                    }
                    "c" if this.transcript_focus.is_focused(window) => {
                        this.copy_transcript_selection(cx)
                    }
                    _ => return,
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .when(cfg!(windows), |view| {
                view.child(self.window_bar(window, cx, colors))
            })
            .child(self.window_body(window, cx, colors))
            .child(self.status_bar(cx, colors))
            .children(self.workspace_overlay(window, cx, colors))
            .children(self.diagram.iter().cloned())
    }
}
