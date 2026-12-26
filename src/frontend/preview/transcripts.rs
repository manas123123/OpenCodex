//! Deterministic fixture transcript builders for preview scenarios.

use crate::frontend::{
    composer::plan_card::PlanDecision,
    transcript::model::{
        DividerTone, EntryStatus, FileOp, ThreadTranscript, TranscriptItem, WorkEntry,
        WorkEntryKind,
    },
};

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

pub(super) fn rich_showcase_transcript(live: bool) -> ThreadTranscript {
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

pub(super) fn review_and_failure_transcript() -> ThreadTranscript {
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

pub(super) fn long_scrollable_transcript() -> ThreadTranscript {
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

pub(super) fn protocol_inspection_transcript() -> ThreadTranscript {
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

pub(super) fn error_recovery_transcript() -> ThreadTranscript {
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
