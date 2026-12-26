//! Backend port isolating live `codex app-server` calls from isolated preview mode.

use gpui::Context;

use crate::codex::{Client, Event};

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
    use super::BackendPort;

    #[test]
    fn preview_backend_never_persists_production_preferences() {
        let port = BackendPort::Preview;
        assert!(port.is_preview());
        assert!(!port.should_persist_prefs());
    }
}
