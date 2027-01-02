//! Backend port isolating live `codex app-server` calls from isolated preview mode.

use std::collections::{HashMap, HashSet};

use gpui::{Context, ListOffset};

use crate::{
    codex::{
        ActivityKind, ActivityState, Approval, Client, Event, HistoryTurn, ImageAttachment,
        Library, LibraryAction, LibraryEntry, Model, RateLimit, Role, TokenUsage, TurnStatus,
        append_activity,
    },
    frontend::{
        composer::model::{
            ApprovalKind, ModelCatalogEntry, PendingApprovalRequest, PendingQuestion,
            QuestionOption, QuestionValidation,
        },
        extensions::model::{McpServerEntry, PluginEntry, SkillEntry},
        panels::terminal::{TerminalLine, TerminalLineTone},
        state::ThreadStatus,
        transcript::model::{
            DividerTone, EntryStatus, FileOp, ThreadTranscript, TranscriptItem, WorkEntry,
            WorkEntryKind,
        },
        usage::model::{
            RateLimitGroup, RateWindowDisplay, ThreadTokenSnapshot, format_reset_details,
            format_window_duration, now_epoch_s,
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

/// Tracks an in-flight `turn/start` request so the draft and images stay editable
/// on rejection and the user message is recorded cleanly on acceptance.
#[derive(Clone, Debug)]
pub(in crate::frontend::shell) struct PendingSendDraft {
    pub draft_key: String,
    pub text: String,
    pub attachment_ids: Vec<String>,
    pub attachment_names: Vec<String>,
}

/// Live-session coordination state tracked alongside `BackendPort::Live`.
#[derive(Default)]
pub(in crate::frontend::shell) struct LiveSessionState {
    pub connection_gen: u64,
    pub extensions_loaded: bool,
    pub extensions_fetching: bool,
    pub loaded_threads: HashSet<String>,
    pub older_cursors: HashMap<String, String>,
    pub active_turns: HashMap<String, String>,
    pub terminal_generation: u64,
    pub library_actions: HashMap<String, LibraryAction>,
    pub token_order: Vec<String>,
    pub staged_images: HashMap<String, ImageAttachment>,
    pub pending_send: Option<PendingSendDraft>,
    pub user_msg_seq: u64,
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

/// Converts a server-initiated `codex::Approval` into a composer banner request.
pub(super) fn codex_approval_to_request(approval: Approval) -> PendingApprovalRequest {
    let kind = if !approval.questions.is_empty() {
        if approval.title.to_ascii_lowercase().contains("form") {
            ApprovalKind::McpForm
        } else {
            ApprovalKind::ToolQuestion
        }
    } else if approval.requires_file_details || approval.title.to_ascii_lowercase().contains("file")
    {
        ApprovalKind::FileChange
    } else if approval.title.to_ascii_lowercase().contains("permission") {
        ApprovalKind::Permissions
    } else {
        ApprovalKind::Command
    };
    let questions = approval
        .questions
        .into_iter()
        .enumerate()
        .map(|(idx, q)| PendingQuestion {
            id: format!("q-{idx}"),
            header: format!("Question {}", idx + 1),
            prompt: q.prompt,
            options: q
                .options
                .into_iter()
                .map(|(value, desc)| QuestionOption {
                    label: value.clone(),
                    value,
                    description: (!desc.is_empty()).then_some(desc),
                })
                .collect(),
            multi_select: false,
            free_text: q.free_text,
            optional: q.optional,
            validation: QuestionValidation::Text {
                min_chars: usize::from(!q.optional),
                max_chars: 4096,
            },
        })
        .collect();
    PendingApprovalRequest {
        key: approval.key,
        thread_id: approval.thread_id,
        kind,
        title: approval.title.to_owned(),
        summary: approval
            .detail
            .lines()
            .next()
            .unwrap_or(approval.title)
            .to_owned(),
        detail: approval.detail,
        allow_session_option: false,
        questions,
        answers: HashMap::new(),
        question_index: 0,
        expanded: true,
        responding: false,
        validation_error: None,
    }
}

/// Converts authoritative `codex::RateLimit` groups into display models.
pub(super) fn codex_rate_limits_to_groups(limits: Vec<RateLimit>) -> Vec<RateLimitGroup> {
    let now_s = now_epoch_s();
    limits
        .into_iter()
        .enumerate()
        .map(|(idx, g)| RateLimitGroup {
            name: g.name.unwrap_or_else(|| format!("Limit {}", idx + 1)),
            windows: g
                .windows
                .into_iter()
                .map(|w| RateWindowDisplay {
                    label: format_window_duration(w.duration_minutes),
                    used_percent: w.used_percent,
                    duration_minutes: w.duration_minutes,
                    resets_at: w.resets_at,
                    reset_label: format_reset_details(w.resets_at, now_s),
                })
                .collect(),
        })
        .collect()
}

/// Converts authoritative `codex::TokenUsage` into a frontend snapshot without
/// conflating missing values (`None`) with reported zeroes (`Some(0)`).
pub(super) fn codex_tokens_to_snapshot(u: TokenUsage) -> ThreadTokenSnapshot {
    ThreadTokenSnapshot {
        context_window: u.context_window,
        latest_request: u.latest_request,
        input: u.input,
        cached_input: u.cached_input,
        output: u.output,
        reasoning_output: u.reasoning_output,
        total: u.total,
    }
}

/// Maps `codex::LibraryEntry` items into skill entries plus their authoritative actions.
pub(super) fn codex_skills_from_entries(
    entries: Vec<LibraryEntry>,
) -> (Vec<SkillEntry>, HashMap<String, LibraryAction>) {
    let mut skills = Vec::with_capacity(entries.len());
    let mut actions = HashMap::new();
    for (idx, e) in entries.into_iter().enumerate() {
        let id = format!("skill-{idx}-{}", e.name);
        let enabled = e.status.eq_ignore_ascii_case("enabled");
        let path = match &e.action {
            Some(LibraryAction::Skill { path, .. }) => path.to_string_lossy().into_owned(),
            _ => String::new(),
        };
        if let Some(action) = e.action {
            actions.insert(id.clone(), action);
        }
        skills.push(SkillEntry {
            id,
            name: e.name,
            description: e.description,
            path,
            enabled,
        });
    }
    (skills, actions)
}

/// Maps `codex::LibraryEntry` items into plugin entries plus their authoritative actions.
pub(super) fn codex_plugins_from_entries(
    entries: Vec<LibraryEntry>,
) -> (Vec<PluginEntry>, HashMap<String, LibraryAction>) {
    let mut plugins = Vec::with_capacity(entries.len());
    let mut actions = HashMap::new();
    for (idx, e) in entries.into_iter().enumerate() {
        let id = format!("plugin-{idx}-{}", e.name);
        let enabled = e.status.eq_ignore_ascii_case("enabled");
        let installed = enabled || e.status.eq_ignore_ascii_case("installed");
        let requires_auth = e.status.to_ascii_lowercase().contains("auth");
        if let Some(action) = e.action {
            actions.insert(id.clone(), action);
        }
        plugins.push(PluginEntry {
            id,
            name: e.name,
            marketplace: "Codex".into(),
            description: e.description,
            installed,
            enabled,
            requires_auth,
        });
    }
    (plugins, actions)
}

/// Maps `codex::LibraryEntry` items into MCP server display entries.
pub(super) fn codex_mcp_from_entries(entries: Vec<LibraryEntry>) -> Vec<McpServerEntry> {
    entries
        .into_iter()
        .enumerate()
        .map(|(idx, e)| McpServerEntry {
            id: format!("mcp-{idx}-{}", e.name),
            name: e.name,
            auth_status: e.status,
            description: e.description,
            tools: e.tools,
        })
        .collect()
}

/// Settles any in-progress streaming messages and work groups on backend disconnect.
pub(super) fn settle_streaming_on_disconnect(transcripts: &mut HashMap<String, ThreadTranscript>) {
    for transcript in transcripts.values_mut() {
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
                    for entry in entries {
                        if entry.status == EntryStatus::Running {
                            entry.status = EntryStatus::Interrupted;
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

/// Appends a live streaming delta to the matching `AssistantMessage` or inserts a new one.
pub(super) fn apply_stream_delta(transcript: &mut ThreadTranscript, item_id: String, delta: &str) {
    if let Some(TranscriptItem::AssistantMessage {
        text, streaming, ..
    }) = transcript
        .items
        .iter_mut()
        .find(|item| matches!(item, TranscriptItem::AssistantMessage { id, .. } if id == &item_id))
    {
        text.push_str(delta);
        *streaming = true;
    } else {
        transcript.items.push(TranscriptItem::AssistantMessage {
            id: item_id,
            text: delta.to_owned(),
            timestamp: None,
            streaming: true,
            interrupted: false,
        });
    }
}

/// Upserts a finalized live message or activity item by `item_id`.
pub(super) fn upsert_agent_message(
    transcript: &mut ThreadTranscript,
    item_id: String,
    role: Role,
    text: String,
) {
    let replacement = match role {
        Role::User => TranscriptItem::UserMessage {
            id: item_id.clone(),
            text,
            timestamp: None,
            attachments: Vec::new(),
        },
        Role::Agent => TranscriptItem::AssistantMessage {
            id: item_id.clone(),
            text,
            timestamp: None,
            streaming: false,
            interrupted: false,
        },
        Role::Progress => TranscriptItem::SystemDivider {
            id: item_id.clone(),
            label: text,
            detail: None,
            tone: DividerTone::Neutral,
        },
        Role::Activity(kind, state) => TranscriptItem::ActivityCard {
            entry: WorkEntry {
                id: item_id.clone(),
                status: map_activity_state(state),
                duration_ms: None,
                kind: map_activity_kind(kind, text),
            },
        },
    };
    if let Some(slot) = transcript.items.iter_mut().find(|item| match item {
        TranscriptItem::UserMessage { id, .. }
        | TranscriptItem::AssistantMessage { id, .. }
        | TranscriptItem::SystemDivider { id, .. }
        | TranscriptItem::ActivityCard {
            entry: WorkEntry { id, .. },
        } => id == &item_id,
        _ => false,
    }) {
        *slot = replacement;
    } else {
        transcript.items.push(replacement);
    }
}

impl AppShell {
    pub(crate) fn start_onboarding_login(
        &mut self,
        method: crate::frontend::onboarding::AuthMethod,
        api_key: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if self.onboarding.preview_only {
            self.onboarding.begin_login(method);
            if matches!(method, crate::frontend::onboarding::AuthMethod::DeviceCode) {
                self.onboarding.step =
                    crate::frontend::onboarding::OnboardingStep::AuthInProgress {
                        method,
                        login_id: Some("prev-login".into()),
                        auth_url: None,
                        verification_url: Some("https://auth.openai.com/codex/device".into()),
                        user_code: Some("ABCD-1234".into()),
                    };
            } else if matches!(method, crate::frontend::onboarding::AuthMethod::ChatGpt) {
                self.onboarding.step =
                    crate::frontend::onboarding::OnboardingStep::AuthInProgress {
                        method,
                        login_id: Some("prev-login".into()),
                        auth_url: Some("https://auth.openai.com/authorize".into()),
                        verification_url: None,
                        user_code: None,
                    };
            } else {
                self.onboarding.step = crate::frontend::onboarding::OnboardingStep::Setup {
                    account_label: "API key".into(),
                    plan_label: None,
                    email: None,
                };
            }
            cx.notify();
            return;
        }
        let wire_method = match method {
            crate::frontend::onboarding::AuthMethod::ChatGpt => crate::codex::LoginMethod::ChatGpt,
            crate::frontend::onboarding::AuthMethod::DeviceCode => {
                crate::codex::LoginMethod::DeviceCode
            }
            crate::frontend::onboarding::AuthMethod::ApiKey => {
                crate::codex::LoginMethod::ApiKey(api_key.unwrap_or_default())
            }
        };
        self.onboarding.begin_login(method);
        if let BackendPort::Live(client) = &self.backend
            && let Err(err) = client.start_login(wire_method)
        {
            self.onboarding.on_login_start_failed(err);
        }
        cx.notify();
    }

    pub(crate) fn cancel_onboarding_login(
        &mut self,
        login_id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if let (Some(id), BackendPort::Live(client)) = (login_id, &self.backend) {
            let _ = client.cancel_login(id);
        }
        self.onboarding.on_login_canceled();
        cx.notify();
    }

    pub(crate) fn finish_onboarding(&mut self, cx: &mut Context<Self>) {
        self.onboarding.complete_setup();
        if !self.onboarding.preview_only {
            self.state.prefs.onboarding_completed = true;
            self.save_prefs(cx);
        } else {
            self.preview_scenario = Some(crate::frontend::preview::PreviewScenario::Workspace);
            cx.notify();
        }
    }

    pub(crate) fn sign_out(&mut self, cx: &mut Context<Self>) {
        match &self.backend {
            BackendPort::Live(client) => {
                if let Err(err) = client.logout() {
                    self.state.notice = Some(format!("Could not sign out: {err}"));
                    cx.notify();
                }
            }
            BackendPort::Preview => {
                self.onboarding =
                    crate::frontend::onboarding::OnboardingState::new_onboarding_preview(
                        crate::frontend::onboarding::OnboardingStep::AuthRequired,
                    );
                cx.notify();
            }
        }
    }

    pub(super) fn on_event(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::Connected => {
                self.onboarding.on_connected();
                self.state.apply_event(Event::Connected);
                if let BackendPort::Live(client) = &self.backend {
                    let cwd = self
                        .state
                        .active_project_path()
                        .map(ToOwned::to_owned)
                        .unwrap_or_default();
                    let _ = client.read_account();
                    let _ = client.models();
                    let _ = client.usage();
                    let _ = client.read_workspace(self.state.active_project.clone());
                    let _ = client.library(Library::Account, cwd);
                }
                self.sync_composer_editor_for_active_thread(cx);
                cx.notify();
            }
            Event::AccountStatus(Ok(status)) => {
                if let Some(account) = &status.account {
                    self.usage.account_label = Some(account.display_label().to_owned());
                    self.usage.plan_label = account.plan_type.clone();
                } else {
                    self.usage.account_label = None;
                    self.usage.plan_label = None;
                }
                let completed = self.state.prefs.onboarding_completed;
                self.onboarding.on_account_status(&status, completed);
                self.sync_composer_editor_for_active_thread(cx);
                cx.notify();
            }
            Event::AccountStatus(Err(err)) => {
                self.onboarding.on_account_read_failed(err);
                cx.notify();
            }
            Event::LoginStarted(Ok(info)) => {
                let open_target = info
                    .auth_url
                    .clone()
                    .or_else(|| info.verification_url.clone());
                let completed = self.state.prefs.onboarding_completed;
                let immediate = info.immediate;
                self.onboarding.on_login_started(info, completed);
                if immediate {
                    if let BackendPort::Live(client) = &self.backend {
                        let _ = client.read_account();
                        let _ = client.usage();
                        let _ = client.models();
                    }
                } else if let Some(url) = open_target {
                    crate::frontend::onboarding::open_url_in_browser(&url);
                }
                cx.notify();
            }
            Event::LoginStarted(Err(err)) => {
                self.onboarding.on_login_start_failed(err);
                cx.notify();
            }
            Event::LoginCompleted {
                login_id: _,
                success,
                error,
            } => {
                self.onboarding.on_login_completed(success, error);
                if success && let BackendPort::Live(client) = &self.backend {
                    let _ = client.read_account();
                    let _ = client.list();
                    let _ = client.usage();
                    let _ = client.models();
                }
                cx.notify();
            }
            Event::LoggedOut(Ok(())) => {
                self.usage.account_label = None;
                self.usage.plan_label = None;
                self.onboarding.on_logged_out();
                cx.notify();
            }
            Event::LoggedOut(Err(err)) => {
                self.state.notice = Some(format!("Could not sign out: {err}"));
                cx.notify();
            }
            Event::CommandOutput { generation, output } => {
                if generation == self.live.terminal_generation
                    && let Some(tab) = self.terminal.active_tab_mut()
                {
                    let (tone, text) = match output {
                        Ok(out) => (TerminalLineTone::Stdout, out),
                        Err(err) => (TerminalLineTone::Stderr, err),
                    };
                    for line in text.lines().take(200) {
                        tab.lines.push(TerminalLine {
                            tone,
                            text: line.to_owned(),
                        });
                    }
                    if tab.lines.len() > 1000 {
                        let excess = tab.lines.len() - 1000;
                        tab.lines.drain(0..excess);
                    }
                }
                cx.notify();
            }
            Event::RateLimits(Ok(limits)) => {
                self.usage.rate_limits = codex_rate_limits_to_groups(limits);
                self.usage.last_refreshed = "Updated just now".into();
                cx.notify();
            }
            Event::RateLimits(Err(err)) => {
                self.usage.last_refreshed = "Stale — refresh failed".into();
                self.state.notice = Some(format!("Could not refresh rate limits: {err}"));
                cx.notify();
            }
            Event::AccountTokens(Ok(total)) => {
                self.usage.account_tokens = total;
                cx.notify();
            }
            Event::AccountTokens(Err(_)) => {
                self.usage.last_refreshed = "Stale — account tokens unavailable".into();
                cx.notify();
            }
            Event::ThreadTokens { thread_id, usage } => {
                if !self.live.token_order.iter().any(|id| id == &thread_id) {
                    if self.live.token_order.len() >= 50 {
                        let oldest = self.live.token_order.remove(0);
                        self.usage.per_thread_tokens.remove(&oldest);
                    }
                    self.live.token_order.push(thread_id.clone());
                }
                let snap = codex_tokens_to_snapshot(usage);
                if !self.backend.is_preview() {
                    let (thread_title, proj_key, proj_name) = self
                        .state
                        .threads
                        .iter()
                        .find(|t| t.id == thread_id)
                        .map(|t| {
                            let (pk, pn) = t
                                .cwd
                                .as_deref()
                                .map(|p| {
                                    (
                                        crate::frontend::state::project_key(p),
                                        crate::frontend::state::project_display_name(p),
                                    )
                                })
                                .unwrap_or_else(|| ("__unassigned__".into(), "Other chats".into()));
                            (t.title.clone(), pk, pn)
                        })
                        .unwrap_or_else(|| {
                            (
                                "Untitled thread".into(),
                                "__unassigned__".into(),
                                "Other chats".into(),
                            )
                        });
                    let model_id = self.composer.selected_model.clone();
                    if self.usage.history.record_snapshot(
                        now_epoch_s(),
                        &thread_id,
                        &thread_title,
                        &proj_key,
                        &proj_name,
                        &model_id,
                        &snap,
                    ) && let Err(err) = self.usage.history.save()
                    {
                        #[cfg(debug_assertions)]
                        eprintln!("[usage] failed to persist local usage history: {err}");
                        let _ = err;
                    }
                }
                self.usage.per_thread_tokens.insert(thread_id, snap);
                cx.notify();
            }
            Event::Library {
                kind,
                entries: Ok(entries),
            } => {
                self.live.extensions_fetching = false;
                match kind {
                    Library::Skills => {
                        self.live
                            .library_actions
                            .retain(|k, _| !k.starts_with("skill-"));
                        let (skills, actions) = codex_skills_from_entries(entries);
                        self.extensions.skills = skills;
                        self.live.library_actions.extend(actions);
                    }
                    Library::Plugins => {
                        self.live
                            .library_actions
                            .retain(|k, _| !k.starts_with("plugin-"));
                        let (plugins, actions) = codex_plugins_from_entries(entries);
                        self.extensions.plugins = plugins;
                        self.live.library_actions.extend(actions);
                    }
                    Library::Mcp => {
                        self.extensions.mcp_servers = codex_mcp_from_entries(entries);
                    }
                    Library::Account => {
                        if let Some(first) = entries.into_iter().next() {
                            self.usage.account_label = Some(first.name);
                            self.usage.plan_label = if first.description.trim().is_empty() {
                                None
                            } else {
                                Some(first.description)
                            };
                        }
                    }
                }
                cx.notify();
            }
            Event::Library {
                kind: _,
                entries: Err(err),
            } => {
                self.live.extensions_fetching = false;
                self.state.notice = Some(format!("Could not load library entries: {err}"));
                cx.notify();
            }
            Event::LibraryChanged(kind) => {
                if let BackendPort::Live(client) = &self.backend {
                    let cwd = self
                        .state
                        .active_project_path()
                        .map(ToOwned::to_owned)
                        .unwrap_or_default();
                    let _ = client.library(kind, cwd);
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
            Event::TurnAccepted {
                thread_id,
                turn_id,
                thread,
                settings,
            } => {
                if let Some(summary) = thread
                    && !self.state.threads.iter().any(|t| t.id == summary.id)
                {
                    self.state.threads.insert(0, summary);
                    self.state.navigate_to(Some(thread_id.clone()));
                }
                if let Some(pending) = self.live.pending_send.take() {
                    self.live.user_msg_seq = self.live.user_msg_seq.wrapping_add(1);
                    let msg_id = format!("{thread_id}:user:{}", self.live.user_msg_seq);
                    let transcript = self.state.transcripts.entry(thread_id.clone()).or_default();
                    transcript.items.push(
                        crate::frontend::transcript::model::TranscriptItem::UserMessage {
                            id: msg_id,
                            text: pending.text,
                            timestamp: None,
                            attachments: pending.attachment_names,
                        },
                    );
                    for att_id in &pending.attachment_ids {
                        self.live.staged_images.remove(att_id);
                    }
                    self.composer.drafts.remove(&pending.draft_key);
                    if let Some(meta) = self.state.thread_meta.get_mut(&thread_id) {
                        meta.has_draft = false;
                    }
                    if self.state.selected_thread.as_deref() == Some(thread_id.as_str()) {
                        self.transcript_list.set_follow_mode(gpui::FollowMode::Tail);
                        self.sync_transcript_list_preserving_scroll();
                    }
                }
                self.live.active_turns.insert(thread_id.clone(), turn_id);
                self.state
                    .thread_meta
                    .entry(thread_id.clone())
                    .or_default()
                    .status = ThreadStatus::Working;
                if let Some(model_id) = settings.model.as_deref() {
                    self.composer.select_model(model_id);
                }
                if let Some(effort) = settings.effort.as_deref() {
                    self.composer.select_effort(effort);
                }
                if self.state.selected_thread.as_deref() == Some(thread_id.as_str()) {
                    self.sync_composer_editor_for_active_thread(cx);
                }
                cx.notify();
            }
            Event::SendRejected(msg) => {
                self.live.pending_send = None;
                self.composer.inline_notice = Some(msg);
                cx.notify();
            }
            Event::Delta {
                item_id,
                thread_id,
                turn_id: _,
                text,
            } => {
                let transcript = self.state.transcripts.entry(thread_id.clone()).or_default();
                apply_stream_delta(transcript, item_id, &text);
                if self.state.selected_thread.as_deref() == Some(thread_id.as_str()) {
                    self.sync_transcript_list_preserving_scroll();
                }
                cx.notify();
            }
            Event::AgentMessage {
                item_id,
                role,
                thread_id,
                turn_id: _,
                text,
            } => {
                let transcript = self.state.transcripts.entry(thread_id.clone()).or_default();
                upsert_agent_message(transcript, item_id, role, text);
                if self.state.selected_thread.as_deref() == Some(thread_id.as_str()) {
                    self.sync_transcript_list_preserving_scroll();
                }
                cx.notify();
            }
            Event::ActivityOutput {
                thread_id,
                turn_id: _,
                item_id,
                text,
            } => {
                let transcript = self.state.transcripts.entry(thread_id.clone()).or_default();
                if let Some(TranscriptItem::ActivityCard { entry }) =
                    transcript.items.iter_mut().find(|item| {
                        matches!(
                            item,
                            TranscriptItem::ActivityCard { entry } if entry.id == item_id
                        )
                    })
                {
                    match &mut entry.kind {
                        WorkEntryKind::Command { output, .. } => append_activity(output, &text),
                        WorkEntryKind::ToolCall { detail, .. }
                        | WorkEntryKind::WebSearch { detail, .. } => append_activity(detail, &text),
                        WorkEntryKind::FileChange { diff, .. } => append_activity(diff, &text),
                        WorkEntryKind::Reasoning { summary } => append_activity(summary, &text),
                        WorkEntryKind::Review { findings, .. } => append_activity(findings, &text),
                    }
                } else {
                    let mut output = String::new();
                    append_activity(&mut output, &text);
                    transcript.items.push(TranscriptItem::ActivityCard {
                        entry: WorkEntry {
                            id: item_id,
                            status: EntryStatus::Running,
                            duration_ms: None,
                            kind: WorkEntryKind::Command {
                                command: "Running command".into(),
                                cwd: None,
                                exit_code: None,
                                output,
                            },
                        },
                    });
                }
                if self.state.selected_thread.as_deref() == Some(thread_id.as_str()) {
                    self.sync_transcript_list_preserving_scroll();
                }
                cx.notify();
            }
            Event::TurnFinished {
                thread_id,
                turn_id: _,
                status,
                duration_ms: _,
            } => {
                self.live.active_turns.remove(&thread_id);
                let terminal_entry_status = match status {
                    TurnStatus::Interrupted => EntryStatus::Interrupted,
                    TurnStatus::Failed => EntryStatus::Failed,
                    TurnStatus::InProgress => EntryStatus::Running,
                    TurnStatus::Completed | TurnStatus::Other(_) => EntryStatus::Completed,
                };
                if let Some(transcript) = self.state.transcripts.get_mut(&thread_id) {
                    for item in &mut transcript.items {
                        match item {
                            TranscriptItem::AssistantMessage {
                                streaming,
                                interrupted,
                                ..
                            } if *streaming => {
                                *streaming = false;
                                *interrupted = status == TurnStatus::Interrupted;
                            }
                            TranscriptItem::ActivityCard { entry }
                                if entry.status == EntryStatus::Running =>
                            {
                                entry.status = terminal_entry_status;
                            }
                            TranscriptItem::WorkGroup {
                                running, entries, ..
                            } if *running => {
                                *running = false;
                                for entry in entries {
                                    if entry.status == EntryStatus::Running {
                                        entry.status = terminal_entry_status;
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                let next_status = if status == TurnStatus::Failed {
                    ThreadStatus::Failed
                } else {
                    ThreadStatus::Settled
                };
                self.state
                    .thread_meta
                    .entry(thread_id.clone())
                    .or_default()
                    .status = next_status;
                if self.state.selected_thread.as_deref() == Some(thread_id.as_str()) {
                    self.sync_composer_editor_for_active_thread(cx);
                }
                cx.notify();
            }
            Event::InterruptAccepted { thread_id, turn_id } => {
                if self.live.active_turns.get(&thread_id).map(String::as_str)
                    == Some(turn_id.as_str())
                    && let BackendPort::Live(client) = &self.backend
                {
                    let _ = client.check_interrupted_turn(thread_id, turn_id);
                }
                cx.notify();
            }
            Event::InterruptFailed {
                thread_id: _,
                turn_id: _,
                message,
            } => {
                self.state.notice = Some(format!("Could not stop turn: {message}"));
                cx.notify();
            }
            Event::ReviewAccepted { thread_id, turn_id } => {
                self.live.active_turns.insert(thread_id.clone(), turn_id);
                self.state.thread_meta.entry(thread_id).or_default().status = ThreadStatus::Working;
                cx.notify();
            }
            Event::ReviewRejected(msg) => {
                self.state.notice = Some(format!("Review rejected: {msg}"));
                cx.notify();
            }
            Event::Approval(approval) => {
                let req = codex_approval_to_request(approval);
                let thread_id = req.thread_id.clone();
                self.composer.approvals.insert(thread_id.clone(), req);
                self.state
                    .thread_meta
                    .entry(thread_id.clone())
                    .or_default()
                    .status = ThreadStatus::Attention;
                if self.state.selected_thread.as_deref() == Some(thread_id.as_str()) {
                    self.sync_composer_editor_for_active_thread(cx);
                }
                cx.notify();
            }
            Event::ApprovalResolved(key) => {
                self.composer.approvals.retain(|_, req| req.key != key);
                self.sync_composer_editor_for_active_thread(cx);
                cx.notify();
            }
            Event::ApprovalRejected(key) => {
                self.composer.approvals.retain(|_, req| req.key != key);
                self.state.notice = Some("Approval reply was rejected or expired.".into());
                self.sync_composer_editor_for_active_thread(cx);
                cx.notify();
            }
            Event::Disconnected(reason) => {
                self.live.active_turns.clear();
                let had_approvals = !self.composer.approvals.is_empty();
                self.composer.approvals.clear();
                settle_streaming_on_disconnect(&mut self.state.transcripts);
                for meta in self.state.thread_meta.values_mut() {
                    if matches!(meta.status, ThreadStatus::Working | ThreadStatus::Attention) {
                        meta.status = ThreadStatus::Settled;
                    }
                }
                self.usage.last_refreshed = "Disconnected — usage stale".into();
                self.onboarding.on_disconnected(reason.clone());
                self.state.apply_event(Event::Disconnected(reason));
                if had_approvals {
                    self.state.notice =
                        Some("Connection lost; pending approvals were cleared.".into());
                }
                self.sync_composer_editor_for_active_thread(cx);
                cx.notify();
            }
            other => {
                let was_connected = self.state.connection.is_connected();
                let should_save = self.state.apply_event(other);
                if !was_connected && self.state.connection.is_connected() {
                    self.sync_composer_editor_for_active_thread(cx);
                }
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

    #[test]
    fn codex_approval_maps_decision_and_question_requests() {
        let req = codex_approval_to_request(Approval {
            key: 7,
            thread_id: "t-1".into(),
            turn_id: None,
            item_id: None,
            title: "Command approval",
            detail: "cargo test\nRun test suite".into(),
            questions: Vec::new(),
            requires_file_details: false,
        });
        assert_eq!(req.key, 7);
        assert_eq!(req.thread_id, "t-1");
        assert_eq!(req.kind, ApprovalKind::Command);
        assert_eq!(req.summary, "cargo test");
        assert!(!req.is_question_flow());
    }

    #[test]
    fn delta_and_agent_message_upsert_keeps_streaming_item_in_place() {
        let mut t = ThreadTranscript::default();
        apply_stream_delta(&mut t, "a1".into(), "Hello ");
        apply_stream_delta(&mut t, "a1".into(), "world");
        assert_eq!(t.items.len(), 1);
        assert!(matches!(
            &t.items[0],
            TranscriptItem::AssistantMessage { text, streaming: true, .. } if text == "Hello world"
        ));
        upsert_agent_message(&mut t, "a1".into(), Role::Agent, "Hello world!".into());
        assert_eq!(t.items.len(), 1);
        assert!(matches!(
            &t.items[0],
            TranscriptItem::AssistantMessage { text, streaming: false, .. } if text == "Hello world!"
        ));
    }

    #[test]
    fn codex_rate_limits_and_tokens_map_preserving_missing_vs_zero() {
        let snap = codex_tokens_to_snapshot(TokenUsage {
            context_window: None,
            latest_request: Some(0),
            input: Some(120),
            cached_input: Some(0),
            output: Some(40),
            reasoning_output: None,
            total: Some(160),
        });
        assert_eq!(snap.context_window, None);
        assert_eq!(snap.latest_request, Some(0));
        assert_eq!(snap.cached_input, Some(0));
        assert_eq!(snap.reasoning_output, None);

        let groups = codex_rate_limits_to_groups(vec![RateLimit {
            name: Some("Primary".into()),
            windows: Vec::new(),
        }]);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].name, "Primary");
    }

    #[test]
    fn codex_library_entries_map_skills_plugins_and_mcp() {
        let (skills, s_actions) = codex_skills_from_entries(vec![LibraryEntry {
            name: "review".into(),
            description: "Code review helper".into(),
            status: "Enabled".into(),
            tools: Vec::new(),
            action: Some(LibraryAction::Skill {
                path: "/tmp/review".into(),
                enable: false,
            }),
        }]);
        assert_eq!(skills.len(), 1);
        assert!(skills[0].enabled);
        assert_eq!(skills[0].path, "/tmp/review");
        assert!(s_actions.contains_key(&skills[0].id));

        let (plugins, p_actions) = codex_plugins_from_entries(vec![LibraryEntry {
            name: "git-helper".into(),
            description: "Git integration".into(),
            status: "Installed".into(),
            tools: Vec::new(),
            action: None,
        }]);
        assert_eq!(plugins.len(), 1);
        assert!(plugins[0].installed);
        assert!(!plugins[0].enabled);
        assert!(p_actions.is_empty());

        let mcp = codex_mcp_from_entries(vec![LibraryEntry {
            name: "docs".into(),
            description: "Local docs server".into(),
            status: "Authenticated".into(),
            tools: vec!["search".into()],
            action: None,
        }]);
        assert_eq!(mcp.len(), 1);
        assert_eq!(mcp[0].auth_status, "Authenticated");
        assert_eq!(mcp[0].tools, vec!["search"]);
    }

    #[test]
    fn disconnect_settles_all_streaming_messages_and_work_groups() {
        let mut transcripts = HashMap::new();
        let mut t = ThreadTranscript::default();
        t.items.push(TranscriptItem::AssistantMessage {
            id: "a1".into(),
            text: "partial".into(),
            timestamp: None,
            streaming: true,
            interrupted: false,
        });
        t.items.push(TranscriptItem::WorkGroup {
            id: "w1".into(),
            duration_ms: None,
            running: true,
            entries: vec![WorkEntry {
                id: "e1".into(),
                status: EntryStatus::Running,
                duration_ms: None,
                kind: WorkEntryKind::Reasoning {
                    summary: "thinking".into(),
                },
            }],
        });
        transcripts.insert("t1".into(), t);
        settle_streaming_on_disconnect(&mut transcripts);
        let items = &transcripts["t1"].items;
        assert!(matches!(
            &items[0],
            TranscriptItem::AssistantMessage {
                streaming: false,
                interrupted: true,
                ..
            }
        ));
        assert!(matches!(
            &items[1],
            TranscriptItem::WorkGroup { running: false, entries, .. }
                if entries[0].status == EntryStatus::Interrupted
        ));
    }
}
