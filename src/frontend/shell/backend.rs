//! Backend port isolating live `codex app-server` calls from isolated preview mode.

use std::collections::{HashMap, HashSet};

use gpui::{Context, ListOffset};

use crate::{
    codex::{
        ActivityKind, ActivityState, Client, Event, HistoryTurn, Library, Model, Role, TurnStatus,
    },
    frontend::{
        composer::model::ModelCatalogEntry,
        transcript::model::{
            DividerTone, EntryStatus, FileOp, ThreadTranscript, TranscriptItem, WorkEntry,
            WorkEntryKind,
        },
    },
};

use super::AppShell;

pub(in crate::frontend::shell) enum BackendPort {
    /// Production live connection to the official `codex app-server`.
    Live(Client),
    /// Strictly isolated in-memory preview (zero child process, zero disk writes).
    Preview,
}

impl BackendPort {
    pub(super) fn is_preview(&self) -> bool {
        matches!(self, Self::Preview)
    }

    pub(super) fn should_persist_prefs(&self) -> bool {
        matches!(self, Self::Live(_))
    }
}

/// Live-session coordination state tracked alongside `BackendPort::Live`.
#[derive(Default)]
pub(in crate::frontend::shell) struct LiveSessionState {
    pub loaded_threads: HashSet<String>,
    pub older_cursors: HashMap<String, String>,
    #[allow(dead_code)] // Populated in M9.2 (live streaming/interrupt)
    pub active_turns: HashMap<String, String>,
    #[allow(dead_code)] // Populated in M9.3 (live sandboxed terminal)
    pub terminal_generation: u64,
}

/// Maps App Server `HistoryTurn` records into frontend `TranscriptItem` rows.
pub(super) fn history_turns_to_items(
    thread_id: &str,
    turns: Vec<HistoryTurn>,
    id_prefix: &str,
) -> Vec<TranscriptItem> {
    let mut items = Vec::new();
    for (turn_idx, turn) in turns.into_iter().enumerate() {
        for (msg_idx, msg) in turn.messages.into_iter().enumerate() {
            let item_id = format!("{thread_id}:{id_prefix}:t{turn_idx}:m{msg_idx}");
            match msg.role {
                Role::User => items.push(TranscriptItem::UserMessage {
                    id: item_id,
                    text: msg.text,
                    timestamp: None,
                    attachments: Vec::new(),
                }),
                Role::Agent => items.push(TranscriptItem::AssistantMessage {
                    id: item_id,
                    text: msg.text,
                    timestamp: None,
                    streaming: false,
                    interrupted: turn.status == Some(TurnStatus::Interrupted),
                }),
                Role::Progress => items.push(TranscriptItem::SystemDivider {
                    id: item_id,
                    label: msg.text,
                    detail: None,
                    tone: DividerTone::Neutral,
                }),
                Role::Activity(kind, state) => {
                    let status = map_activity_state(state);
                    let entry = WorkEntry {
                        id: item_id,
                        status,
                        duration_ms: turn.duration_ms,
                        kind: map_activity_kind(kind, msg.text),
                    };
                    items.push(TranscriptItem::ActivityCard { entry });
                }
            }
        }
    }
    items
}

fn map_activity_state(state: ActivityState) -> EntryStatus {
    match state {
        ActivityState::Running => EntryStatus::Running,
        ActivityState::Completed => EntryStatus::Completed,
        ActivityState::Failed => EntryStatus::Failed,
        ActivityState::Declined => EntryStatus::Declined,
        ActivityState::Interrupted => EntryStatus::Interrupted,
    }
}

fn map_activity_kind(kind: ActivityKind, text: String) -> WorkEntryKind {
    match kind {
        ActivityKind::Command => {
            let first = text.lines().next().unwrap_or("Command").to_owned();
            WorkEntryKind::Command {
                command: first,
                cwd: None,
                exit_code: None,
                output: text,
            }
        }
        ActivityKind::FileChange => WorkEntryKind::FileChange {
            path: "File changes".into(),
            op: FileOp::Updated,
            diff: text,
        },
        ActivityKind::Diff => WorkEntryKind::FileChange {
            path: "Turn diff".into(),
            op: FileOp::Updated,
            diff: text,
        },
        ActivityKind::Reasoning => WorkEntryKind::Reasoning { summary: text },
        ActivityKind::Search => WorkEntryKind::WebSearch {
            query: text.lines().next().unwrap_or("Search").to_owned(),
            detail: text,
        },
        ActivityKind::Review => WorkEntryKind::Review {
            target: "Review".into(),
            findings: text,
        },
        ActivityKind::Tool | ActivityKind::Subagent => WorkEntryKind::ToolCall {
            server: None,
            tool: kind.label().into(),
            summary: text.lines().next().unwrap_or(kind.label()).to_owned(),
            detail: text,
        },
    }
}

/// Converts authoritative `codex::Model` entries into composer catalog items.
pub(super) fn codex_models_to_entries(models: Vec<Model>) -> Vec<ModelCatalogEntry> {
    models
        .into_iter()
        .map(|m| ModelCatalogEntry {
            short_name: m.name.clone(),
            description: format!("{} · default effort: {}", m.id, m.default_effort),
            badge: m.is_default.then(|| "Default".into()),
            id: m.id,
            name: m.name,
            efforts: m.efforts,
            default_effort: m.default_effort,
            is_default: m.is_default,
        })
        .collect()
}

impl AppShell {
    pub(super) fn on_event(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::Connected => {
                self.state.apply_event(Event::Connected);
                if let BackendPort::Live(client) = &self.backend {
                    let cwd = self
                        .state
                        .active_project_path()
                        .map(ToOwned::to_owned)
                        .unwrap_or_default();
                    let _ = client.models();
                    let _ = client.usage();
                    let _ = client.read_workspace(self.state.active_project.clone());
                    let _ = client.library(Library::Account, cwd);
                }
                cx.notify();
            }
            Event::History {
                thread_id,
                turns,
                older_cursor,
                prepend,
            } => {
                let prefix = if prepend { "older" } else { "hist" };
                let items = history_turns_to_items(&thread_id, turns, prefix);
                let has_older = older_cursor.is_some();
                match older_cursor {
                    Some(cursor) => {
                        self.live.older_cursors.insert(thread_id.clone(), cursor);
                    }
                    None => {
                        self.live.older_cursors.remove(&thread_id);
                    }
                }
                self.live.loaded_threads.insert(thread_id.clone());
                let is_active = self.state.selected_thread.as_deref() == Some(thread_id.as_str());
                if prepend {
                    let added = items.len();
                    let prev_top = if is_active {
                        Some(self.transcript_list.logical_scroll_top())
                    } else {
                        None
                    };
                    let transcript = self.state.transcripts.entry(thread_id).or_default();
                    let had_header = transcript.has_older || transcript.loading_older;
                    let mut next = items;
                    next.append(&mut transcript.items);
                    transcript.items = next;
                    transcript.has_older = has_older;
                    transcript.loading_older = false;
                    if let Some(prev) = prev_top {
                        let header_removed = usize::from(had_header && !has_older);
                        if header_removed > 0 {
                            self.transcript_list.splice(0..1, added);
                        } else {
                            self.transcript_list.splice(0..0, added);
                        }
                        let shifted = ListOffset {
                            item_ix: prev
                                .item_ix
                                .saturating_add(added.saturating_sub(header_removed)),
                            offset_in_item: prev.offset_in_item,
                        };
                        self.transcript_list.scroll_to(shifted);
                        self.recompute_thread_find(false);
                        self.rebuild_transcript_prompts();
                    }
                } else {
                    self.state.transcripts.insert(
                        thread_id,
                        ThreadTranscript {
                            items,
                            has_older,
                            loading_older: false,
                        },
                    );
                    if is_active {
                        self.sync_transcript_list();
                    }
                }
                cx.notify();
            }
            Event::HistoryFailed {
                thread_id,
                prepend,
                message,
            } => {
                if prepend && let Some(t) = self.state.transcripts.get_mut(&thread_id) {
                    t.loading_older = false;
                }
                self.state.notice = Some(format!("Could not load thread history: {message}"));
                cx.notify();
            }
            Event::Models(Ok(models)) => {
                if !models.is_empty() {
                    let catalog = codex_models_to_entries(models);
                    let default_id = catalog
                        .iter()
                        .find(|m| m.is_default)
                        .or_else(|| catalog.first())
                        .map(|m| m.id.clone());
                    let current_valid =
                        catalog.iter().any(|m| m.id == self.composer.selected_model);
                    self.composer.catalog = catalog;
                    if !current_valid && let Some(id) = default_id {
                        self.composer.select_model(&id);
                    } else {
                        let active = self.composer.selected_model.clone();
                        self.composer.select_model(&active);
                    }
                }
                cx.notify();
            }
            Event::Models(Err(err)) => {
                self.state.notice = Some(format!("Could not load models: {err}"));
                cx.notify();
            }
            Event::WorkspaceSettings(_cwd, settings) => {
                if let Some(model_id) = settings.model.as_deref() {
                    self.composer.select_model(model_id);
                }
                if let Some(effort) = settings.effort.as_deref() {
                    self.composer.select_effort(effort);
                }
                cx.notify();
            }
            other => {
                let should_save = self.state.apply_event(other);
                if should_save {
                    self.save_prefs(cx);
                } else {
                    cx.notify();
                }
            }
        }
    }

    pub(crate) fn save_prefs(&mut self, cx: &mut Context<Self>) {
        if self.backend.should_persist_prefs()
            && let Err(error) = self.state.prefs.save()
        {
            self.state.notice = Some(format!("Could not save preferences: {error}"));
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codex::Message;

    #[test]
    fn preview_backend_never_persists_production_preferences() {
        let port = BackendPort::Preview;
        assert!(port.is_preview());
        assert!(!port.should_persist_prefs());
    }

    #[test]
    fn history_turns_convert_user_agent_and_activity_messages_in_order() {
        let turns = vec![HistoryTurn {
            messages: vec![
                Message {
                    role: Role::User,
                    text: "Run tests".into(),
                },
                Message {
                    role: Role::Activity(ActivityKind::Command, ActivityState::Completed),
                    text: "cargo test\n0 failed".into(),
                },
                Message {
                    role: Role::Agent,
                    text: "All tests passed.".into(),
                },
            ],
            status: Some(TurnStatus::Completed),
            duration_ms: Some(1200),
        }];
        let items = history_turns_to_items("t1", turns, "hist");
        assert_eq!(items.len(), 3);
        assert!(matches!(
            &items[0],
            TranscriptItem::UserMessage { text, .. } if text == "Run tests"
        ));
        assert!(matches!(
            &items[1],
            TranscriptItem::ActivityCard { entry }
                if entry.status == EntryStatus::Completed
                    && entry.duration_ms == Some(1200)
                    && matches!(entry.kind, WorkEntryKind::Command { .. })
        ));
        assert!(matches!(
            &items[2],
            TranscriptItem::AssistantMessage { text, streaming: false, interrupted: false, .. }
                if text == "All tests passed."
        ));
    }

    #[test]
    fn codex_models_map_to_composer_catalog_preserving_default_and_efforts() {
        let entries = codex_models_to_entries(vec![Model {
            id: "gpt-5.4-codex".into(),
            name: "GPT-5.4 Codex".into(),
            efforts: vec!["low".into(), "medium".into(), "high".into()],
            default_effort: "high".into(),
            is_default: true,
        }]);
        assert_eq!(entries.len(), 1);
        let m = &entries[0];
        assert_eq!(m.id, "gpt-5.4-codex");
        assert_eq!(m.default_effort, "high");
        assert!(m.is_default);
        assert_eq!(m.badge.as_deref(), Some("Default"));
        assert_eq!(m.efforts, vec!["low", "medium", "high"]);
    }
}
