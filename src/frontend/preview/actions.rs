//! Isolated in-memory preview action simulations.
//!
//! All fabricated transcript items, simulated approvals, streaming chunks,
//! terminal commands, and fixture refreshes live here so production action
//! handlers in `shell/` never construct or depend on preview fixtures.

use std::{path::PathBuf, time::Duration};

use gpui::{Context, ListOffset};

use crate::{
    codex::{Event, ThreadSummary},
    frontend::{
        composer::{
            self,
            model::{
                ActivePlanProgress, AttachmentKind, DraftAttachment, PlanStep, PlanStepStatus,
            },
            plan_card::PlanDecision,
        },
        overlays::{ToastQueue, ToastTone},
        panels::run_preview_command,
        preview::{
            PreviewScenario, build_scenario_state, older_fixture_items, populate_composer_fixtures,
            populate_extensions_fixtures, populate_usage_fixtures,
        },
        shell::AppShell,
        state::{ThreadMeta, ThreadStatus},
        transcript::model::{
            DividerTone, EntryStatus, ThreadTranscript, TranscriptItem, TranscriptViewState,
            WorkEntry, WorkEntryKind,
        },
    },
};

/// Creates a new in-memory preview thread if no thread is currently selected.
pub(crate) fn ensure_preview_thread(shell: &mut AppShell, title_seed: &str) -> String {
    if let Some(existing) = shell.state.selected_thread.clone() {
        return existing;
    }
    shell.preview_turn_seq += 1;
    let id = format!("prev-new-{}", shell.preview_turn_seq);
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
    let cwd = shell.state.active_project_path().map(ToOwned::to_owned);
    shell.state.threads.insert(
        0,
        ThreadSummary {
            id: id.clone(),
            title,
            cwd,
        },
    );
    shell.state.thread_meta.insert(
        id.clone(),
        ThreadMeta {
            status: ThreadStatus::Working,
            relative_time: Some("now".into()),
            branch: Some("feat/gpui-frontend-rewrite".into()),
            has_draft: false,
        },
    );
    shell
        .state
        .transcripts
        .insert(id.clone(), ThreadTranscript::default());
    shell.state.navigate_to(Some(id.clone()));
    id
}

pub(crate) fn load_older_turns(shell: &mut AppShell, cx: &mut Context<AppShell>) {
    let Some(thread_id) = shell.state.selected_thread.clone() else {
        return;
    };
    let older = older_fixture_items(&thread_id);
    let added = older.len();
    if let Some(transcript) = shell.state.transcripts.get_mut(&thread_id) {
        if !transcript.has_older {
            return;
        }
        let prev_top = shell.transcript_list.logical_scroll_top();
        let mut next = older;
        next.append(&mut transcript.items);
        transcript.items = next;
        transcript.has_older = false;
        transcript.loading_older = false;
        // Remove the "Load older" header slot (index 0) and insert the prepended turns
        // while keeping the reader's scroll anchor on the exact same item.
        shell.transcript_list.splice(0..1, added);
        let shifted = ListOffset {
            item_ix: prev_top.item_ix.saturating_add(added.saturating_sub(1)),
            offset_in_item: prev_top.offset_in_item,
        };
        shell.transcript_list.scroll_to(shifted);
        shell.recompute_thread_find(false);
    }
    shell.rebuild_transcript_prompts();
    cx.notify();
}

pub(crate) fn attach_preview_file(shell: &mut AppShell, key: &str, cx: &mut Context<AppShell>) {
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
    let idx = shell.composer.sample_attachment_seq % SAMPLES.len();
    shell.composer.sample_attachment_seq += 1;
    let (name, mime, size_bytes, kind) = SAMPLES[idx];
    let att = DraftAttachment {
        id: format!("sample-att-{}", shell.composer.sample_attachment_seq),
        name: name.into(),
        mime: mime.into(),
        size_bytes,
        kind,
        path: None,
        preview_caption: Some("Preview fixture attachment".into()),
    };
    if let Err(err) = shell.composer.draft_mut(key).try_add_attachment(att) {
        shell.composer.inline_notice = Some(err);
    }
    cx.notify();
}

pub(crate) fn submit_inline_review(
    shell: &mut AppShell,
    target_label: String,
    cx: &mut Context<AppShell>,
) {
    let thread_id = ensure_preview_thread(shell, "Inline code review");
    shell.preview_turn_seq += 1;
    let seq = shell.preview_turn_seq;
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
    if let Some(t) = shell.state.transcripts.get_mut(&thread_id) {
        shell.transcript_view.mark_recent(entry.id.clone());
        t.items.push(TranscriptItem::ActivityCard { entry });
    }
    shell.sync_transcript_list();
    shell.sync_composer_editor_for_active_thread(cx);
    cx.notify();
}

pub(crate) fn submit_pending_questions(
    shell: &mut AppShell,
    thread_key: &str,
    answers: Vec<(String, String)>,
    cx: &mut Context<AppShell>,
) {
    shell.preview_turn_seq += 1;
    let seq = shell.preview_turn_seq;
    let detail = answers
        .iter()
        .map(|(h, a)| format!("{h}: {a}"))
        .collect::<Vec<_>>()
        .join("\n");
    if let Some(t) = shell.state.transcripts.get_mut(thread_key) {
        let entry_id = format!("prev-q-ans-{seq}");
        shell.transcript_view.mark_recent(entry_id.clone());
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
    if let Some(meta) = shell.state.thread_meta.get_mut(thread_key) {
        meta.status = ThreadStatus::Settled;
    }
    shell.sync_transcript_list();
    shell.sync_composer_editor_for_active_thread(cx);
    cx.notify();
}

pub(crate) fn respond_to_approval(
    shell: &mut AppShell,
    thread_key: &str,
    title: String,
    decision: &str,
    cx: &mut Context<AppShell>,
) {
    shell.preview_turn_seq += 1;
    let seq = shell.preview_turn_seq;
    if let Some(t) = shell.state.transcripts.get_mut(thread_key) {
        match decision {
            "accept" | "acceptForSession" => {
                let entry_id = format!("prev-appr-{seq}");
                shell.transcript_view.mark_recent(entry_id.clone());
                t.items.push(TranscriptItem::ActivityCard {
                    entry: WorkEntry {
                        id: entry_id,
                        status: EntryStatus::Completed,
                        duration_ms: Some(1120),
                        kind: WorkEntryKind::Command {
                            command: title,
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
                shell.transcript_view.mark_recent(div_id.clone());
                t.items.push(TranscriptItem::SystemDivider {
                    id: div_id,
                    label: if decision == "cancel" {
                        "Approval cancelled".into()
                    } else {
                        "Approval declined".into()
                    },
                    detail: Some(title),
                    tone: DividerTone::Danger,
                });
            }
        }
    }
    if let Some(meta) = shell.state.thread_meta.get_mut(thread_key) {
        meta.status = ThreadStatus::Settled;
    }
    shell.sync_transcript_list();
    shell.sync_composer_editor_for_active_thread(cx);
    cx.notify();
}

pub(crate) fn resolve_proposed_plan(shell: &mut AppShell, thread_id: &str, decision: PlanDecision) {
    if decision == PlanDecision::Approved {
        shell.composer.active_plans.insert(
            thread_id.to_owned(),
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
        shell.composer.active_plans.remove(thread_id);
    }
}

pub(crate) fn interrupt_active_turn(
    shell: &mut AppShell,
    thread_id: &str,
    cx: &mut Context<AppShell>,
) {
    shell.preview_turn_seq += 1;
    let seq = shell.preview_turn_seq;
    if let Some(transcript) = shell.state.transcripts.get_mut(thread_id) {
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
        shell.transcript_view.mark_recent(div_id.clone());
        transcript.items.push(TranscriptItem::SystemDivider {
            id: div_id,
            label: "Turn interrupted".into(),
            detail: Some("Stopped from composer".into()),
            tone: DividerTone::Danger,
        });
    }
    if let Some(meta) = shell.state.thread_meta.get_mut(thread_id) {
        meta.status = ThreadStatus::Settled;
    }
    shell.sync_transcript_list();
    shell.sync_composer_editor_for_active_thread(cx);
    cx.notify();
}

pub(crate) fn submit_composer(
    shell: &mut AppShell,
    key: &str,
    prompt_text: String,
    attachment_names: Vec<String>,
    cx: &mut Context<AppShell>,
) {
    // Clear the active draft before mutating the thread.
    shell.composer.drafts.remove(key);
    shell.composer.inline_notice = None;
    shell.composer.active_popover = None;

    // If a non-question approval is pending, submitting text declines with feedback.
    if let Some(req) = shell.composer.approvals.remove(key) {
        shell.preview_turn_seq += 1;
        let seq = shell.preview_turn_seq;
        if let Some(t) = shell.state.transcripts.get_mut(key) {
            let div_id = format!("prev-decl-fb-{seq}");
            let user_id = format!("prev-u-{seq}");
            shell.transcript_view.mark_recent(div_id.clone());
            shell.transcript_view.mark_recent(user_id.clone());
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
        if let Some(meta) = shell.state.thread_meta.get_mut(key) {
            meta.status = ThreadStatus::Settled;
            meta.has_draft = false;
        }
        shell.sync_transcript_list();
        shell.sync_composer_editor_for_active_thread(cx);
        cx.notify();
        return;
    }

    // Normal send or Steer (creating a new thread if submitted from DraftHero).
    let is_steer = shell.is_active_turn_running();
    let thread_id = ensure_preview_thread(shell, &prompt_text);
    shell.preview_turn_seq += 1;
    let seq = shell.preview_turn_seq;
    let assistant_id = format!("prev-a-{seq}");
    let model_name = shell
        .composer
        .active_model()
        .map_or("GPT-5.4", |m| m.short_name.as_str())
        .to_owned();
    let effort = shell.composer.selected_effort.clone();
    let access_label = composer::model::access_descriptor(shell.composer.access).label;

    if let Some(t) = shell.state.transcripts.get_mut(&thread_id) {
        if is_steer {
            for item in &mut t.items {
                if let TranscriptItem::AssistantMessage { streaming, .. } = item {
                    *streaming = false;
                }
            }
        }
        let user_id = format!("prev-u-{seq}");
        shell.transcript_view.mark_recent(user_id.clone());
        shell.transcript_view.mark_recent(assistant_id.clone());
        t.items.push(TranscriptItem::UserMessage {
            id: user_id,
            text: prompt_text.clone(),
            timestamp: Some("Just now".into()),
            attachments: attachment_names,
        });
        t.items.push(TranscriptItem::AssistantMessage {
            id: assistant_id.clone(),
            text: if is_steer {
                format!("Steering active turn with **{model_name}** (`{effort}`, {access_label})…")
            } else {
                format!("Working with **{model_name}** (`{effort}`, {access_label})…")
            },
            timestamp: None,
            streaming: true,
            interrupted: false,
        });
    }
    if let Some(meta) = shell.state.thread_meta.get_mut(&thread_id) {
        meta.status = ThreadStatus::Working;
        meta.relative_time = Some("now".into());
        meta.has_draft = false;
    }

    shell.sync_transcript_list();
    shell.sync_composer_editor_for_active_thread(cx);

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

    let target_thread = thread_id;
    let target_msg = assistant_id;
    shell.preview_stream_task = Some(cx.spawn(async move |this, cx| {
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

pub(crate) fn submit_terminal_command(shell: &mut AppShell, cmd: &str) {
    if let Some(tab) = shell.terminal.active_tab_mut() {
        run_preview_command(tab, cmd);
    }
}

pub(crate) fn refresh_extensions(
    shell: &mut AppShell,
    scenario: PreviewScenario,
    cx: &mut Context<AppShell>,
) {
    populate_extensions_fixtures(scenario, &mut shell.extensions);
    shell.push_toast(
        ToastTone::Success,
        "Extensions refreshed",
        Some("Loaded preview Skills, Plugins, and MCP fixtures.".into()),
        cx,
    );
}

pub(crate) fn refresh_usage(
    shell: &mut AppShell,
    scenario: PreviewScenario,
    cx: &mut Context<AppShell>,
) {
    populate_usage_fixtures(scenario, &mut shell.usage);
    shell.usage.last_refreshed = "Refreshed just now (preview)".into();
    shell.push_toast(ToastTone::Success, "Usage telemetry refreshed", None, cx);
}

pub(crate) fn switch_scenario(
    shell: &mut AppShell,
    scenario: PreviewScenario,
    cx: &mut Context<AppShell>,
) {
    shell.preview_stream_task = None;
    shell.preview_scenario = Some(scenario);
    shell.state = build_scenario_state(scenario, shell.state.prefs.clone());
    populate_composer_fixtures(scenario, &mut shell.composer);
    populate_usage_fixtures(scenario, &mut shell.usage);
    populate_extensions_fixtures(scenario, &mut shell.extensions);
    shell.transcript_view = TranscriptViewState::default();
    shell.renaming_thread = None;
    shell.confirm_dialog = None;
    shell.shortcuts_open = false;
    shell.toasts = ToastQueue::default();
    if scenario == PreviewScenario::Showcase {
        shell.right_panel.open = true;
        shell.terminal.open = true;
        if let Some(tab) = shell.terminal.active_tab_mut() {
            tab.lines.clear();
            run_preview_command(tab, "git status");
            run_preview_command(tab, "cargo test");
        }
    } else if matches!(
        scenario,
        PreviewScenario::Empty | PreviewScenario::Disconnected
    ) {
        shell.right_panel.open = false;
        shell.terminal.open = false;
    }
    if scenario == PreviewScenario::Onboarding {
        shell.onboarding = crate::frontend::onboarding::OnboardingState::new_onboarding_preview(
            crate::frontend::onboarding::OnboardingStep::AuthRequired,
        );
    } else {
        shell.onboarding = crate::frontend::onboarding::OnboardingState::new_ready_preview();
    }
    shell.sync_panel_mounts(cx);
    shell.close_popovers();
    shell.search_input.update(cx, |i, cx| i.clear(cx));
    shell.find_input.update(cx, |i, cx| i.clear(cx));
    shell.review_arg_input.update(cx, |i, cx| i.clear(cx));
    shell.sync_transcript_list();
    shell.sync_composer_editor_for_active_thread(cx);
    shell.push_toast(
        ToastTone::Info,
        format!("Preview: {}", scenario.label()),
        None,
        cx,
    );
    cx.notify();
}

pub(crate) fn commit_rename(
    shell: &mut AppShell,
    id: String,
    title: String,
    cx: &mut Context<AppShell>,
) {
    shell.state.apply_event(Event::ThreadRenamed {
        id,
        name: title.clone(),
    });
    shell.push_toast(ToastTone::Success, "Thread renamed", Some(title), cx);
}

pub(crate) fn archive_thread(shell: &mut AppShell, id: String, cx: &mut Context<AppShell>) {
    shell.state.apply_event(Event::ThreadArchived(id));
    shell.sync_transcript_list();
    shell.push_toast(
        ToastTone::Info,
        "Thread archived",
        Some("Removed from preview sidebar.".into()),
        cx,
    );
}

pub(crate) fn add_project(shell: &mut AppShell, cx: &mut Context<AppShell>) {
    let idx = shell.state.prefs.projects.len() + 1;
    let sample = PathBuf::from(format!("C:/dev/preview-project-{idx}"));
    shell.state.add_project(sample);
    shell.state.notice = Some("Added preview project folder (fixture only)".into());
    shell.sync_transcript_list();
    cx.notify();
}
