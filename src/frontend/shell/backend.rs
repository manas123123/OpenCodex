//! Backend port isolating live `codex app-server` calls from isolated preview mode.

use gpui::Context;

use crate::{
    codex::{Client, Event, ThreadSummary},
    frontend::{
        state::{ThreadMeta, ThreadStatus},
        transcript::model::ThreadTranscript,
    },
};

use super::AppShell;

pub(super) enum BackendPort {
    /// Production live connection to the official `codex app-server`.
    Live(Client),
    /// Strictly isolated in-memory preview (zero child process, zero disk writes).
    Preview,
}

impl AppShell {
    pub(super) fn on_event(&mut self, event: Event, cx: &mut Context<Self>) {
        let should_save = self.state.apply_event(event);
        if should_save {
            self.save_prefs(cx);
        } else {
            cx.notify();
        }
    }

    pub(crate) fn save_prefs(&mut self, cx: &mut Context<Self>) {
        if matches!(self.backend, BackendPort::Live(_))
            && let Err(error) = self.state.prefs.save()
        {
            self.state.notice = Some(format!("Could not save preferences: {error}"));
        }
        cx.notify();
    }

    pub(super) fn ensure_preview_thread(
        &mut self,
        title_seed: &str,
        _cx: &mut Context<Self>,
    ) -> String {
        if let Some(existing) = self.state.selected_thread.clone() {
            return existing;
        }
        self.preview_turn_seq += 1;
        let id = format!("prev-new-{}", self.preview_turn_seq);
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
        let cwd = self.state.active_project_path().map(ToOwned::to_owned);
        self.state.threads.insert(
            0,
            ThreadSummary {
                id: id.clone(),
                title,
                cwd,
            },
        );
        self.state.thread_meta.insert(
            id.clone(),
            ThreadMeta {
                status: ThreadStatus::Working,
                relative_time: Some("now".into()),
                branch: Some("feat/gpui-frontend-rewrite".into()),
                has_draft: false,
            },
        );
        self.state
            .transcripts
            .insert(id.clone(), ThreadTranscript::default());
        self.state.navigate_to(Some(id.clone()));
        id
    }
}
