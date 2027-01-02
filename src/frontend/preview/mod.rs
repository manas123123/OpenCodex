//! Strictly isolated frontend preview fixtures (`--preview`).
//!
//! Uses the exact same `AppShell`, `AppState`, `MessagesTimeline`, components,
//! and interactions as production (`--new-app`) without spawning
//! `codex app-server`, reading user history, or writing `preferences.json`.

use std::{collections::HashMap, path::PathBuf};

use crate::codex::ThreadSummary;

use super::{
    composer::model::{
        ActivePlanProgress, ApprovalKind, AttachmentKind, BannerTone, ComposerState,
        DraftAttachment, PendingApprovalRequest, PendingQuestion, PlanStep, PlanStepStatus,
        QuestionOption, QuestionValidation, ThreadErrorAlert,
    },
    extensions::model::{ExtensionsState, McpServerEntry, PluginEntry, SkillEntry},
    state::{AppState, ConnectionState, Preferences, ThreadMeta, ThreadStatus, project_key},
    usage::model::{RateLimitGroup, RateWindowDisplay, ThreadTokenSnapshot, UsageState},
};

pub(crate) mod actions;
mod transcripts;

pub(crate) use transcripts::older_fixture_items;
use transcripts::{
    error_recovery_transcript, long_scrollable_transcript, protocol_inspection_transcript,
    review_and_failure_transcript, rich_showcase_transcript,
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum PreviewScenario {
    #[default]
    Workspace,
    Showcase,
    Approvals,
    Disconnected,
    Empty,
    Onboarding,
}

impl PreviewScenario {
    pub(crate) const ALL: [Self; 6] = [
        Self::Workspace,
        Self::Showcase,
        Self::Approvals,
        Self::Disconnected,
        Self::Empty,
        Self::Onboarding,
    ];

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Workspace => "Active workspace",
            Self::Showcase => "Full panels showcase",
            Self::Approvals => "Pending approval",
            Self::Disconnected => "Disconnected",
            Self::Empty => "Empty workspace",
            Self::Onboarding => "Onboarding & Auth",
        }
    }
}

/// Builds deterministic in-memory `AppState` (including rich M3 transcripts) for
/// the chosen preview scenario.
pub(crate) fn build_scenario_state(scenario: PreviewScenario, base_prefs: Preferences) -> AppState {
    let mut prefs = Preferences {
        theme: base_prefs.theme,
        navigation: base_prefs.navigation,
        reduced_motion: base_prefs.reduced_motion,
        left_width: base_prefs.left_width,
        ui_scale_percent: base_prefs.ui_scale_percent,
        ..Preferences::default()
    };

    let p_opencodex = PathBuf::from("C:/dev/OpenCodex");
    let p_runtime = PathBuf::from("C:/dev/codex-runtime");
    let p_sandbox = PathBuf::from("C:/dev/scratch-notes");

    match scenario {
        PreviewScenario::Empty | PreviewScenario::Onboarding => {
            prefs.projects.push(p_opencodex.clone());
            prefs.project = Some(p_opencodex.clone());
            let mut state = AppState::new(prefs, Some(p_opencodex));
            state.connection = ConnectionState::Connected;
            state.loading_threads = false;
            state
        }
        PreviewScenario::Disconnected => {
            prefs.projects.push(p_opencodex.clone());
            prefs.project = Some(p_opencodex.clone());
            let mut state = AppState::new(prefs, Some(p_opencodex));
            state.connection = ConnectionState::Disconnected(
                "Unsupported Codex version: expected codex-cli 0.172.0 (preview fixture)".into(),
            );
            state.loading_threads = false;
            state
        }
        PreviewScenario::Workspace | PreviewScenario::Showcase | PreviewScenario::Approvals => {
            prefs.projects = vec![p_opencodex.clone(), p_runtime.clone(), p_sandbox.clone()];
            prefs.project = Some(p_opencodex.clone());
            prefs.pinned = vec!["prev-pin-1".into()];
            if scenario == PreviewScenario::Approvals {
                prefs.collapsed_projects.push(project_key(&p_runtime));
            }

            let threads = vec![
                ThreadSummary {
                    id: "prev-pin-1".into(),
                    title: "Port T3 Code two-column shell to native GPUI".into(),
                    cwd: Some(p_opencodex.clone()),
                },
                ThreadSummary {
                    id: "prev-oc-2".into(),
                    title: "Audit sidebar row motion and focus rings".into(),
                    cwd: Some(p_opencodex.clone()),
                },
                ThreadSummary {
                    id: "prev-oc-3".into(),
                    title: "Verify Inter Variable TTF metrics on Windows".into(),
                    cwd: Some(p_opencodex.clone()),
                },
                ThreadSummary {
                    id: "prev-rt-1".into(),
                    title: "Inspect app-server 0.172.0 turn/start schema".into(),
                    cwd: Some(p_runtime.clone()),
                },
                ThreadSummary {
                    id: "prev-rt-2".into(),
                    title: "Investigate truncated JSON-RPC output line".into(),
                    cwd: Some(p_runtime.clone()),
                },
            ];

            let is_live = scenario == PreviewScenario::Showcase;
            let mut meta = HashMap::new();
            meta.insert(
                "prev-pin-1".into(),
                ThreadMeta {
                    status: if is_live {
                        ThreadStatus::Working
                    } else {
                        ThreadStatus::Unread
                    },
                    relative_time: Some("now".into()),
                    branch: Some("feat/gpui-frontend-rewrite".into()),
                    has_draft: false,
                },
            );
            meta.insert(
                "prev-oc-2".into(),
                ThreadMeta {
                    status: if scenario == PreviewScenario::Approvals {
                        ThreadStatus::Attention
                    } else {
                        ThreadStatus::Unread
                    },
                    relative_time: Some("4m".into()),
                    branch: Some("feat/gpui-frontend-rewrite".into()),
                    has_draft: false,
                },
            );
            meta.insert(
                "prev-oc-3".into(),
                ThreadMeta {
                    status: ThreadStatus::Settled,
                    relative_time: Some("2h".into()),
                    branch: Some("main".into()),
                    has_draft: true,
                },
            );
            meta.insert(
                "prev-rt-1".into(),
                ThreadMeta {
                    status: if is_live || scenario == PreviewScenario::Approvals {
                        ThreadStatus::Attention
                    } else {
                        ThreadStatus::Settled
                    },
                    relative_time: Some("12m".into()),
                    branch: Some("protocol-v2".into()),
                    has_draft: false,
                },
            );
            meta.insert(
                "prev-rt-2".into(),
                ThreadMeta {
                    status: ThreadStatus::Failed,
                    relative_time: Some("1d".into()),
                    branch: Some("main".into()),
                    has_draft: false,
                },
            );

            let mut transcripts = HashMap::new();
            transcripts.insert("prev-pin-1".into(), rich_showcase_transcript(is_live));
            transcripts.insert("prev-oc-2".into(), review_and_failure_transcript());
            transcripts.insert("prev-oc-3".into(), long_scrollable_transcript());
            transcripts.insert("prev-rt-1".into(), protocol_inspection_transcript());
            transcripts.insert("prev-rt-2".into(), error_recovery_transcript());

            let mut state = AppState::new(prefs, Some(p_opencodex));
            state.connection = ConnectionState::Connected;
            state.loading_threads = false;
            state.threads = threads;
            state.thread_meta = meta;
            state.transcripts = transcripts;
            let initial_id = if scenario == PreviewScenario::Approvals {
                "prev-oc-2".to_owned()
            } else {
                "prev-pin-1".to_owned()
            };
            state.navigate_to(Some(initial_id));
            state
        }
    }
}

/// Populates isolated M4 composer fixtures (approvals, multi-question forms,
/// active plan progress, per-thread drafts + attachments, and error banners).
pub(crate) fn populate_composer_fixtures(scenario: PreviewScenario, composer: &mut ComposerState) {
    *composer = ComposerState::default();
    match scenario {
        PreviewScenario::Empty | PreviewScenario::Disconnected | PreviewScenario::Onboarding => {}
        PreviewScenario::Workspace | PreviewScenario::Showcase | PreviewScenario::Approvals => {
            // Active multi-step plan tucked above the composer on prev-pin-1.
            composer.active_plans.insert(
                "prev-pin-1".into(),
                ActivePlanProgress {
                    explanation: Some("Port M4 composer components".into()),
                    steps: vec![
                        PlanStep {
                            label: "Inspect T3 Code composer & EffortGlyph sources".into(),
                            status: PlanStepStatus::Completed,
                        },
                        PlanStep {
                            label: "Implement native multi-line editor and model/effort picker"
                                .into(),
                            status: PlanStepStatus::Completed,
                        },
                        PlanStep {
                            label: "Attach approval, question, review, and plan banners".into(),
                            status: if scenario == PreviewScenario::Showcase {
                                PlanStepStatus::InProgress
                            } else {
                                PlanStepStatus::Completed
                            },
                        },
                        PlanStep {
                            label: "Verify formatting, clippy, and unit tests".into(),
                            status: PlanStepStatus::Pending,
                        },
                    ],
                    expanded: false,
                },
            );

            // Pre-populated unsent draft + sample attachment on prev-oc-3 to demonstrate
            // per-thread draft persistence when switching conversations.
            let draft = composer.draft_mut("prev-oc-3");
            draft.text = "Compare Inter Variable glyph baselines at 12px and 14px against Geist Mono inline code.".into();
            let _ = draft.try_add_attachment(DraftAttachment {
                id: "prev-att-1".into(),
                name: "typography-baseline.png".into(),
                mime: "image/png".into(),
                size_bytes: 184 * 1024,
                kind: AttachmentKind::Image,
                path: None,
                preview_caption: Some("Preview fixture attachment".into()),
            });

            // Interactive 2-question Tool User-Input / MCP Form on prev-rt-1.
            composer.approvals.insert(
                "prev-rt-1".into(),
                PendingApprovalRequest {
                    key: 4001,
                    thread_id: "prev-rt-1".into(),
                    kind: ApprovalKind::ToolQuestion,
                    title: "Schema probe configuration".into(),
                    summary: "Answer 2 short questions to continue the protocol check.".into(),
                    detail: String::new(),
                    allow_session_option: false,
                    questions: vec![
                        PendingQuestion {
                            id: "q-history-mode".into(),
                            header: "History pagination".into(),
                            prompt: "Which `thread/turns/list` page size should the preview fixture simulate?".into(),
                            options: vec![
                                QuestionOption {
                                    value: "10 turns (Codex default)".into(),
                                    label: "10 turns (Recommended)".into(),
                                    description: Some("Matches Open Codex's existing bounded page size.".into()),
                                },
                                QuestionOption {
                                    value: "25 turns".into(),
                                    label: "25 turns".into(),
                                    description: Some("Fewer pagination clicks for long sessions.".into()),
                                },
                                QuestionOption {
                                    value: "5 turns".into(),
                                    label: "5 turns".into(),
                                    description: Some("Fastest initial paint on constrained machines.".into()),
                                },
                            ],
                            multi_select: false,
                            free_text: true,
                            optional: false,
                            validation: QuestionValidation::Text {
                                min_chars: 1,
                                max_chars: 120,
                            },
                        },
                        PendingQuestion {
                            id: "q-max-bytes".into(),
                            header: "Wire line limit (MiB)".into(),
                            prompt: "Enter the maximum JSON-RPC line size in MiB (integer between 1 and 16):".into(),
                            options: vec![
                                QuestionOption {
                                    value: "4".into(),
                                    label: "4 MiB".into(),
                                    description: Some("Current strict wire guard in src/codex/mod.rs.".into()),
                                },
                                QuestionOption {
                                    value: "8".into(),
                                    label: "8 MiB".into(),
                                    description: Some("Headroom for large inline diffs.".into()),
                                },
                            ],
                            multi_select: false,
                            free_text: true,
                            optional: false,
                            validation: QuestionValidation::Number {
                                integer: true,
                                min: Some(1.0),
                                max: Some(16.0),
                            },
                        },
                    ],
                    answers: HashMap::new(),
                    question_index: 0,
                    expanded: true,
                    responding: false,
                    validation_error: None,
                },
            );

            // Thread error alert on prev-rt-2 (`ThreadErrorBanner.tsx`).
            composer.thread_errors.insert(
                "prev-rt-2".into(),
                ThreadErrorAlert {
                    tone: BannerTone::Error,
                    title: "Turn failed · Wire limit exceeded".into(),
                    message: "App Server emitted a 4.6 MiB payload line exceeding the 4 MiB safety cap. Narrow the command output and retry.".into(),
                },
            );

            // Command + FileChange approvals and Warning banner in Approvals scenario.
            if scenario == PreviewScenario::Approvals {
                composer.thread_errors.insert(
                    "prev-pin-1".into(),
                    ThreadErrorAlert {
                        tone: BannerTone::Warning,
                        title: "Approaching weekly usage window".into(),
                        message: "Weekly Codex limit is at 84% used. Consider switching quick checks to GPT-5.4 Mini.".into(),
                    },
                );
                composer.approvals.insert(
                    "prev-oc-2".into(),
                    PendingApprovalRequest {
                        key: 4002,
                        thread_id: "prev-oc-2".into(),
                        kind: ApprovalKind::Command,
                        title: "Run cargo test across workspace".into(),
                        summary: "Codex wants to execute a shell command inside C:/dev/OpenCodex.".into(),
                        detail: "$ cargo test --all-targets -- --nocapture frontend::composer\ncwd: C:/dev/OpenCodex\nsandbox: workspace-write".into(),
                        allow_session_option: true,
                        questions: Vec::new(),
                        answers: HashMap::new(),
                        question_index: 0,
                        expanded: true,
                        responding: false,
                        validation_error: None,
                    },
                );
                composer.approvals.insert(
                    "prev-oc-3".into(),
                    PendingApprovalRequest {
                        key: 4003,
                        thread_id: "prev-oc-3".into(),
                        kind: ApprovalKind::FileChange,
                        title: "Update UI zoom defaults in state.rs".into(),
                        summary: "Codex wants to apply a patch to src/frontend/state.rs.".into(),
                        detail: "--- a/src/frontend/state.rs\n+++ b/src/frontend/state.rs\n@@ -30,2 +30,2 @@\n-pub(crate) const UI_SCALE_MAX: u16 = 140;\n+pub(crate) const UI_SCALE_MAX: u16 = 150;".into(),
                        allow_session_option: true,
                        questions: Vec::new(),
                        answers: HashMap::new(),
                        question_index: 0,
                        expanded: true,
                        responding: false,
                        validation_error: None,
                    },
                );
            }
        }
    }
}

/// Populates isolated Skills, Plugins & MCP fixtures for `--preview`.
pub(crate) fn populate_extensions_fixtures(
    scenario: PreviewScenario,
    extensions: &mut ExtensionsState,
) {
    *extensions = ExtensionsState::default();
    if matches!(
        scenario,
        PreviewScenario::Empty | PreviewScenario::Disconnected | PreviewScenario::Onboarding
    ) {
        return;
    }
    extensions.skills = vec![
        SkillEntry {
            id: "sk-eng-review".into(),
            name: "Engineering Review".into(),
            description: "Read-only modularity, encapsulation, and invariant audit.".into(),
            path: "C:/dev/OpenCodex/.agents/skills/engineering-review/SKILL.md".into(),
            enabled: true,
        },
        SkillEntry {
            id: "sk-tdd".into(),
            name: "Test-Driven Development".into(),
            description: "Red-green-refactor workflow with contract-derived tests.".into(),
            path: "~/.agents/skills/tdd/SKILL.md".into(),
            enabled: true,
        },
        SkillEntry {
            id: "sk-simplify".into(),
            name: "Simplify".into(),
            description: "Behavior-preserving reduction of unnecessary complexity.".into(),
            path: "C:/dev/OpenCodex/.agents/skills/simplify/SKILL.md".into(),
            enabled: false,
        },
    ];
    extensions.plugins = vec![
        PluginEntry {
            id: "pl-github".into(),
            name: "GitHub".into(),
            marketplace: "official".into(),
            description: "Pull requests, reviews, Actions diagnostics, and issues.".into(),
            installed: true,
            enabled: true,
            requires_auth: false,
        },
        PluginEntry {
            id: "pl-context7".into(),
            name: "Context7".into(),
            marketplace: "partners".into(),
            description: "Up-to-date library and framework documentation lookup.".into(),
            installed: false,
            enabled: false,
            requires_auth: false,
        },
        PluginEntry {
            id: "pl-linear".into(),
            name: "Linear".into(),
            marketplace: "partners".into(),
            description: "Issue tracking, sprint planning, and PR linking.".into(),
            installed: false,
            enabled: false,
            requires_auth: true,
        },
    ];
    extensions.mcp_servers = vec![
        McpServerEntry {
            id: "mcp-fs".into(),
            name: "workspace-fs".into(),
            auth_status: "Connected".into(),
            description: "Scoped file inspection and symbol search tools.".into(),
            tools: vec![
                "read_file".into(),
                "search_code".into(),
                "list_directory".into(),
                "file_stat".into(),
            ],
        },
        McpServerEntry {
            id: "mcp-github".into(),
            name: "github-api".into(),
            auth_status: "Auth required".into(),
            description: "Remote repository, PR, and check-run queries.".into(),
            tools: vec!["get_pull_request".into(), "list_checks".into()],
        },
    ];
}

/// Populates isolated M5 usage & rate-limit fixtures for `--preview`.
pub(crate) fn populate_usage_fixtures(scenario: PreviewScenario, usage: &mut UsageState) {
    *usage = UsageState::default();
    match scenario {
        PreviewScenario::Empty | PreviewScenario::Disconnected | PreviewScenario::Onboarding => {}
        PreviewScenario::Workspace | PreviewScenario::Showcase | PreviewScenario::Approvals => {
            usage.account_label = Some("ChatGPT".into());
            usage.plan_label = Some("Pro".into());
            usage.account_tokens = Some(1_842_900);
            usage.last_refreshed = "Just now (preview fixture)".into();
            usage.per_thread_tokens.insert(
                "prev-pin-1".into(),
                ThreadTokenSnapshot {
                    context_window: Some(200_000),
                    latest_request: Some(64_200),
                    input: Some(182_400),
                    cached_input: Some(118_000),
                    output: Some(38_600),
                    reasoning_output: Some(14_200),
                    total: Some(221_000),
                },
            );
            usage.per_thread_tokens.insert(
                "prev-oc-2".into(),
                ThreadTokenSnapshot {
                    context_window: Some(200_000),
                    latest_request: Some(158_400),
                    input: Some(294_000),
                    cached_input: Some(142_000),
                    output: Some(52_100),
                    reasoning_output: Some(19_400),
                    total: Some(346_100),
                },
            );
            usage.per_thread_tokens.insert(
                "prev-oc-3".into(),
                ThreadTokenSnapshot {
                    context_window: Some(200_000),
                    latest_request: Some(31_500),
                    input: Some(48_200),
                    cached_input: Some(22_000),
                    output: Some(12_900),
                    reasoning_output: Some(3_400),
                    total: Some(61_100),
                },
            );
            let now_s = crate::frontend::usage::model::now_epoch_s();
            let h5_reset = Some(now_s + 2 * 3_600 + 48 * 60);
            let wk_reset = Some(now_s + 4 * 86_400 + 6 * 3_600);
            usage.rate_limits = vec![RateLimitGroup {
                name: "Codex".into(),
                windows: vec![
                    RateWindowDisplay {
                        label: "5-hour window".into(),
                        used_percent: 42.0,
                        duration_minutes: Some(300),
                        resets_at: h5_reset,
                        reset_label: crate::frontend::usage::model::format_reset_details(
                            h5_reset, now_s,
                        ),
                    },
                    RateWindowDisplay {
                        label: "Weekly window".into(),
                        used_percent: 84.0,
                        duration_minutes: Some(10_080),
                        resets_at: wk_reset,
                        reset_label: crate::frontend::usage::model::format_reset_details(
                            wk_reset, now_s,
                        ),
                    },
                ],
            }];
            // Isolated in-memory fixture history (never touches disk).
            let samples = [
                (
                    now_s - 4 * 3_600,
                    "prev-pin-1",
                    "Port T3 Code transcript",
                    "c:/dev/opencodex",
                    "OpenCodex",
                    "gpt-5.4",
                    112_000u64,
                    68_000u64,
                    24_000u64,
                    9_200u64,
                ),
                (
                    now_s - 86_400,
                    "prev-oc-2",
                    "Composer & approvals",
                    "c:/dev/opencodex",
                    "OpenCodex",
                    "gpt-5.4",
                    184_000,
                    96_000,
                    36_000,
                    14_400,
                ),
                (
                    now_s - 3 * 86_400,
                    "prev-oc-3",
                    "ConPTY terminal engine",
                    "c:/dev/codex-runtime",
                    "codex-runtime",
                    "o3",
                    94_000,
                    42_000,
                    21_500,
                    7_800,
                ),
                (
                    now_s - 5 * 86_400,
                    "prev-rt-1",
                    "Protocol schema audit",
                    "c:/dev/codex-runtime",
                    "codex-runtime",
                    "gpt-5.4-mini",
                    48_200,
                    22_000,
                    12_900,
                    3_400,
                ),
            ];
            for (ts, tid, title, pkey, pname, model_id, inp, cached, out, reason) in samples {
                let snap = ThreadTokenSnapshot {
                    context_window: Some(200_000),
                    latest_request: Some(inp + out),
                    input: Some(inp),
                    cached_input: Some(cached),
                    output: Some(out),
                    reasoning_output: Some(reason),
                    total: Some(inp + out),
                };
                usage
                    .history
                    .record_snapshot(ts, tid, title, pkey, pname, model_id, &snap);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::transcript::model::TranscriptItem;

    #[test]
    fn preview_scenarios_include_rich_m3_transcripts_and_remain_isolated() {
        let ws = build_scenario_state(PreviewScenario::Workspace, Preferences::default());
        assert!(ws.connection.is_connected());
        assert_eq!(ws.threads.len(), 5);
        assert_eq!(ws.selected_thread.as_deref(), Some("prev-pin-1"));
        let t = ws
            .transcripts
            .get("prev-pin-1")
            .expect("showcase transcript");
        assert!(t.has_older);
        assert!(t.items.len() >= 6);
        assert!(!older_fixture_items("prev-pin-1").is_empty());

        let appr = build_scenario_state(PreviewScenario::Approvals, Preferences::default());
        let model = appr.sidebar_model();
        let runtime = model
            .projects
            .iter()
            .find(|g| g.name == "codex-runtime")
            .expect("collapsed runtime group present");
        assert!(runtime.collapsed);
        assert!(runtime.folder_dot.is_some());

        let disc = build_scenario_state(PreviewScenario::Disconnected, Preferences::default());
        assert!(!disc.connection.is_connected());

        let empty = build_scenario_state(PreviewScenario::Empty, Preferences::default());
        assert!(empty.threads.is_empty());

        let mut composer = ComposerState::default();
        populate_composer_fixtures(PreviewScenario::Workspace, &mut composer);
        let mut exts = ExtensionsState::default();
        populate_extensions_fixtures(PreviewScenario::Workspace, &mut exts);
        assert_eq!(exts.skills.len(), 3);
        assert_eq!(exts.plugins.len(), 3);
        assert_eq!(exts.mcp_servers.len(), 2);
        assert!(composer.active_plans.contains_key("prev-pin-1"));
        assert!(composer.draft("prev-oc-3").has_content());
        assert_eq!(composer.draft("prev-oc-3").attachments.len(), 1);
        assert!(
            composer
                .approvals
                .get("prev-rt-1")
                .is_some_and(|req| req.is_question_flow() && req.questions.len() == 2)
        );
        assert!(composer.thread_errors.contains_key("prev-rt-2"));

        assert_eq!(PreviewScenario::ALL.len(), 6);
        // Default Workspace scenario starts settled (zero infinite idle spinners/streams).
        let workspace = build_scenario_state(PreviewScenario::Workspace, Preferences::default());
        assert_ne!(workspace.meta("prev-pin-1").status, ThreadStatus::Working);
        assert!(
            !workspace.transcripts["prev-pin-1"]
                .items
                .iter()
                .any(|item| matches!(
                    item,
                    TranscriptItem::AssistantMessage {
                        streaming: true,
                        ..
                    } | TranscriptItem::WorkGroup { running: true, .. }
                ))
        );

        let showcase = build_scenario_state(PreviewScenario::Showcase, Preferences::default());
        assert!(showcase.connection.is_connected());
        assert_eq!(showcase.threads.len(), 5);
        assert_eq!(showcase.meta("prev-pin-1").status, ThreadStatus::Working);
        assert!(
            showcase.transcripts["prev-pin-1"]
                .items
                .iter()
                .any(|item| matches!(
                    item,
                    TranscriptItem::AssistantMessage {
                        streaming: true,
                        ..
                    } | TranscriptItem::WorkGroup { running: true, .. }
                ))
        );

        populate_composer_fixtures(PreviewScenario::Approvals, &mut composer);
        assert!(
            composer
                .approvals
                .get("prev-oc-2")
                .is_some_and(|req| req.kind == ApprovalKind::Command)
        );
        assert!(
            composer
                .approvals
                .get("prev-oc-3")
                .is_some_and(|req| req.kind == ApprovalKind::FileChange)
        );
        assert!(
            composer
                .thread_errors
                .get("prev-pin-1")
                .is_some_and(|alert| alert.tone == BannerTone::Warning)
        );
    }

    #[test]
    fn workspace_default_scenario_starts_idle_clean_while_showcase_has_live_stream() {
        let ws = build_scenario_state(PreviewScenario::Workspace, Preferences::default());
        assert!(
            ws.thread_meta
                .values()
                .all(|m| m.status != ThreadStatus::Working)
        );
        assert!(ws.transcripts.values().all(|t| {
            t.items.iter().all(|item| {
                !matches!(
                    item,
                    TranscriptItem::AssistantMessage {
                        streaming: true,
                        ..
                    } | TranscriptItem::WorkGroup { running: true, .. }
                )
            })
        }));

        let sc = build_scenario_state(PreviewScenario::Showcase, Preferences::default());
        assert!(
            sc.thread_meta
                .values()
                .any(|m| m.status == ThreadStatus::Working)
        );
        assert!(sc.transcripts.values().any(|t| {
            t.items.iter().any(|item| {
                matches!(
                    item,
                    TranscriptItem::AssistantMessage {
                        streaming: true,
                        ..
                    } | TranscriptItem::WorkGroup { running: true, .. }
                )
            })
        }));
    }
}
