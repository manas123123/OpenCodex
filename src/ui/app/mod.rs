//! Native presentation for the first live, read-only Codex conversation slice.

mod composer;
mod conversation;
mod diagram;
mod markdown;
mod navigation;
mod selection;
mod sidebar;
mod turn;

use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*, rgb};

use super::chat_shell;
use super::composer_input::ComposerInput;
use super::design::{BASE_REM, Colors, DARK, LIGHT};
use crate::codex::{Client, Event, Message, Role, ThreadSummary, append_display_delta};

struct DisplayMessage {
    role: Role,
    item_id: Option<String>,
    text: String,
    streaming: bool,
    work_expanded: bool,
}

impl From<Message> for DisplayMessage {
    fn from(message: Message) -> Self {
        Self {
            role: message.role,
            item_id: None,
            text: message.text,
            streaming: false,
            work_expanded: false,
        }
    }
}

pub(crate) struct AppPreview {
    dark: bool,
    zoom_percent: u16,
    transcript: gpui::ListState,
    navigation: navigation::Navigation,
    formatted: markdown::Cache,
    diagram: Option<Entity<diagram::Viewer>>,
    selection: selection::Selection,
    transcript_focus: gpui::FocusHandle,
    client: Client,
    connected: bool,
    blocked: bool,
    loading: bool,
    history_failed: bool,
    chat_drafts: std::collections::HashMap<Option<String>, String>,
    loading_older: bool,
    turn: turn::Turn,
    model_picker: composer::ModelPicker,
    threads: Vec<ThreadSummary>,
    selected_thread: Option<String>,
    messages: Vec<DisplayMessage>,
    older_cursor: Option<String>,
    status: String,
    draft: Entity<ComposerInput>,
}

impl AppPreview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let client = Client::launch();
        let events = client.events.clone();
        cx.spawn(async move |this, cx| {
            while let Ok(event) = events.recv().await {
                if this
                    .update(cx, |this, cx| this.on_event(event, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        Self {
            dark: true,
            zoom_percent: 100,
            transcript: Self::transcript_state(cx),
            navigation: Default::default(),
            formatted: Default::default(),
            diagram: None,
            selection: selection::Selection::default(),
            transcript_focus: cx.focus_handle(),
            client,
            connected: false,
            blocked: false,
            loading: false,
            history_failed: false,
            chat_drafts: Default::default(),
            loading_older: false,
            turn: Default::default(),
            model_picker: Default::default(),
            threads: Vec::new(),
            selected_thread: None,
            messages: Vec::new(),
            older_cursor: None,
            status: "Connecting to Codexâ€¦".into(),
            draft: cx.new(|cx| ComposerInput::new(DARK, cx)),
        }
    }

    fn colors(&self) -> Colors {
        if self.dark { DARK } else { LIGHT }
    }

    fn on_event(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::Connected => {
                if let Err(error) = self.client.models() {
                    self.model_picker.catalog = Some(Err(error));
                }
                self.status = "Loading chatsâ€¦".into();
            }
            Event::Threads(threads) => {
                let first_list = !self.connected;
                self.threads = threads;
                self.connected = true;
                if first_list {
                    self.status = if self.threads.len() == 50 {
                        "Showing 50 recent chats Â· read-only turns".into()
                    } else {
                        "Connected Â· read-only turns".into()
                    };
                }
            }
            Event::Models(models) => self.model_picker.catalog = Some(models),
            Event::WorkspaceSettings(settings) => self.model_picker.workspace = Some(settings),
            Event::TurnSettings {
                thread_id,
                settings,
            } => {
                self.model_picker.resolved.insert(thread_id, settings);
            }
            Event::Messages {
                thread_id,
                messages,
                older_cursor,
                prepend,
            } if self.selected_thread.as_deref() == Some(&thread_id) => {
                self.selection.clear();
                self.formatted.clear();
                let messages = messages.into_iter().map(DisplayMessage::from);
                if prepend {
                    let count = messages.len();
                    self.messages.splice(0..0, messages);
                    self.transcript.splice(0..0, count);
                    self.loading_older = false;
                } else {
                    self.messages = messages.collect();
                    self.loading = false;
                    self.transcript.reset(self.messages.len());
                    self.transcript.set_follow_mode(gpui::FollowMode::Tail);
                }
                self.rebuild_prompt_index();
                self.older_cursor = older_cursor;
                self.status = "Connected Â· read-only turns".into();
            }
            Event::Messages { .. } => {}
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
            Event::ThreadCreated(thread) => {
                self.selected_thread = Some(thread.id.clone());
                self.threads.retain(|existing| existing.id != thread.id);
                self.threads.insert(0, thread);
                self.threads.truncate(50);
            }
            Event::TurnStarted { thread_id, turn_id }
                if self.selected_thread.as_deref() == Some(&thread_id) =>
            {
                if self.turn.started(turn_id) {
                    if self.turn.is_stopping() {
                        self.interrupt_active();
                    } else {
                        self.status = "Codex is responding…".into();
                    }
                }
            }
            Event::TurnStarted { .. } => {}
            Event::Delta {
                item_id,
                thread_id,
                turn_id,
                text,
            } if self.selected_thread.as_deref() == Some(&thread_id)
                && self.turn.is_busy()
                && self.turn.id() == Some(&turn_id) =>
            {
                if let Some(last) = self
                    .messages
                    .last_mut()
                    .filter(|m| m.item_id.as_ref() == Some(&item_id))
                {
                    append_display_delta(&mut last.text, &text);
                    let len = self.messages.len();
                    self.transcript.remeasure_items(len - 1..len);
                } else {
                    let message = DisplayMessage {
                        role: Role::Progress,
                        item_id: Some(item_id),
                        streaming: true,
                        work_expanded: false,
                        text,
                    };
                    self.push_message(message);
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
                self.status = if status == "completed" {
                    "Connected Â· read-only turns".into()
                } else {
                    format!("Turn {status}")
                };
                if status == "completed"
                    && self.messages.last().is_some_and(|m| m.role == Role::User)
                {
                    self.status = "Turn completed without a text reply".into();
                }
                self.summarize_finished_turn(duration_ms, status == "interrupted");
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
            Event::Error(error) => {
                self.blocked = true;
                self.turn.fail();
                self.loading = false;
                self.loading_older = false;
                self.status = error;
            }
            Event::Disconnected(error) => {
                self.connected = false;
                self.blocked = true;
                self.turn.fail();
                self.loading = false;
                self.loading_older = false;
                self.status = error;
            }
        }
        cx.notify();
    }

    fn push_message(&mut self, message: DisplayMessage) {
        let index = self.messages.len();
        let user = message.role == Role::User;
        self.messages.push(message);
        if user {
            self.record_prompt(index);
        }
        self.transcript.splice(index..index, 1);
    }

    fn send_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_send() {
            return;
        }
        let text = self.draft.read(cx).text.trim().to_owned();
        if text.is_empty() {
            return;
        }
        let settings = self.model_picker.choice.clone();
        if let Err(error) = self
            .client
            .send(self.selected_thread.clone(), text.clone(), settings)
        {
            self.status = error;
            cx.notify();
            return;
        }
        self.push_message(DisplayMessage::from(Message {
            role: Role::User,
            text,
        }));
        self.navigation.cancel_jump();
        self.transcript.set_follow_mode(gpui::FollowMode::Tail);
        self.draft.update(cx, |input, cx| input.clear(window, cx));
        self.model_picker.open = false;
        self.turn.begin();
        self.status = "Starting turnâ€¦".into();
        cx.notify();
    }
}

impl Render for AppPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
            .font_family("Inter")
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                if this.diagram.is_some() {
                    if event.keystroke.key == "escape" {
                        this.diagram = None;
                        cx.notify();
                    }
                    cx.stop_propagation();
                    return;
                }
                if event.keystroke.key == "escape" && this.model_picker.open {
                    this.model_picker.open = false;
                    cx.stop_propagation();
                    cx.notify();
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
                view.child(super::titlebar::bar(window, colors))
            })
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h(gpui::px(0.))
                    .child(self.sidebar(cx, colors))
                    .child(
                        chat_shell::panel(colors)
                            .child(self.top_bar(colors))
                            .child(self.conversation(cx, colors))
                            .child(self.composer(cx, colors)),
                    ),
            )
            .children(self.diagram.iter().cloned())
    }
}
