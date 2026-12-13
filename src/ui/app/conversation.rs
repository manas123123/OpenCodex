use crate::ui::design::ui_size;

use super::{AppPreview, markdown};
use crate::{
    codex::{ActivityKind, ActivityState, HistoryTurn, Message, Role, TurnStatus, append_activity},
    ui::{
        chat_shell,
        components::{button, on_activate},
        design::Colors,
    },
};
use gpui::{
    ClipboardItem, Context, Div, FollowMode, ListAlignment, ListOffset, ListState, MouseButton,
    Stateful, div, list, prelude::*, rgb,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum DisplayRole {
    Message(Role),
    Work { duration_ms: Option<u64> },
    Interrupted,
}

pub(super) struct DisplayMessage {
    role: DisplayRole,
    pub item_id: Option<String>,
    pub text: String,
    pub streaming: bool,
    work_expanded: bool,
}

impl DisplayMessage {
    pub(super) fn streaming(item_id: String, text: String) -> Self {
        let mut message = Self::from(Message {
            role: Role::Progress,
            text,
        });
        message.item_id = Some(item_id);
        message.streaming = true;
        message
    }

    pub(super) fn is_user(&self) -> bool {
        self.role == DisplayRole::Message(Role::User)
    }

    pub(super) fn inherit_activity_expansion(&mut self, previous: &Self) {
        if matches!((self.role, previous.role),
            (DisplayRole::Message(Role::Activity(current, _)), DisplayRole::Message(Role::Activity(old, _))) if current == old)
        {
            self.work_expanded = previous.work_expanded;
            if previous.text.starts_with(&self.text) {
                self.text.clone_from(&previous.text);
            }
        }
    }

    fn summarized_activity(&self) -> Option<ActivityKind> {
        match self.role {
            DisplayRole::Message(Role::Activity(
                kind @ (ActivityKind::Command | ActivityKind::Reasoning),
                ActivityState::Completed,
            )) => Some(kind),
            _ => None,
        }
    }

    fn belongs_in_work(&self) -> bool {
        self.role == DisplayRole::Message(Role::Progress) || self.summarized_activity().is_some()
    }

    fn new(role: DisplayRole, text: String) -> Self {
        Self {
            role,
            text,
            item_id: None,
            streaming: false,
            work_expanded: false,
        }
    }
}

impl From<Message> for DisplayMessage {
    fn from(message: Message) -> Self {
        Self::new(DisplayRole::Message(message.role), message.text)
    }
}

pub(super) fn history_messages(turns: Vec<HistoryTurn>) -> Vec<DisplayMessage> {
    let mut transcript = Vec::new();
    for turn in turns {
        let messages = turn.messages.into_iter().map(DisplayMessage::from);
        if let Some(status) = turn.status.filter(TurnStatus::is_terminal) {
            transcript.extend(summarize_work(
                messages,
                turn.duration_ms,
                status == TurnStatus::Interrupted,
            ));
        } else {
            transcript.extend(messages);
        }
    }
    transcript
}

fn summarize_work(
    messages: impl IntoIterator<Item = DisplayMessage>,
    duration_ms: Option<u64>,
    interrupted: bool,
) -> Vec<DisplayMessage> {
    let mut result: Vec<DisplayMessage> = Vec::new();
    for message in messages {
        if message.streaming {
            // A stopped stream may never receive the item that identifies its final phase.
            result.push(DisplayMessage::new(
                DisplayRole::Message(Role::Agent),
                message.text,
            ));
        } else if message.belongs_in_work() {
            let text = if let Some(kind) = message.summarized_activity() {
                let mut details = format!("**{}**", kind.label());
                if !message.text.is_empty() {
                    details.push_str("\n\n");
                    for line in message.text.lines() {
                        details.push_str("    ");
                        details.push_str(line);
                        details.push('\n');
                    }
                }
                details
            } else {
                message.text
            };
            if let Some(last) = result
                .last_mut()
                .filter(|m| matches!(m.role, DisplayRole::Work { .. }))
            {
                last.text.push_str("\n\n");
                last.text.push_str(&text);
            } else {
                result.push(DisplayMessage::new(DisplayRole::Work { duration_ms }, text));
            }
        } else {
            result.push(DisplayMessage::new(message.role, message.text));
        }
    }
    if interrupted {
        result.push(DisplayMessage::new(
            DisplayRole::Interrupted,
            "Turn interrupted".into(),
        ));
    }
    result
}

impl AppPreview {
    pub(super) fn approval_file_details(&self, item_id: &str) -> Option<&str> {
        self.messages
            .iter()
            .rev()
            .find(|message| {
                message.item_id.as_deref() == Some(item_id)
                    && matches!(
                        message.role,
                        DisplayRole::Message(Role::Activity(ActivityKind::FileChange, _))
                    )
                    && !message.text.is_empty()
                    && !message.text.ends_with("… output preview limit reached")
            })
            .map(|message| message.text.as_str())
    }

    pub(super) fn append_activity_output(&mut self, item_id: &str, text: &str) {
        if let Some((index, item)) =
            self.messages
                .iter_mut()
                .enumerate()
                .rev()
                .find(|(_, message)| {
                    message.item_id.as_deref() == Some(item_id)
                        && matches!(message.role, DisplayRole::Message(Role::Activity(_, _)))
                })
        {
            append_activity(&mut item.text, text);
            if item.work_expanded {
                self.transcript.remeasure_items(index..index + 1);
            }
        }
    }

    pub(super) fn finish_activity(&mut self, status: &TurnStatus) {
        let state = match status {
            TurnStatus::Completed => ActivityState::Completed,
            TurnStatus::Interrupted => ActivityState::Interrupted,
            _ => ActivityState::Failed,
        };
        for (index, message) in self.messages.iter_mut().enumerate() {
            if message.item_id.is_some()
                && let DisplayRole::Message(Role::Activity(kind, ActivityState::Running)) =
                    message.role
            {
                message.role = DisplayRole::Message(Role::Activity(kind, state));
                self.transcript.remeasure_items(index..index + 1);
            }
        }
    }

    pub(super) fn transcript_state(cx: &Context<Self>) -> ListState {
        let state = ListState::new(0, ListAlignment::Bottom, gpui::px(240.));
        let view = cx.weak_entity();
        state.set_scroll_handler(move |_, _, cx| {
            let view = view.clone();
            // GPUI holds a mutable list borrow while invoking the handler.
            cx.defer(move |cx| {
                let _ = view.update(cx, |this, cx| {
                    this.navigation.cancel_jump();
                    this.load_older_at_top(cx);
                    cx.notify();
                });
            });
        });
        state.set_follow_mode(FollowMode::Tail);
        state
    }

    pub(super) fn conversation(&self, cx: &mut Context<Self>, colors: Colors) -> Stateful<Div> {
        let view = cx.weak_entity();
        div()
            .id("transcript")
            .role(gpui::Role::Document)
            .aria_label("Conversation")
            .relative()
            .flex_1()
            .min_h(ui_size(0.))
            .track_focus(&self.transcript_focus)
            .tab_stop(true)
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                if this.diagram.is_some()
                    || !this.transcript_focus.is_focused(window)
                    || event.keystroke.modifiers.modified()
                {
                    return;
                }
                let viewport = this.transcript.viewport_bounds().size.height;
                match event.keystroke.key.as_str() {
                    "home" => this.transcript.scroll_to(ListOffset {
                        item_ix: 0,
                        offset_in_item: gpui::px(0.),
                    }),
                    "end" => this.transcript.set_follow_mode(FollowMode::Tail),
                    "pageup" => this.transcript.scroll_by(-viewport),
                    "pagedown" => this.transcript.scroll_by(viewport),
                    "up" => this.transcript.scroll_by(-gpui::px(40.)),
                    "down" => this.transcript.scroll_by(gpui::px(40.)),
                    _ => return,
                }
                this.navigation.cancel_jump();
                this.load_older_at_top(cx);
                cx.stop_propagation();
                cx.notify();
            }))
            .on_mouse_move(cx.listener(|this, event, _, cx| this.drag_scrollbar(event, cx)))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.selection.finish();
                    this.finish_scrollbar(cx);
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.selection.finish();
                    this.finish_scrollbar(cx);
                }),
            )
            .when(self.messages.is_empty(), |panel| {
                let notice = if self.loading {
                    "Loading conversation…"
                } else if self.history_failed {
                    "Could not load this conversation"
                } else {
                    "Start a conversation"
                };
                panel.child(
                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(rgb(colors.secondary_text))
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .id("conversation-empty-state")
                                .role(gpui::Role::Status)
                                .aria_label(notice)
                                .child(notice),
                        )
                        .when(self.history_failed && self.connected, |state| {
                            state.child(on_activate(
                                button("retry-chat-history", "Retry loading chat", colors, false),
                                cx.listener(|this, _, window, cx| {
                                    this.select_chat(this.selected_thread.clone(), window, cx);
                                }),
                            ))
                        }),
                )
            })
            .when(!self.messages.is_empty(), |panel| {
                panel.child(
                    list(self.transcript.clone(), move |index, _, cx| {
                        let Some(view) = view.upgrade() else {
                            return div().into_any_element();
                        };
                        let this = view.read(cx);
                        let Some(message) = this.messages.get(index) else {
                            return div().into_any_element();
                        };
                        if message.summarized_activity().is_some() {
                            return div().into_any_element();
                        }
                        div()
                            .id(("transcript-row", index))
                            .w_full()
                            .font_weight(gpui::FontWeight::NORMAL)
                            .px_7()
                            .py(ui_size(if this.preferences.compact { 5. } else { 9.5 }))
                            .child(chat_shell::column().child(this.message_view(
                                index,
                                message,
                                view.downgrade(),
                                colors,
                            )))
                            .into_any_element()
                    })
                    .size_full()
                    .py_5(),
                )
            })
            .when(self.loading_older, |panel| {
                panel.child(
                    div()
                        .absolute()
                        .top_1()
                        .w_full()
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .px_3()
                                .py_1()
                                .rounded_full()
                                .bg(rgb(colors.raised))
                                .text_size(ui_size(11.))
                                .child("Loading older messages…"),
                        ),
                )
            })
            .when(
                !self.transcript.is_following_tail()
                    && self.transcript.max_offset_for_scrollbar().y
                        + self.transcript.scroll_px_offset_for_scrollbar().y
                        > gpui::px(2.),
                |panel| {
                    panel.child(
                        div()
                            .absolute()
                            .bottom_2()
                            .w_full()
                            .flex()
                            .justify_center()
                            .child(on_activate(
                                button("scroll-bottom", "↓", colors, false)
                                    .aria_label("Jump to latest")
                                    .size(ui_size(34.))
                                    .px_0()
                                    .rounded_full(),
                                cx.listener(|this, _, window, cx| {
                                    this.jump_to_latest(window, cx);
                                }),
                            )),
                    )
                },
            )
            .when(!self.messages.is_empty(), |panel| {
                panel
                    .child(self.turn_map(colors, cx))
                    .child(self.transcript_scrollbar(colors, cx))
            })
    }

    fn load_older_at_top(&mut self, cx: &mut Context<Self>) {
        let top = self.transcript.logical_scroll_top();
        if top.item_ix == 0
            && top.offset_in_item <= gpui::px(2.)
            && !self.transcript.is_following_tail()
        {
            self.load_older(cx);
        }
    }

    pub(super) fn load_older(&mut self, cx: &mut Context<Self>) {
        if self.loading_older {
            return;
        }
        let (Some(thread_id), Some(cursor)) =
            (self.selected_thread.clone(), self.older_cursor.clone())
        else {
            return;
        };
        match self.client.load_older(thread_id, cursor) {
            Ok(()) => self.loading_older = true,
            Err(error) => self.status = error,
        }
        cx.notify();
    }

    pub(super) fn copy_transcript_selection(&self, cx: &mut gpui::App) {
        let Some(indices) = self.selection.messages() else {
            return;
        };
        let text = indices
            .filter_map(|index| {
                let message = self.messages.get(index)?;
                if matches!(
                    message.role,
                    DisplayRole::Work { .. } | DisplayRole::Message(Role::Activity(_, _))
                ) && !message.work_expanded
                {
                    return None;
                }
                if matches!(message.role, DisplayRole::Message(Role::Activity(_, _))) {
                    let block = markdown::literal(&message.text);
                    let text = markdown::selected_text(&[block], index, &self.selection);
                    return (!text.is_empty()).then_some(text);
                }
                let blocks =
                    self.formatted
                        .get(index, &message.text, message.is_user(), message.streaming);
                let selected = markdown::selected_text(&blocks, index, &self.selection);
                (!selected.is_empty()).then_some(selected)
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        if !text.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    pub(super) fn summarize_finished_turn(&mut self, duration_ms: Option<u64>, interrupted: bool) {
        let Some(user) = self.messages.iter().rposition(DisplayMessage::is_user) else {
            return;
        };
        let start = user + 1;
        let end = self.messages.len();
        if !interrupted
            && !self.messages[start..]
                .iter()
                .any(DisplayMessage::belongs_in_work)
        {
            return;
        }
        let summarized = summarize_work(self.messages.drain(start..), duration_ms, interrupted);
        self.messages.extend(summarized);
        self.formatted.clear();
        self.selection.clear();
        self.transcript
            .splice(start..end, self.messages.len() - start);
    }

    fn message_view(
        &self,
        index: usize,
        message: &DisplayMessage,
        view: gpui::WeakEntity<Self>,
        colors: Colors,
    ) -> Div {
        let render = || {
            let blocks =
                self.formatted
                    .get(index, &message.text, message.is_user(), message.streaming);
            div()
                .child(markdown::render(
                    &blocks,
                    colors,
                    index,
                    self.preferences.chat_size,
                    &self.selection,
                    &self.transcript_focus,
                    view.clone(),
                ))
                .when(message.text.len() > markdown::MAX_PREVIEW_BYTES, |block| {
                    let owner = view.clone();
                    block.child(
                        div()
                            .id(("copy-long-message", index))
                            .mt_2()
                            .text_size(ui_size(12.))
                            .text_color(rgb(colors.secondary_text))
                            .cursor_pointer()
                            .hover(move |style| style.text_color(rgb(colors.text)))
                            .child(if message.streaming {
                                "Copy received text"
                            } else {
                                "Copy full text"
                            })
                            .on_click(move |_, _, cx| {
                                let _ = owner.update(cx, |this, cx| {
                                    if let Some(message) = this.messages.get(index) {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            message.text.clone(),
                                        ));
                                    }
                                });
                            }),
                    )
                })
        };
        match message.role {
            DisplayRole::Message(Role::User) => chat_shell::user_bubble(colors).child(render()),
            DisplayRole::Message(Role::Activity(kind, state)) => {
                let title = format!("{} · {}", kind.label(), state.label());
                div()
                    .p_2()
                    .rounded_md()
                    .bg(rgb(colors.raised))
                    .child(on_activate(
                        button(("activity-details", index), "", colors, false)
                            .aria_label(title.clone())
                            .aria_description(if message.work_expanded {
                                "Details open"
                            } else {
                                "Show details"
                            })
                            .child(title),
                        {
                            let owner = view.clone();
                            move |_, _, cx| {
                                let _ = owner.update(cx, |this, cx| {
                                    if let Some(message) = this.messages.get_mut(index) {
                                        message.work_expanded = !message.work_expanded;
                                        this.selection.clear();
                                        this.transcript.remeasure_items(index..index + 1);
                                        cx.notify();
                                    }
                                });
                            }
                        },
                    ))
                    .when(message.work_expanded && !message.text.is_empty(), |card| {
                        card.child(markdown::render(
                            &[markdown::literal(&message.text)],
                            colors,
                            index,
                            self.preferences.chat_size,
                            &self.selection,
                            &self.transcript_focus,
                            view,
                        ))
                    })
            }
            DisplayRole::Message(_) => div().w_full().min_w_0().child(render()),
            DisplayRole::Interrupted => div().child(
                div()
                    .id("interrupted")
                    .role(gpui::Role::Label)
                    .aria_value(message.text.clone())
                    .text_size(ui_size(12.))
                    .text_color(rgb(colors.secondary_text))
                    .py_2()
                    .border_t_1()
                    .border_color(rgb(colors.border))
                    .child(message.text.clone()),
            ),
            DisplayRole::Work { duration_ms } => {
                let toggle_view = view.clone();
                let label = match duration_ms.map(|ms| ms / 1_000) {
                    Some(seconds) if seconds >= 60 => {
                        format!("Worked for {}m {}s", seconds / 60, seconds % 60)
                    }
                    Some(seconds) => format!("Worked for {seconds}s"),
                    None => "Work details".into(),
                };
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(on_activate(
                        div()
                            .id(("work-details", index))
                            .role(gpui::Role::Button)
                            .aria_label(label.clone())
                            .aria_expanded(message.work_expanded)
                            .focusable()
                            .tab_stop(true)
                            .focus_visible(move |style| style.text_color(rgb(colors.focus)))
                            .text_size(ui_size(13.))
                            .text_color(rgb(colors.secondary_text))
                            .cursor_pointer()
                            .child(format!(
                                "{label} {}",
                                if message.work_expanded { "⌄" } else { "›" }
                            )),
                        move |_, _, cx| {
                            let _ = toggle_view.update(cx, |this, cx| {
                                if let Some(message) = this.messages.get_mut(index) {
                                    message.work_expanded = !message.work_expanded;
                                    this.selection.clear();
                                    this.transcript.remeasure_items(index..index + 1);
                                    cx.notify();
                                }
                            });
                        },
                    ))
                    .when(message.work_expanded, |view| view.child(render()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{ListAlignment, ListOffset, ListState, px};

    #[gpui::test]
    fn keyboard_history_requests_older_pages_retries_and_keeps_the_anchor(
        cx: &mut gpui::TestAppContext,
    ) {
        use crate::codex::{Client, Event};
        let (client, request) = Client::capture_history_requests();
        let window = cx.open_window(gpui::size(px(900.), px(420.)), |window, cx| {
            let mut app = AppPreview::with_client(window, client, cx);
            app.selected_thread = Some("fixture".into());
            window.focus(&app.transcript_focus, cx);
            app
        });
        let deliver = |cx: &mut gpui::TestAppContext, from, to, cursor: Option<&str>, prepend| {
            window
                .update(cx, |app, window, cx| {
                    let turns = (from..to)
                        .map(|number| HistoryTurn {
                            messages: vec![Message {
                                role: Role::User,
                                text: format!("Prompt {number}"),
                            }],
                            status: Some(TurnStatus::Completed),
                            duration_ms: None,
                        })
                        .collect();
                    app.on_event(
                        Event::History {
                            thread_id: "fixture".into(),
                            turns,
                            older_cursor: cursor.map(str::to_owned),
                            prepend,
                        },
                        window,
                        cx,
                    );
                })
                .unwrap();
            cx.run_until_parked();
        };
        deliver(cx, 13, 23, Some("page-two"), false);
        cx.simulate_keystrokes(window.into(), "home home");
        assert_eq!(request(), Some(("fixture".into(), "page-two".into())));
        assert_eq!(request(), None);
        window
            .update(cx, |app, window, cx| {
                app.on_event(
                    Event::HistoryFailed {
                        thread_id: "fixture".into(),
                        prepend: true,
                        message: "Fixture timeout".into(),
                    },
                    window,
                    cx,
                );
            })
            .unwrap();
        cx.simulate_keystrokes(window.into(), "home");
        assert_eq!(request(), Some(("fixture".into(), "page-two".into())));

        deliver(cx, 3, 13, Some("page-three"), true);
        window
            .read_with(cx, |app, _| {
                assert_eq!(
                    app.messages[app.transcript.logical_scroll_top().item_ix].text,
                    "Prompt 13"
                );
            })
            .unwrap();
        cx.simulate_keystrokes(window.into(), "home");
        assert_eq!(request(), Some(("fixture".into(), "page-three".into())));
        deliver(cx, 1, 3, None, true);
        cx.simulate_keystrokes(window.into(), "home");
        assert_eq!(request(), None);
        window
            .read_with(cx, |app, _| {
                assert_eq!(app.messages.len(), 22);
                assert_eq!(app.messages[0].text, "Prompt 1");
                assert_eq!(app.messages[21].text, "Prompt 22");
            })
            .unwrap();
        cx.simulate_keystrokes(window.into(), "end ctrl-= ctrl--");
        window
            .read_with(cx, |app, _| {
                assert!(app.transcript.is_following_tail());
                assert_eq!(app.zoom_percent, 100);
            })
            .unwrap();
        cx.simulate_keystrokes(window.into(), "ctrl-=");
        window
            .read_with(cx, |app, _| assert_eq!(app.zoom_percent, 110))
            .unwrap();
        cx.simulate_keystrokes(window.into(), "ctrl-0");
        window
            .read_with(cx, |app, _| assert_eq!(app.zoom_percent, 100))
            .unwrap();
    }

    #[test]
    fn history_keeps_turn_boundaries_and_live_work_uses_the_same_summary() {
        let messages = [
            (Role::Progress, "First update"),
            (Role::Progress, "Second update"),
            (Role::Agent, "Partial answer"),
        ]
        .map(|(role, text)| Message {
            role,
            text: text.into(),
        });
        let history = history_messages(vec![
            HistoryTurn {
                messages: vec![Message {
                    role: Role::Progress,
                    text: "Previous turn".into(),
                }],
                status: Some(TurnStatus::Completed),
                duration_ms: None,
            },
            HistoryTurn {
                messages: messages.to_vec(),
                status: Some(TurnStatus::Interrupted),
                duration_ms: Some(4_200),
            },
            HistoryTurn {
                messages: vec![Message {
                    role: Role::Progress,
                    text: "Still running".into(),
                }],
                status: Some(TurnStatus::InProgress),
                duration_ms: None,
            },
        ]);
        let live = summarize_work(
            messages.into_iter().map(DisplayMessage::from),
            Some(4_200),
            true,
        );
        let rows = |entries: &[DisplayMessage]| {
            entries
                .iter()
                .map(|row| (row.role, row.text.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(rows(&history[1..4]), rows(&live));
        assert_eq!(
            rows(&history),
            [
                (
                    DisplayRole::Work { duration_ms: None },
                    "Previous turn".into()
                ),
                (
                    DisplayRole::Work {
                        duration_ms: Some(4_200)
                    },
                    "First update\n\nSecond update".into()
                ),
                (DisplayRole::Message(Role::Agent), "Partial answer".into()),
                (DisplayRole::Interrupted, "Turn interrupted".into()),
                (DisplayRole::Message(Role::Progress), "Still running".into()),
            ]
        );
    }
    #[test]
    fn successful_command_and_reasoning_details_fold_but_failures_stay_visible() {
        let messages = [
            (
                Role::Activity(ActivityKind::Command, ActivityState::Completed),
                "command output",
            ),
            (
                Role::Activity(ActivityKind::Reasoning, ActivityState::Completed),
                "reasoning detail",
            ),
            (
                Role::Activity(ActivityKind::Command, ActivityState::Failed),
                "failure",
            ),
            (Role::Agent, "answer"),
        ]
        .map(|(role, text)| Message {
            role,
            text: text.into(),
        });
        let rows = history_messages(vec![HistoryTurn {
            messages: messages.to_vec(),
            status: Some(TurnStatus::Completed),
            duration_ms: Some(1_200),
        }]);
        assert_eq!(rows.len(), 3);
        assert_eq!(
            rows[0].role,
            DisplayRole::Work {
                duration_ms: Some(1_200)
            }
        );
        assert!(rows[0].text.contains("    command output"));
        assert!(rows[0].text.contains("    reasoning detail"));
        assert_eq!(
            rows[1].role,
            DisplayRole::Message(Role::Activity(ActivityKind::Command, ActivityState::Failed))
        );
        assert_eq!(rows[2].text, "answer");
    }

    #[test]
    fn an_interrupted_stream_keeps_unfinalized_text_in_the_transcript() {
        let rows = summarize_work(
            [DisplayMessage::streaming(
                "item".into(),
                "Partial reply".into(),
            )],
            None,
            true,
        );
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].role, DisplayRole::Message(Role::Agent));
        assert_eq!(rows[0].text, "Partial reply");
        assert!(!rows[0].streaming);
        assert_eq!(rows[1].role, DisplayRole::Interrupted);
    }

    #[test]
    fn prepending_keeps_the_same_visible_message_and_offset() {
        let list = ListState::new(8, ListAlignment::Bottom, px(240.));
        list.scroll_to(ListOffset {
            item_ix: 2,
            offset_in_item: px(9.),
        });
        list.splice(0..0, 4);
        let anchor = list.logical_scroll_top();
        assert_eq!((anchor.item_ix, anchor.offset_in_item), (6, px(9.)));
    }
}
