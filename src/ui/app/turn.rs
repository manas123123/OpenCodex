//! Local lifecycle of the one turn OpenCodex can send or stop.

#[derive(Default)]
pub(super) struct Turn(State);

#[derive(Default)]
enum State {
    #[default]
    Idle,
    Starting {
        draft: String,
        stopping: bool,
    },
    Running {
        id: String,
        stopping: bool,
    },
    // Preserve the ID for any final message already queued at disconnect.
    Failed {
        id: Option<String>,
    },
}

impl Turn {
    pub fn is_busy(&self) -> bool {
        matches!(self.0, State::Starting { .. } | State::Running { .. })
    }

    pub fn is_stopping(&self) -> bool {
        matches!(
            self.0,
            State::Starting { stopping: true, .. } | State::Running { stopping: true, .. }
        )
    }

    pub fn id(&self) -> Option<&str> {
        match &self.0 {
            State::Running { id, .. } => Some(id),
            State::Failed { id } => id.as_deref(),
            _ => None,
        }
    }

    pub fn begin(&mut self, draft: String) {
        self.0 = State::Starting {
            draft,
            stopping: false,
        };
    }

    pub fn accept(&mut self, id: String) -> Option<String> {
        let State::Starting { draft, stopping } = &mut self.0 else {
            return None;
        };
        let draft = std::mem::take(draft);
        self.0 = State::Running {
            id,
            stopping: *stopping,
        };
        Some(draft)
    }

    pub fn reject(&mut self) -> bool {
        if matches!(self.0, State::Starting { .. }) {
            self.0 = State::Idle;
            return true;
        }
        false
    }

    pub fn request_stop(&mut self) {
        match &mut self.0 {
            State::Starting { stopping, .. } | State::Running { stopping, .. } => *stopping = true,
            _ => {}
        }
    }

    pub fn stop_failed(&mut self) {
        if let State::Running { stopping, .. } = &mut self.0 {
            *stopping = false;
        }
    }

    pub fn finish(&mut self, id: &str) -> bool {
        if !matches!(&self.0, State::Running { id: current, .. } if current == id) {
            return false;
        }
        self.0 = State::Idle;
        true
    }

    pub fn fail(&mut self) {
        self.0 = State::Failed {
            id: self.id().map(str::to_owned),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rejected_send_allows_a_second_attempt() {
        let mut turn = Turn::default();
        turn.begin("first".into());
        assert!(turn.reject());
        assert!(!turn.is_busy() && turn.id().is_none());
        turn.begin("second".into());
        assert_eq!(turn.accept("accepted".into()).as_deref(), Some("second"));
        assert!(!turn.reject());
    }

    #[test]
    fn stop_requested_before_start_waits_for_the_selected_turn() {
        let mut turn = Turn::default();
        turn.begin("prompt".into());
        turn.request_stop();
        assert!(turn.is_busy() && turn.is_stopping());
        assert_eq!(turn.id(), None);
        assert!(!turn.finish("unrelated"));
        assert_eq!(turn.accept("selected".into()).as_deref(), Some("prompt"));
        assert!(turn.is_stopping());
        assert!(turn.accept("duplicate".into()).is_none());
        assert!(!turn.finish("unrelated"));
        assert_eq!(turn.id(), Some("selected"));
        turn.stop_failed();
        assert!(turn.is_busy() && !turn.is_stopping());
        assert!(turn.finish("selected"));
        assert!(!turn.is_busy());
        assert_eq!(turn.id(), None);
    }
}
