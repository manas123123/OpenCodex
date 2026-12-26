//! Strictly isolated frontend preview fixtures (`--preview`).
//!
//! Uses the exact same `AppShell`, `AppState`, `MessagesTimeline`, components,
//! and interactions as production (`--new-app`) without spawning
//! `codex app-server`, reading user history, or writing `preferences.json`.

use std::{collections::HashMap, path::PathBuf};

use crate::codex::ThreadSummary;

use super::{
    composer::{
        model::{
            ActivePlanProgress, ApprovalKind, AttachmentKind, BannerTone, ComposerState,
            DraftAttachment, PendingApprovalRequest, PendingQuestion, PlanStep, PlanStepStatus,
            QuestionOption, QuestionValidation, ThreadErrorAlert,
        },
        plan_card::PlanDecision,
    },
    extensions::model::{ExtensionsState, McpServerEntry, PluginEntry, SkillEntry},
    state::{AppState, ConnectionState, Preferences, ThreadMeta, ThreadStatus, project_key},
    transcript::model::{
        DividerTone, EntryStatus, FileOp, ThreadTranscript, TranscriptItem, WorkEntry,
        WorkEntryKind,
    },
    usage::model::{RateLimitGroup, RateWindowDisplay, ThreadTokenSnapshot, UsageState},
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum PreviewScenario {
    #[default]
    Workspace,
    Showcase,
    Approvals,
    Disconnected,
    Empty,
}

impl PreviewScenario {
    pub(crate) const ALL: [Self; 5] = [
        Self::Workspace,
        Self::Showcase,
        Self::Approvals,
        Self::Disconnected,
        Self::Empty,
    ];

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Workspace => "Active workspace",
            Self::Showcase => "Full panels showcase",
            Self::Approvals => "Pending approval",
            Self::Disconnected => "Disconnected",
            Self::Empty => "Empty workspace",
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
        projects: Vec::new(),
        project: None,
        pinned: Vec::new(),
        collapsed_projects: Vec::new(),
    };

    let p_opencodex = PathBuf::from("C:/dev/OpenCodex");
    let p_runtime = PathBuf::from("C:/dev/codex-runtime");
    let p_sandbox = PathBuf::from("C:/dev/scratch-notes");

    match scenario {
        PreviewScenario::Empty => {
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
        PreviewScenario::Empty | PreviewScenario::Disconnected => {}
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
        PreviewScenario::Empty | PreviewScenario::Disconnected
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
        PreviewScenario::Empty | PreviewScenario::Disconnected => {}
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
            usage.rate_limits = vec![RateLimitGroup {
                name: "Codex".into(),
                windows: vec![
                    RateWindowDisplay {
                        label: "5-hour window".into(),
                        used_percent: 42.0,
                        duration_minutes: Some(300),
                        reset_label: "Resets in 2h 48m".into(),
                    },
                    RateWindowDisplay {
                        label: "Weekly window".into(),
                        used_percent: 84.0,
                        duration_minutes: Some(10_080),
                        reset_label: "Resets Thu 9:00 AM".into(),
                    },
                ],
            }];
        }
    }
}

/// Deterministic older history page prepended when clicking "Load older turns" in `--preview`.
pub(crate) fn older_fixture_items(thread_id: &str) -> Vec<TranscriptItem> {
    vec![
        TranscriptItem::UserMessage {
            id: format!("{thread_id}:older-u1"),
            text: "Before starting the rewrite, verify the exact T3 Code commit hash and record the baseline Cargo test suite.".into(),
            timestamp: Some("Yesterday · 11:42 PM".into()),
            attachments: Vec::new(),
        },
        TranscriptItem::WorkGroup {
            id: format!("{thread_id}:older-wg1"),
            duration_ms: Some(1820),
            running: false,
            entries: vec![WorkEntry {
                id: format!("{thread_id}:older-cmd1"),
                status: EntryStatus::Completed,
                duration_ms: Some(1820),
                kind: WorkEntryKind::Command {
                    command: "cargo fmt --all --check && cargo test".into(),
                    cwd: Some("C:/dev/OpenCodex".into()),
                    exit_code: Some(0),
                    output: "test result: ok. 61 passed; 0 failed; 1 ignored; finished in 0.80s"
                        .into(),
                },
            }],
        },
        TranscriptItem::AssistantMessage {
            id: format!("{thread_id}:older-a1"),
            text: "Baseline recorded on `feat/gpui-frontend-rewrite`: **61 passed**, zero clippy warnings, pinned against T3 Code commit `ac5b1a90c1f5`.".into(),
            timestamp: Some("Yesterday · 11:43 PM".into()),
            streaming: false,
            interrupted: false,
        },
    ]
}

fn rich_showcase_transcript(live: bool) -> ThreadTranscript {
    ThreadTranscript {
        has_older: true,
        loading_older: false,
        items: vec![
            TranscriptItem::UserMessage {
                id: "pin1-u1".into(),
                text: "Port the T3 Code conversation transcript, WorkLog groups, unified diff cards, Markdown tables, and Mermaid diagrams into native GPUI.".into(),
                timestamp: Some("12:04 AM".into()),
                attachments: vec!["t3-reference-notes.png".into()],
            },
            TranscriptItem::WorkGroup {
                id: "pin1-wg1".into(),
                duration_ms: Some(6420),
                running: false,
                entries: vec![
                    WorkEntry {
                        id: "pin1-r1".into(),
                        status: EntryStatus::Completed,
                        duration_ms: Some(1900),
                        kind: WorkEntryKind::Reasoning {
                            summary: "Checked T3 Code's MessagesTimeline, WorkLog, ShellCommandBlock, and MarkdownCodeBlockFrame. The transcript centers inside a 46rem (736px) lane with quiet 24px work rows, 2xl right-aligned user bubbles, and bordered code/table frames.".into(),
                        },
                    },
                    WorkEntry {
                        id: "pin1-t1".into(),
                        status: EntryStatus::Completed,
                        duration_ms: Some(310),
                        kind: WorkEntryKind::ToolCall {
                            server: Some("workspace".into()),
                            tool: "fuzzyFileSearch".into(),
                            summary: "4 matches in src/frontend/".into(),
                            detail: "src/frontend/theme.rs\nsrc/frontend/motion.rs\nsrc/frontend/shell/sidebar.rs\nsrc/frontend/shell/header.rs".into(),
                        },
                    },
                    WorkEntry {
                        id: "pin1-c1".into(),
                        status: EntryStatus::Completed,
                        duration_ms: Some(3400),
                        kind: WorkEntryKind::Command {
                            command: "cargo clippy --all-targets -- -D warnings\ncargo test --quiet".into(),
                            cwd: Some("C:/dev/OpenCodex".into()),
                            exit_code: Some(0),
                            output: "Checking opencodex v0.1.0\nFinished `dev` profile in 4.82s\nrunning 78 tests — 78 passed; 0 failed".into(),
                        },
                    },
                    WorkEntry {
                        id: "pin1-s1".into(),
                        status: EntryStatus::Completed,
                        duration_ms: Some(810),
                        kind: WorkEntryKind::WebSearch {
                            query: "gpui 0.3 ListState ListAlignment::Bottom virtualization".into(),
                            detail: "Matched gpui-0.3.0 ListState::new(count, ListAlignment::Bottom, px(300.0))".into(),
                        },
                    },
                ],
            },
            TranscriptItem::ActivityCard {
                entry: WorkEntry {
                    id: "pin1-diff1".into(),
                    status: EntryStatus::Completed,
                    duration_ms: None,
                    kind: WorkEntryKind::FileChange {
                        path: "src/frontend/transcript/work_log.rs".into(),
                        op: FileOp::Updated,
                        diff: "\
--- a/src/frontend/transcript/work_log.rs
+++ b/src/frontend/transcript/work_log.rs
@@ -42,8 +42,10 @@
 pub(crate) fn work_group_row(group_id: &str) -> Div {
-    div().px(rem(8.0)).py(rem(4.0))
+    div()
+        .min_h(rem(26.0))
+        .px(rem(4.0))
+        .rounded(Radius::MD)
         .child(animated_chevron(expanded))
 }".into(),
                    },
                },
            },
            TranscriptItem::AssistantMessage {
                id: "pin1-a1".into(),
                text: "\
## M3 Transcript Architecture

The new native transcript preserves T3 Code's **`46rem` centered reading lane** with virtualized GPUI `ListState` scrolling, quiet collapsible `WorkLog` groups, and bounded Markdown/Mermaid caches.

> All preview interactions run strictly against in-memory fixture state — zero `codex app-server` processes are spawned.

### Implemented Components

1. **Message rows** — `rounded-2xl` right-aligned user bubbles (`max-w-[80%]`) and full-width Markdown assistant rows with clipboard feedback.
2. **WorkLog & diffs** — Collapsible `Worked for` groups, `ShellCommandBlock` with `$` header and exit badges, plus colored `+N / -M` unified diffs.
3. **Mermaid & Find** — Click **Source** or **Expand** on the diagram below, or press `Ctrl+F` to step through matches.

| Module | T3 Code Reference | Bound / Policy |
| --- | --- | --- |
| `markdown.rs` | `MarkdownCodeBlock.tsx` | 64 KiB cap · 32-entry LRU |
| `mermaid.rs` | `MarkdownMermaidCodeBlock.tsx` | 8 KiB source · 8 rasters / 24 MiB |
| `work_log.rs` | `WorkLog.tsx`, `ShellCommandBlock.tsx` | Animated `150ms ease-out` chevron |

```rust
// Virtualized timeline anchored to bottom like T3 Code's LegendList
let list = ListState::new(slot_count, ListAlignment::Bottom, px(360.0));
if let Some(match_ix) = find.step(1) {
    list.scroll_to_reveal_item(match_ix);
}
```

```mermaid
flowchart LR
  User[User Prompt] --> Timeline[Virtualized ListState]
  Timeline --> WorkLog[Collapsible WorkLog]
  Timeline --> Markdown[Markdown + Code + Diff]
  Markdown --> Mermaid[Bounded Mermaid Raster]
```".into(),
                timestamp: Some("12:05 AM".into()),
                streaming: false,
                interrupted: false,
            },
            TranscriptItem::UserMessage {
                id: "pin1-u2".into(),
                text: "Show how an active streaming response and running command look at the bottom of the thread.".into(),
                timestamp: Some("12:06 AM".into()),
                attachments: Vec::new(),
            },
            TranscriptItem::WorkGroup {
                id: "pin1-wg2".into(),
                duration_ms: if live { None } else { Some(2400) },
                running: live,
                entries: vec![WorkEntry {
                    id: "pin1-c2".into(),
                    status: if live {
                        EntryStatus::Running
                    } else {
                        EntryStatus::Completed
                    },
                    duration_ms: if live { None } else { Some(2400) },
                    kind: WorkEntryKind::Command {
                        command: "cargo test -- --nocapture frontend::transcript".into(),
                        cwd: Some("C:/dev/OpenCodex".into()),
                        exit_code: if live { None } else { Some(0) },
                        output: "running 5 tests...\nfrontend::transcript::model::tests ... ok".into(),
                    },
                }],
            },
            TranscriptItem::AssistantMessage {
                id: "pin1-a2".into(),
                text: if live {
                    "Streaming tokens render incrementally inside the bottom-anchored lane while keeping the **Scroll to end** pill ready whenever you scroll up to inspect earlier diffs…"
                } else {
                    "All transcript rows, code blocks, diffs, tables, and Mermaid diagrams are rendered natively in GPUI. Send a message below to preview live streaming, **Stop**, and **Steer**."
                }
                .into(),
                timestamp: if live { None } else { Some("12:06 AM".into()) },
                streaming: live,
                interrupted: false,
            },
        ],
    }
}

fn review_and_failure_transcript() -> ThreadTranscript {
    ThreadTranscript {
        has_older: false,
        loading_older: false,
        items: vec![
            TranscriptItem::UserMessage {
                id: "oc2-u1".into(),
                text: "Run an inline review on uncommitted changes and verify failed commands stay visible instead of folding away.".into(),
                timestamp: Some("11:58 PM".into()),
                attachments: Vec::new(),
            },
            TranscriptItem::ActivityCard {
                entry: WorkEntry {
                    id: "oc2-rev1".into(),
                    status: EntryStatus::Completed,
                    duration_ms: Some(4120),
                    kind: WorkEntryKind::Review {
                        target: "uncommittedChanges".into(),
                        findings: "Reviewed 4 files in src/frontend/shell/.\n\n1. No blocking defects found in focus-ring contrast.\n2. Verify Escape order closes modal -> Find bar -> popovers -> inline rename cleanly.".into(),
                    },
                },
            },
            TranscriptItem::ActivityCard {
                entry: WorkEntry {
                    id: "oc2-fail1".into(),
                    status: EntryStatus::Failed,
                    duration_ms: Some(920),
                    kind: WorkEntryKind::Command {
                        command: "cargo clippy --all-targets -- -D warnings\n# Simulated multi-line command to test\n# the 4-line clamp and Show more toggle\n# matching ShellCommandBlock.tsx\necho done".into(),
                        cwd: Some("C:/dev/OpenCodex".into()),
                        exit_code: Some(101),
                        output: "error: function `ease_drawer` is never used\n  --> src/frontend/motion.rs:69:15\nerror: aborting due to 1 previous error".into(),
                    },
                },
            },
            TranscriptItem::AssistantMessage {
                id: "oc2-a1".into(),
                text: "Wired `drawer_animation` into the narrow-window sidebar overlay so `--ease-drawer` drives the `200ms` slide-in and zero clippy warnings remain.".into(),
                timestamp: Some("11:59 PM".into()),
                streaming: false,
                interrupted: true,
            },
            TranscriptItem::ProposedPlan {
                id: "oc2-plan-1".into(),
                title: "Wire M4 Composer to Codex 0.172.0 in Phase 2".into(),
                markdown: "\
### Proposed Integration Steps

1. **Prompt submission** — Map `ComposerState` draft text + image attachments to `codex::Client::send` (`turn/start`).
2. **Model & reasoning** — Populate `ComposerState::catalog` from `Event::Models` and persist workspace overrides via `Event::WorkspaceSettings`.
3. **Approvals & forms** — Route `Event::Approval` directly into `composer.approvals` and send typed `ApprovalAnswer` responses back through `Client::reply`.
4. **Inline review** — Map `ReviewSetupState` directly to `codex::ReviewTarget` and invoke `Client::review`.

> All Phase 2 backend wiring remains deferred until the complete frontend (M4–M6) is manually approved.".into(),
                decision: PlanDecision::Pending,
            },
            TranscriptItem::SystemDivider {
                id: "oc2-div1".into(),
                label: "Turn interrupted".into(),
                detail: Some("Partial streamed response retained".into()),
                tone: DividerTone::Danger,
            },
        ],
    }
}

fn long_scrollable_transcript() -> ThreadTranscript {
    let mut items = Vec::new();
    for turn in 1..=7 {
        items.push(TranscriptItem::UserMessage {
            id: format!("oc3-u{turn}"),
            text: format!(
                "Turn {turn}: Verify virtualized scrolling, bottom anchoring, and Ctrl+F find stepping across long histories."
            ),
            timestamp: Some(format!("10:{:02} PM", turn * 5)),
            attachments: Vec::new(),
        });
        items.push(TranscriptItem::WorkGroup {
            id: format!("oc3-wg{turn}"),
            duration_ms: Some(1200 + turn * 250),
            running: false,
            entries: vec![WorkEntry {
                id: format!("oc3-r{turn}"),
                status: EntryStatus::Completed,
                duration_ms: Some(600),
                kind: WorkEntryKind::Reasoning {
                    summary: format!(
                        "Inspected Inter Variable metrics and scroll viewport offset for turn {turn}."
                    ),
                },
            }],
        });
        items.push(TranscriptItem::AssistantMessage {
            id: format!("oc3-a{turn}"),
            text: format!(
                "Completed check **{turn}/7** for `Inter Variable` glyph metrics and `Geist Mono` alignment. Try pressing `Ctrl+F` and searching for `metrics` or scrolling up to test the floating **Scroll to end** pill."
            ),
            timestamp: Some(format!("10:{:02} PM", turn * 5 + 1)),
            streaming: false,
            interrupted: false,
        });
    }
    ThreadTranscript {
        has_older: true,
        loading_older: false,
        items,
    }
}

fn protocol_inspection_transcript() -> ThreadTranscript {
    ThreadTranscript {
        has_older: false,
        loading_older: false,
        items: vec![
            TranscriptItem::UserMessage {
                id: "rt1-u1".into(),
                text: "Confirm which history pagination method codex-cli 0.172.0 actually implements at runtime.".into(),
                timestamp: Some("9:15 PM".into()),
                attachments: Vec::new(),
            },
            TranscriptItem::SystemDivider {
                id: "rt1-div1".into(),
                label: "Context compacted".into(),
                detail: Some("Earlier schema probe summarized".into()),
                tone: DividerTone::Neutral,
            },
            TranscriptItem::AssistantMessage {
                id: "rt1-a1".into(),
                text: "`thread/items/list` exists in the generated default schema but returns *not supported yet* at runtime in `0.172.0`. Use `thread/turns/list` with `itemsView: \"full\"` in 10-turn pages.".into(),
                timestamp: Some("9:16 PM".into()),
                streaming: false,
                interrupted: false,
            },
        ],
    }
}

fn error_recovery_transcript() -> ThreadTranscript {
    ThreadTranscript {
        has_older: false,
        loading_older: false,
        items: vec![
            TranscriptItem::UserMessage {
                id: "rt2-u1".into(),
                text: "Check what happens when a command emits output larger than the 16 KiB activity cap.".into(),
                timestamp: Some("Yesterday".into()),
                attachments: Vec::new(),
            },
            TranscriptItem::ActivityCard {
                entry: WorkEntry {
                    id: "rt2-cmd1".into(),
                    status: EntryStatus::Failed,
                    duration_ms: Some(10_000),
                    kind: WorkEntryKind::Command {
                        command: "codex app-server --stdio < oversized-probe.jsonl".into(),
                        cwd: Some("C:/dev/codex-runtime".into()),
                        exit_code: Some(1),
                        output: "App Server message exceeded 4 MiB wire-line bound\n… output preview limit reached".into(),
                    },
                },
            },
            TranscriptItem::AssistantMessage {
                id: "rt2-a1".into(),
                text: "The protocol reader enforces the `4 MiB` wire bound before unbounded allocation and surfaces an explicit disconnect notice rather than crashing the UI.".into(),
                timestamp: Some("Yesterday".into()),
                streaming: false,
                interrupted: false,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

        assert_eq!(PreviewScenario::ALL.len(), 5);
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
}
