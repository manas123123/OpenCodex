use gpui::{Context, Window};

use super::AppPreview;

#[derive(Clone, Eq, Hash, PartialEq)]
pub(super) enum DraftTarget {
    Thread(String),
    New(Option<std::path::PathBuf>),
}

impl AppPreview {
    pub(super) fn draft_target(&self) -> DraftTarget {
        self.selected_thread
            .clone()
            .map_or_else(|| DraftTarget::New(self.project()), DraftTarget::Thread)
    }

    pub(super) fn switch_draft(
        &mut self,
        outgoing: DraftTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let incoming = self.draft_target();
        if outgoing != incoming {
            let incoming_draft = self.chat_drafts.remove(&incoming).unwrap_or_default();
            let outgoing_draft = self
                .draft
                .update(cx, |draft, cx| draft.swap_draft(incoming_draft, window, cx));
            if !outgoing_draft.is_pristine() {
                self.chat_drafts.insert(outgoing, outgoing_draft);
            }
        }
    }
    pub(super) fn select_chat(
        &mut self,
        target: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.turn.is_busy()
            || self.loading
            || self.loading_older
            || (self.selected_thread == target && !self.history_failed)
        {
            return;
        }

        if let Some(id) = &target {
            if !self.connected {
                return;
            }
            if let Err(error) = self.client.load(id.clone()) {
                self.status = error;
                cx.notify();
                return;
            }
        }

        if self.selected_thread != target {
            self.reset_terminal(cx);
            self.model_picker.choice = Default::default();
            self.approvals.access = Default::default();
            self.review = Default::default();
            self.model_picker.dismiss();
            let outgoing = self.draft_target();
            self.selected_thread.clone_from(&target);
            self.switch_draft(outgoing, window, cx);
        }
        self.selected_thread = target;
        self.clear_unowned_approvals(cx);
        self.messages.clear();
        self.formatted.clear();
        self.reset_navigation();
        self.transcript.reset(0);
        self.transcript.set_follow_mode(gpui::FollowMode::Tail);
        self.selection.clear();
        self.older_cursor = None;
        self.loading = self.selected_thread.is_some();
        self.history_failed = false;
        if self.loading {
            self.status = "Loading conversation…".into();
        } else if self.connected {
            self.status = "Connected".into();
        }
        cx.notify();
    }
}
