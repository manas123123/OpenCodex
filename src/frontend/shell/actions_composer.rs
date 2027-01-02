//! Transcript helpers, thread-find actions, composer submission, approvals, plans, and attachments.

use std::time::Duration;

use gpui::{ClipboardItem, Context, Focusable, PathPromptOptions, Window};

use crate::{
    codex::{
        ApprovalAnswer, ImageAttachment, MAX_IMAGE_BYTES, ModelSettings, Prompt, ReviewTarget,
    },
    frontend::{
        composer::{
            model::{
                AttachmentKind, ComposerPopover, ComposerState, DraftAttachment, MAX_ATTACHMENTS,
                ReviewTargetKind,
            },
            plan_card::PlanDecision,
        },
        preview,
        transcript::model::{ThreadTranscript, TranscriptItem},
    },
};

use super::{AppShell, BackendPort, slot_count_for};

impl AppShell {
    pub(crate) fn active_transcript(&self) -> Option<&ThreadTranscript> {
        let id = self.state.selected_thread.as_deref()?;
        self.state.transcripts.get(id)
    }

    pub(crate) fn sync_transcript_list(&mut self) {
        let slots = self.active_transcript().map_or(0, slot_count_for);
        self.transcript_nav.cancel_jump();
        self.transcript_list.reset(slots);
        self.transcript_list.set_follow_mode(gpui::FollowMode::Tail);
        if slots > 0 {
            self.transcript_list.scroll_to_reveal_item(slots - 1);
        }
        self.rebuild_transcript_prompts();
        self.recompute_thread_find(false);
    }

    /// Updates transcript slot count during streaming without forcing the user back
    /// to the bottom if they scrolled upward to read earlier messages.
    /// Does not rebuild the turn prompt rail when slot count is unchanged (e.g.
    /// assistant `Event::Delta` text appends), preventing per-token hover resets.
    pub(crate) fn sync_transcript_list_preserving_scroll(&mut self) {
        let slots = self.active_transcript().map_or(0, slot_count_for);
        let prev = self.transcript_list.item_count();
        let was_following = self.transcript_list.is_following_tail();
        let count_changed = slots != prev;
        if slots > prev {
            self.transcript_list.splice(prev..prev, slots - prev);
            if was_following && slots > 0 {
                self.transcript_list.scroll_to_reveal_item(slots - 1);
            }
        } else if slots < prev {
            self.transcript_list.reset(slots);
            if was_following && slots > 0 {
                self.transcript_list.scroll_to_reveal_item(slots - 1);
            }
        } else if was_following && slots > 0 {
            // In-place streaming growth: keep tail item anchored inside viewport.
            self.transcript_list.scroll_to_reveal_item(slots - 1);
        }
        if count_changed {
            self.rebuild_transcript_prompts();
        }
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
        if self.backend.is_preview() {
            preview::actions::load_older_turns(self, cx);
            return;
        }
        let Some(thread_id) = self.state.selected_thread.clone() else {
            return;
        };
        let Some(cursor) = self.live.older_cursors.get(&thread_id).cloned() else {
            return;
        };
        if let Some(transcript) = self.state.transcripts.get_mut(&thread_id) {
            if transcript.loading_older {
                return;
            }
            transcript.loading_older = true;
        }
        if let super::BackendPort::Live(client) = &self.backend
            && let Err(err) = client.load_older(thread_id.clone(), cursor)
        {
            if let Some(transcript) = self.state.transcripts.get_mut(&thread_id) {
                transcript.loading_older = false;
            }
            self.state.notice = Some(format!("Could not load older turns: {err}"));
        }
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
        self.transcript_view.find.query.clear();
        self.transcript_view.find.matched_indices.clear();
        cx.notify();
    }

    pub(crate) fn recompute_thread_find(&mut self, reveal_active: bool) {
        if !self.transcript_view.find.open {
            self.transcript_view.find.matched_indices.clear();
            return;
        }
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
        if let Some(id) = self.state.selected_thread.as_deref()
            && self.live.active_turns.contains_key(id)
        {
            return true;
        }
        self.active_transcript().is_some_and(|t| {
            t.items.iter().any(|item| {
                matches!(
                    item,
                    TranscriptItem::AssistantMessage {
                        streaming: true,
                        ..
                    } | TranscriptItem::WorkGroup { running: true, .. }
                        | TranscriptItem::ActivityCard {
                            entry: crate::frontend::transcript::model::WorkEntry {
                                status: crate::frontend::transcript::model::EntryStatus::Running,
                                ..
                            }
                        }
                )
            })
        })
    }

    pub(crate) fn sync_composer_editor_for_active_thread(&mut self, cx: &mut Context<Self>) {
        let key = ComposerState::draft_key(self.state.selected_thread.as_deref());
        let connected = self.state.connection.is_connected();
        let approval = self.composer.approvals.get(&key);

        let (text, placeholder, disabled) = if !connected {
            let ph = match self.state.connection {
                crate::frontend::state::ConnectionState::Connecting => "Connecting to Codex...",
                _ => "Reconnect to Codex to send a message",
            };
            (self.composer.draft(&key).text, ph.to_owned(), true)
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
        let (prev_has_content, prev_over_limit, has_content, over_limit) = {
            let draft = self.composer.draft_mut(&key);
            let prev_has = draft.has_content();
            let prev_over = draft.exceeds_prompt_limit();
            draft.text = text;
            (
                prev_has,
                prev_over,
                draft.has_content(),
                draft.exceeds_prompt_limit(),
            )
        };
        let mut notify_shell = prev_has_content != has_content || prev_over_limit != over_limit;
        if let Some(thread_id) = self.state.selected_thread.as_deref()
            && let Some(meta) = self.state.thread_meta.get_mut(thread_id)
            && meta.has_draft != has_content
        {
            meta.has_draft = has_content;
            notify_shell = true;
        }
        // Only re-render the root AppShell when shell-visible state transitions;
        // ComposerEditor already notifies itself for per-character rendering.
        if notify_shell {
            cx.notify();
        }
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

    pub(super) fn attach_pasted_image(&mut self, bytes: Vec<u8>, cx: &mut Context<Self>) {
        let key = ComposerState::draft_key(self.state.selected_thread.as_deref());
        self.composer.inline_notice = None;
        self.composer.sample_attachment_seq += 1;
        let seq = self.composer.sample_attachment_seq;
        let id = format!("paste-img-{seq}");
        let name = format!("pasted-image-{seq}.png");
        let size_bytes = bytes.len();

        let staged = if self.backend.is_preview() {
            None
        } else {
            let used: usize = self
                .composer
                .draft(&key)
                .attachments
                .iter()
                .filter_map(|a| self.live.staged_images.get(&a.id))
                .map(|img| img.len())
                .sum();
            let remaining = MAX_IMAGE_BYTES.saturating_sub(used);
            match ImageAttachment::from_bytes(&name, &bytes, remaining) {
                Ok(img) => Some(img),
                Err(err) => {
                    self.composer.inline_notice = Some(err);
                    cx.notify();
                    return;
                }
            }
        };

        let att = DraftAttachment {
            id: id.clone(),
            name,
            mime: "image/png".into(),
            size_bytes,
            kind: AttachmentKind::Image,
            path: None,
            preview_caption: self
                .backend
                .is_preview()
                .then(|| "Pasted image (preview)".into()),
        };
        if let Err(err) = self.composer.draft_mut(&key).try_add_attachment(att) {
            self.composer.inline_notice = Some(err);
        } else if let Some(img) = staged {
            self.live.staged_images.insert(id, img);
        }
        cx.notify();
    }

    pub(super) fn attach_pasted_paths(
        &mut self,
        paths: Vec<std::path::PathBuf>,
        cx: &mut Context<Self>,
    ) {
        let key = ComposerState::draft_key(self.state.selected_thread.as_deref());
        self.composer.inline_notice = None;
        for path in paths.into_iter().take(MAX_ATTACHMENTS) {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "pasted-image.png".into());
            let size_bytes = std::fs::metadata(&path)
                .map(|m| m.len() as usize)
                .unwrap_or(0);
            self.composer.sample_attachment_seq += 1;
            let att = DraftAttachment {
                id: format!("paste-file-{}", self.composer.sample_attachment_seq),
                name,
                mime: "image/*".into(),
                size_bytes,
                kind: AttachmentKind::Image,
                path: Some(path),
                preview_caption: self
                    .backend
                    .is_preview()
                    .then(|| "Pasted image (preview)".into()),
            };
            if let Err(err) = self.composer.draft_mut(&key).try_add_attachment(att) {
                self.composer.inline_notice = Some(err);
                break;
            }
        }
        cx.notify();
    }

    pub(crate) fn trigger_attach_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = ComposerState::draft_key(self.state.selected_thread.as_deref());
        self.composer.inline_notice = None;
        if self.backend.is_preview() {
            preview::actions::attach_preview_file(self, &key, cx);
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
        let target_kind = self.composer.review.target;
        let target_arg = self.composer.review.argument.trim().to_owned();
        let target_label = self.composer.review.summary_label();
        self.composer.review.open = false;
        self.composer.review.argument.clear();
        self.review_arg_input.update(cx, |i, cx| i.clear(cx));

        if self.backend.is_preview() {
            preview::actions::submit_inline_review(self, target_label, cx);
            return;
        }

        let Some(thread_id) = self.state.selected_thread.clone() else {
            self.state.notice = Some("Select or start a thread before running a review.".into());
            cx.notify();
            return;
        };
        let target = match target_kind {
            ReviewTargetKind::Uncommitted => ReviewTarget::Uncommitted,
            ReviewTargetKind::BaseBranch => ReviewTarget::Branch(target_arg),
            ReviewTargetKind::Commit => ReviewTarget::Commit(target_arg),
            ReviewTargetKind::Custom => ReviewTarget::Custom(target_arg),
        };
        if let BackendPort::Live(client) = &self.backend
            && let Err(err) = client.review(thread_id, target)
        {
            self.state.notice = Some(format!("Could not start review: {err}"));
        }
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

        let removed = self.composer.approvals.remove(thread_key);
        if self.backend.is_preview() {
            preview::actions::submit_pending_questions(self, thread_key, answers, cx);
            return;
        }
        if let Some(req) = removed
            && let BackendPort::Live(client) = &self.backend
        {
            let values: Vec<String> = answers.into_iter().map(|(_, v)| v).collect();
            if let Err(err) = client.answer_approval(req.key, ApprovalAnswer::Answers(values)) {
                self.state.notice = Some(format!("Could not submit answers: {err}"));
            }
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

        if self.backend.is_preview() {
            preview::actions::respond_to_approval(self, thread_key, req.title, decision, cx);
            return;
        }

        if let BackendPort::Live(client) = &self.backend {
            let answer = match decision {
                "accept" | "acceptForSession" => ApprovalAnswer::Allow,
                "cancel" => ApprovalAnswer::Cancel,
                _ => ApprovalAnswer::Decline,
            };
            if let Err(err) = client.answer_approval(req.key, answer) {
                self.state.notice = Some(format!("Could not send approval reply: {err}"));
            }
        }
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
            if self.backend.is_preview() {
                preview::actions::resolve_proposed_plan(self, &thread_id, decision);
            }
        }
        cx.notify();
    }

    pub(crate) fn interrupt_active_turn(&mut self, cx: &mut Context<Self>) {
        self.preview_stream_task = None;
        let Some(thread_id) = self.state.selected_thread.clone() else {
            return;
        };
        if self.backend.is_preview() {
            preview::actions::interrupt_active_turn(self, &thread_id, cx);
            return;
        }
        let Some(turn_id) = self.live.active_turns.get(&thread_id).cloned() else {
            self.state.notice = Some("No active turn to interrupt.".into());
            cx.notify();
            return;
        };
        if let BackendPort::Live(client) = &self.backend
            && let Err(err) = client.interrupt(thread_id, turn_id)
        {
            self.state.notice = Some(format!("Could not stop turn: {err}"));
        }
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

        if self.backend.is_preview() {
            let prompt_text = draft.text.trim().to_owned();
            let attachment_names: Vec<String> =
                draft.attachments.iter().map(|a| a.name.clone()).collect();
            preview::actions::submit_composer(self, &key, prompt_text, attachment_names, cx);
            return;
        }

        let mut remaining_budget = MAX_IMAGE_BYTES;
        let mut images = Vec::new();
        for att in &draft.attachments {
            if let Some(staged) = self.live.staged_images.get(&att.id) {
                remaining_budget = remaining_budget.saturating_sub(staged.len());
                images.push(staged.clone());
            } else if let Some(path) = &att.path {
                match ImageAttachment::from_file(path, remaining_budget) {
                    Ok(img) => {
                        remaining_budget = remaining_budget.saturating_sub(img.len());
                        images.push(img);
                    }
                    Err(err) => {
                        self.composer.inline_notice = Some(err);
                        cx.notify();
                        return;
                    }
                }
            }
        }
        let text_trimmed = draft.text.trim().to_owned();
        let att_ids: Vec<String> = draft.attachments.iter().map(|a| a.id.clone()).collect();
        let att_names: Vec<String> = draft.attachments.iter().map(|a| a.name.clone()).collect();
        let prompt = Prompt {
            text: text_trimmed.clone(),
            images,
        };
        let settings = ModelSettings {
            model: (!self.composer.selected_model.is_empty())
                .then(|| self.composer.selected_model.clone()),
            effort: (!self.composer.selected_effort.is_empty())
                .then(|| self.composer.selected_effort.clone()),
        };
        let thread_id = self.state.selected_thread.clone();
        let cwd = self.state.active_project_path().map(ToOwned::to_owned);
        if let BackendPort::Live(client) = &self.backend {
            match client.send(thread_id, cwd, prompt, settings, self.composer.access) {
                Ok(()) => {
                    // Retain draft and staged images until `Event::TurnAccepted` so a
                    // server rejection never loses user text or attachments.
                    self.live.pending_send = Some(super::backend::PendingSendDraft {
                        draft_key: key,
                        text: text_trimmed,
                        attachment_ids: att_ids,
                        attachment_names: att_names,
                    });
                    self.composer.inline_notice = None;
                    self.composer.active_popover = None;
                    self.state.notice = None;
                }
                Err(err) => {
                    self.composer.inline_notice = Some(err);
                }
            }
        }
        cx.notify();
    }
}
