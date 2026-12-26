//! Transcript helpers, thread-find actions, composer submission, approvals, plans, and attachments.

use std::time::Duration;

use gpui::{ClipboardItem, Context, Focusable, PathPromptOptions, Window};

use crate::frontend::{
    composer::{
        self,
        model::{
            ActivePlanProgress, AttachmentKind, ComposerPopover, ComposerState, DraftAttachment,
            MAX_ATTACHMENTS, PlanStep, PlanStepStatus, ReviewTargetKind,
        },
        plan_card::PlanDecision,
    },
    preview::older_fixture_items,
    state::ThreadStatus,
    transcript::model::{
        DividerTone, EntryStatus, ThreadTranscript, TranscriptItem, WorkEntry, WorkEntryKind,
    },
};

use super::{AppShell, BackendPort, slot_count_for};

impl AppShell {
    pub(crate) fn active_transcript(&self) -> Option<&ThreadTranscript> {
        let id = self.state.selected_thread.as_deref()?;
        self.state.transcripts.get(id)
    }

    pub(super) fn sync_transcript_list(&mut self) {
        let slots = self.active_transcript().map_or(0, slot_count_for);
        self.transcript_nav.cancel_jump();
        self.transcript_list.reset(slots);
        if slots > 0 {
            self.transcript_list.scroll_to_reveal_item(slots - 1);
        }
        self.rebuild_transcript_prompts();
        self.recompute_thread_find(false);
    }

    pub(crate) fn copy_text_with_feedback(
        &mut self,
        id: String,
        text: String,
        cx: &mut Context<Self>,
    ) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.transcript_view.copied_id = Some(id.clone());
        let timer = cx.background_executor().timer(Duration::from_millis(1200));
        self.copy_reset_task = Some(cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |this, cx| {
                if this.transcript_view.copied_id.as_deref() == Some(id.as_str()) {
                    this.transcript_view.copied_id = None;
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    pub(crate) fn load_older_turns(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.backend, BackendPort::Preview) {
            return;
        }
        let Some(thread_id) = self.state.selected_thread.clone() else {
            return;
        };
        let older = older_fixture_items(&thread_id);
        let added = older.len();
        if let Some(transcript) = self.state.transcripts.get_mut(&thread_id) {
            if !transcript.has_older {
                return;
            }
            let prev_top = self.transcript_list.logical_scroll_top();
            let mut next = older;
            next.append(&mut transcript.items);
            transcript.items = next;
            transcript.has_older = false;
            transcript.loading_older = false;
            // Remove the "Load older" header slot (index 0) and insert the prepended turns
            // while keeping the reader's scroll anchor on the exact same item.
            self.transcript_list.splice(0..1, added);
            let shifted = gpui::ListOffset {
                item_ix: prev_top.item_ix.saturating_add(added.saturating_sub(1)),
                offset_in_item: prev_top.offset_in_item,
            };
            self.transcript_list.scroll_to(shifted);
            self.recompute_thread_find(false);
        }
        self.rebuild_transcript_prompts();
        cx.notify();
    }

    pub(super) fn open_thread_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_transcript().is_none() || self.state.route.is_utility() {
            return;
        }
        self.transcript_view.find.open = true;
        let current = self.transcript_view.find.query.clone();
        self.find_input
            .update(cx, |input, cx| input.set_value_selected(current, cx));
        self.find_input.focus_handle(cx).focus(window, cx);
        self.recompute_thread_find(true);
        cx.notify();
    }

    pub(crate) fn close_thread_find(&mut self, cx: &mut Context<Self>) {
        self.transcript_view.find.open = false;
        cx.notify();
    }

    pub(super) fn recompute_thread_find(&mut self, reveal_active: bool) {
        let Some(id) = self.state.selected_thread.as_deref() else {
            self.transcript_view.find.matched_indices.clear();
            return;
        };
        let Some(transcript) = self.state.transcripts.get(id) else {
            self.transcript_view.find.matched_indices.clear();
            return;
        };
        let has_older_slot = transcript.has_older || transcript.loading_older;
        self.transcript_view.find.recompute(&transcript.items);
        if reveal_active && let Some(item_ix) = self.transcript_view.find.active_item_index() {
            let slot_ix = item_ix + usize::from(has_older_slot);
            self.transcript_list.scroll_to_reveal_item(slot_ix);
        }
    }

    pub(crate) fn step_thread_find(&mut self, delta: isize, cx: &mut Context<Self>) {
        let has_older_slot = self
            .active_transcript()
            .is_some_and(|t| t.has_older || t.loading_older);
        if let Some(item_ix) = self.transcript_view.find.step(delta) {
            let slot_ix = item_ix + usize::from(has_older_slot);
            self.transcript_list.scroll_to_reveal_item(slot_ix);
        }
        cx.notify();
    }

    pub(crate) fn is_active_turn_running(&self) -> bool {
        self.active_transcript().is_some_and(|t| {
            t.items.iter().any(|item| {
                matches!(
                    item,
                    TranscriptItem::AssistantMessage {
                        streaming: true,
                        ..
                    } | TranscriptItem::WorkGroup { running: true, .. }
                )
            })
        })
    }

    pub(super) fn sync_composer_editor_for_active_thread(&mut self, cx: &mut Context<Self>) {
        let key = ComposerState::draft_key(self.state.selected_thread.as_deref());
        let connected = self.state.connection.is_connected();
        let approval = self.composer.approvals.get(&key);

        let (text, placeholder, disabled) = if !connected {
            (
                self.composer.draft(&key).text,
                "Reconnect to Codex to send a message".to_owned(),
                true,
            )
        } else if let Some(req) = approval {
            if let Some(q) = req.active_question() {
                let custom = req
                    .active_draft()
                    .map(|d| d.custom_text.clone())
                    .unwrap_or_default();
                let ph = if !q.free_text {
                    "Choose an option above"
                } else if q.options.is_empty() {
                    "Type your answer"
                } else {
                    "Type your own answer, or leave blank to use the selected option"
                };
                (custom, ph.to_owned(), !q.free_text || req.responding)
            } else {
                (
                    self.composer.draft(&key).text,
                    "Send feedback to decline this request".to_owned(),
                    req.responding,
                )
            }
        } else {
            let ph = if self.is_active_turn_running() {
                "Send a follow-up to steer Codex..."
            } else {
                "Ask anything..."
            };
            (self.composer.draft(&key).text, ph.to_owned(), false)
        };

        let enter_sends = self.composer.enter_sends;
        self.composer_editor.update(cx, |editor, cx| {
            editor.set_placeholder(placeholder);
            editor.set_disabled(disabled);
            editor.set_enter_sends(enter_sends);
            editor.set_value(text, cx);
        });
    }

    pub(super) fn on_composer_text_changed(&mut self, text: String, cx: &mut Context<Self>) {
        let key = ComposerState::draft_key(self.state.selected_thread.as_deref());
        if let Some(req) = self.composer.approvals.get_mut(&key)
            && let Some(q_id) = req.active_question().map(|q| q.id.clone())
        {
            req.set_custom_answer(&q_id, text);
            cx.notify();
            return;
        }
        let has_content = {
            let draft = self.composer.draft_mut(&key);
            draft.text = text;
            draft.has_content()
        };
        if let Some(thread_id) = self.state.selected_thread.as_deref()
            && let Some(meta) = self.state.thread_meta.get_mut(thread_id)
        {
            meta.has_draft = has_content;
        }
        cx.notify();
    }

    pub(crate) fn toggle_composer_popover(
        &mut self,
        popover: ComposerPopover,
        cx: &mut Context<Self>,
    ) {
        if self.composer.active_popover == Some(popover) {
            self.composer.active_popover = None;
            self.composer.preview_access_hover = None;
        } else {
            self.close_popovers();
            self.composer.active_popover = Some(popover);
        }
        cx.notify();
    }

    pub(crate) fn apply_hero_suggestion(
        &mut self,
        prompt: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = ComposerState::draft_key(self.state.selected_thread.as_deref());
        self.composer.draft_mut(&key).text = prompt;
        self.sync_composer_editor_for_active_thread(cx);
        self.composer_editor.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    pub(crate) fn trigger_attach_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = ComposerState::draft_key(self.state.selected_thread.as_deref());
        self.composer.inline_notice = None;
        if matches!(self.backend, BackendPort::Preview) {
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
            let idx = self.composer.sample_attachment_seq % SAMPLES.len();
            self.composer.sample_attachment_seq += 1;
            let (name, mime, size_bytes, kind) = SAMPLES[idx];
            let att = DraftAttachment {
                id: format!("sample-att-{}", self.composer.sample_attachment_seq),
                name: name.into(),
                mime: mime.into(),
                size_bytes,
                kind,
                path: None,
                preview_caption: Some("Preview fixture attachment".into()),
            };
            if let Err(err) = self.composer.draft_mut(&key).try_add_attachment(att) {
                self.composer.inline_notice = Some(err);
            }
            cx.notify();
            return;
        }

        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Attach images".into()),
        });
        let entity = cx.weak_entity();
        window
            .spawn(cx, async move |cx| {
                let result = picker.await;
                let _ = cx.update(|_, cx| {
                    entity.update(cx, |this, cx| {
                        if let Ok(Ok(Some(paths))) = result {
                            for path in paths.into_iter().take(MAX_ATTACHMENTS) {
                                let name = path
                                    .file_name()
                                    .map(|n| n.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| "attachment".into());
                                let size_bytes = std::fs::metadata(&path)
                                    .map(|m| m.len() as usize)
                                    .unwrap_or(0);
                                let att = DraftAttachment {
                                    id: format!("file-{}", this.composer.sample_attachment_seq),
                                    name,
                                    mime: "application/octet-stream".into(),
                                    size_bytes,
                                    kind: AttachmentKind::Image,
                                    path: Some(path),
                                    preview_caption: None,
                                };
                                this.composer.sample_attachment_seq += 1;
                                if let Err(err) =
                                    this.composer.draft_mut(&key).try_add_attachment(att)
                                {
                                    this.composer.inline_notice = Some(err);
                                    break;
                                }
                            }
                            cx.notify();
                        }
                    })
                });
            })
            .detach();
    }

    pub(crate) fn toggle_review_setup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.composer.active_popover = None;
        self.composer.review.open = !self.composer.review.open;
        if self.composer.review.open && self.composer.review.target.needs_argument() {
            let ph = self.composer.review.target.placeholder();
            self.review_arg_input
                .update(cx, |i, _| i.set_placeholder(ph));
            self.review_arg_input.focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    pub(crate) fn select_review_target(
        &mut self,
        kind: ReviewTargetKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.composer.review.target = kind;
        let ph = kind.placeholder();
        self.review_arg_input.update(cx, |i, cx| {
            i.set_placeholder(ph);
            i.clear(cx);
        });
        self.composer.review.argument.clear();
        if kind.needs_argument() {
            self.review_arg_input.focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    pub(crate) fn submit_inline_review(&mut self, cx: &mut Context<Self>) {
        if !self.composer.review.can_start() {
            return;
        }
        let target_label = self.composer.review.summary_label();
        self.composer.review.open = false;
        self.composer.review.argument.clear();
        self.review_arg_input.update(cx, |i, cx| i.clear(cx));

        if !matches!(self.backend, BackendPort::Preview) {
            self.state.notice =
                Some("Inline review connects to codex app-server in Phase 2.".into());
            cx.notify();
            return;
        }

        let thread_id = self.ensure_preview_thread("Inline code review", cx);
        self.preview_turn_seq += 1;
        let seq = self.preview_turn_seq;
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
        if let Some(t) = self.state.transcripts.get_mut(&thread_id) {
            self.transcript_view.mark_recent(entry.id.clone());
            t.items.push(TranscriptItem::ActivityCard { entry });
        }
        self.sync_transcript_list();
        self.sync_composer_editor_for_active_thread(cx);
        cx.notify();
    }

    pub(crate) fn select_pending_question_option(
        &mut self,
        thread_key: &str,
        question_id: &str,
        option_val: &str,
        cx: &mut Context<Self>,
    ) {
        let auto_advance = if let Some(req) = self.composer.approvals.get_mut(thread_key) {
            let is_single = req
                .questions
                .iter()
                .find(|q| q.id == question_id)
                .is_some_and(|q| !q.multi_select);
            req.toggle_option(question_id, option_val);
            is_single && !req.is_last_question()
        } else {
            false
        };
        if auto_advance && let Some(req) = self.composer.approvals.get_mut(thread_key) {
            req.question_index += 1;
        }
        self.sync_composer_editor_for_active_thread(cx);
        cx.notify();
    }

    pub(super) fn trigger_pending_question_shortcut(
        &mut self,
        opt_idx: usize,
        cx: &mut Context<Self>,
    ) {
        let key = ComposerState::draft_key(self.state.selected_thread.as_deref());
        let picked = self.composer.approvals.get(&key).and_then(|req| {
            let q = req.active_question()?;
            let opt = q.options.get(opt_idx)?;
            Some((q.id.clone(), opt.value.clone()))
        });
        if let Some((q_id, val)) = picked {
            self.select_pending_question_option(&key, &q_id, &val, cx);
        }
    }

    pub(crate) fn step_pending_question(
        &mut self,
        thread_key: &str,
        delta: isize,
        cx: &mut Context<Self>,
    ) {
        if let Some(req) = self.composer.approvals.get_mut(thread_key) {
            let max_idx = req.questions.len().saturating_sub(1);
            let next = (req.question_index as isize + delta).clamp(0, max_idx as isize) as usize;
            req.question_index = next;
            req.validation_error = None;
        }
        self.sync_composer_editor_for_active_thread(cx);
        cx.notify();
    }

    pub(crate) fn submit_pending_questions(&mut self, thread_key: &str, cx: &mut Context<Self>) {
        let result = self
            .composer
            .approvals
            .get_mut(thread_key)
            .map(|req| req.collect_validated_answers());

        let Some(Ok(answers)) = result else {
            self.sync_composer_editor_for_active_thread(cx);
            cx.notify();
            return;
        };

        self.composer.approvals.remove(thread_key);
        if matches!(self.backend, BackendPort::Preview) {
            self.preview_turn_seq += 1;
            let seq = self.preview_turn_seq;
            let detail = answers
                .iter()
                .map(|(h, a)| format!("{h}: {a}"))
                .collect::<Vec<_>>()
                .join("\n");
            if let Some(t) = self.state.transcripts.get_mut(thread_key) {
                let entry_id = format!("prev-q-ans-{seq}");
                self.transcript_view.mark_recent(entry_id.clone());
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
            if let Some(meta) = self.state.thread_meta.get_mut(thread_key) {
                meta.status = ThreadStatus::Settled;
            }
            self.sync_transcript_list();
        }
        self.sync_composer_editor_for_active_thread(cx);
        cx.notify();
    }

    pub(crate) fn respond_to_approval(
        &mut self,
        thread_key: &str,
        decision: &str,
        cx: &mut Context<Self>,
    ) {
        self.composer.active_popover = None;
        let Some(req) = self.composer.approvals.remove(thread_key) else {
            return;
        };

        if !matches!(self.backend, BackendPort::Preview) {
            self.state.notice =
                Some("Live approval replies connect to codex app-server in Phase 2.".into());
            self.sync_composer_editor_for_active_thread(cx);
            cx.notify();
            return;
        }

        self.preview_turn_seq += 1;
        let seq = self.preview_turn_seq;
        if let Some(t) = self.state.transcripts.get_mut(thread_key) {
            match decision {
                "accept" | "acceptForSession" => {
                    let entry_id = format!("prev-appr-{seq}");
                    self.transcript_view.mark_recent(entry_id.clone());
                    t.items.push(TranscriptItem::ActivityCard {
                        entry: WorkEntry {
                            id: entry_id,
                            status: EntryStatus::Completed,
                            duration_ms: Some(1120),
                            kind: WorkEntryKind::Command {
                                command: req.title.clone(),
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
                    self.transcript_view.mark_recent(div_id.clone());
                    t.items.push(TranscriptItem::SystemDivider {
                        id: div_id,
                        label: if decision == "cancel" {
                            "Approval cancelled".into()
                        } else {
                            "Approval declined".into()
                        },
                        detail: Some(req.title),
                        tone: DividerTone::Danger,
                    });
                }
            }
        }
        if let Some(meta) = self.state.thread_meta.get_mut(thread_key) {
            meta.status = ThreadStatus::Settled;
        }
        self.sync_transcript_list();
        self.sync_composer_editor_for_active_thread(cx);
        cx.notify();
    }

    pub(crate) fn resolve_proposed_plan(
        &mut self,
        plan_id: &str,
        decision: PlanDecision,
        cx: &mut Context<Self>,
    ) {
        let Some(thread_id) = self.state.selected_thread.clone() else {
            return;
        };
        if let Some(transcript) = self.state.transcripts.get_mut(&thread_id) {
            for item in &mut transcript.items {
                if let TranscriptItem::ProposedPlan {
                    id, decision: slot, ..
                } = item
                    && id == plan_id
                {
                    *slot = decision;
                }
            }
            if matches!(self.backend, BackendPort::Preview) {
                if decision == PlanDecision::Approved {
                    self.composer.active_plans.insert(
                        thread_id.clone(),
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
                    self.composer.active_plans.remove(&thread_id);
                }
            }
        }
        cx.notify();
    }

    pub(crate) fn interrupt_active_turn(&mut self, cx: &mut Context<Self>) {
        self.preview_stream_task = None;
        let Some(thread_id) = self.state.selected_thread.clone() else {
            return;
        };
        if !matches!(self.backend, BackendPort::Preview) {
            self.state.notice =
                Some("Turn interrupt connects to codex app-server in Phase 2.".into());
            cx.notify();
            return;
        }
        self.preview_turn_seq += 1;
        let seq = self.preview_turn_seq;
        if let Some(transcript) = self.state.transcripts.get_mut(&thread_id) {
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
            self.transcript_view.mark_recent(div_id.clone());
            transcript.items.push(TranscriptItem::SystemDivider {
                id: div_id,
                label: "Turn interrupted".into(),
                detail: Some("Stopped from composer".into()),
                tone: DividerTone::Danger,
            });
        }
        if let Some(meta) = self.state.thread_meta.get_mut(&thread_id) {
            meta.status = ThreadStatus::Settled;
        }
        self.sync_transcript_list();
        self.sync_composer_editor_for_active_thread(cx);
        cx.notify();
    }

    pub(crate) fn submit_composer(&mut self, cx: &mut Context<Self>) {
        if !self.state.connection.is_connected() {
            return;
        }
        let key = ComposerState::draft_key(self.state.selected_thread.as_deref());

        // 1. Active question flow: Enter advances or submits validated answers.
        if let Some(req) = self.composer.approvals.get(&key)
            && req.is_question_flow()
        {
            if req.is_last_question() {
                self.submit_pending_questions(&key, cx);
            } else if req.can_advance_current() {
                self.step_pending_question(&key, 1, cx);
            }
            return;
        }

        let draft = self.composer.draft(&key);
        if !draft.has_content() || draft.exceeds_prompt_limit() {
            return;
        }

        if !matches!(self.backend, BackendPort::Preview) {
            self.state.notice =
                Some("Live prompt submission connects to codex app-server in Phase 2.".into());
            cx.notify();
            return;
        }

        let prompt_text = draft.text.trim().to_owned();
        let attachment_names: Vec<String> =
            draft.attachments.iter().map(|a| a.name.clone()).collect();

        // Clear the active draft before mutating the thread.
        self.composer.drafts.remove(&key);
        self.composer.inline_notice = None;
        self.composer.active_popover = None;

        // 2. If a non-question approval is pending, submitting text declines with feedback.
        if let Some(req) = self.composer.approvals.remove(&key) {
            self.preview_turn_seq += 1;
            let seq = self.preview_turn_seq;
            if let Some(t) = self.state.transcripts.get_mut(&key) {
                let div_id = format!("prev-decl-fb-{seq}");
                let user_id = format!("prev-u-{seq}");
                self.transcript_view.mark_recent(div_id.clone());
                self.transcript_view.mark_recent(user_id.clone());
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
            if let Some(meta) = self.state.thread_meta.get_mut(&key) {
                meta.status = ThreadStatus::Settled;
                meta.has_draft = false;
            }
            self.sync_transcript_list();
            self.sync_composer_editor_for_active_thread(cx);
            cx.notify();
            return;
        }

        // 3. Normal send or Steer (creating a new thread if submitted from DraftHero).
        let is_steer = self.is_active_turn_running();
        let thread_id = self.ensure_preview_thread(&prompt_text, cx);
        self.preview_turn_seq += 1;
        let seq = self.preview_turn_seq;
        let assistant_id = format!("prev-a-{seq}");
        let model_name = self
            .composer
            .active_model()
            .map_or("GPT-5.4", |m| m.short_name.as_str())
            .to_owned();
        let effort = self.composer.selected_effort.clone();
        let access_label = composer::model::access_descriptor(self.composer.access).label;

        if let Some(t) = self.state.transcripts.get_mut(&thread_id) {
            // Settle any previous running indicator when steering.
            if is_steer {
                for item in &mut t.items {
                    if let TranscriptItem::AssistantMessage { streaming, .. } = item {
                        *streaming = false;
                    }
                }
            }
            let user_id = format!("prev-u-{seq}");
            self.transcript_view.mark_recent(user_id.clone());
            self.transcript_view.mark_recent(assistant_id.clone());
            t.items.push(TranscriptItem::UserMessage {
                id: user_id,
                text: prompt_text.clone(),
                timestamp: Some("Just now".into()),
                attachments: attachment_names,
            });
            t.items.push(TranscriptItem::AssistantMessage {
                id: assistant_id.clone(),
                text: if is_steer {
                    format!(
                        "Steering active turn with **{model_name}** (`{effort}`, {access_label})…"
                    )
                } else {
                    format!("Working with **{model_name}** (`{effort}`, {access_label})…")
                },
                timestamp: None,
                streaming: true,
                interrupted: false,
            });
        }
        if let Some(meta) = self.state.thread_meta.get_mut(&thread_id) {
            meta.status = ThreadStatus::Working;
            meta.relative_time = Some("now".into());
            meta.has_draft = false;
        }

        self.sync_transcript_list();
        self.sync_composer_editor_for_active_thread(cx);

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

        let target_thread = thread_id.clone();
        let target_msg = assistant_id.clone();
        self.preview_stream_task = Some(cx.spawn(async move |this, cx| {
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
}
