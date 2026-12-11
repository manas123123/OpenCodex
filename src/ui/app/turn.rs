//! Local lifecycle of the one turn OpenCodex can send or stop.

#[derive(Default)]
pub(super) struct Turn(State);

#[derive(Default)]
enum State {
    #[default]
    Idle,
    Starting {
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
            State::Starting { stopping: true } | State::Running { stopping: true, .. }
        )
    }

    pub fn id(&self) -> Option<&str> {
        match &self.0 {
            State::Running { id, .. } => Some(id),
            State::Failed { id } => id.as_deref(),
            _ => None,
        }
    }

    pub fn begin(&mut self) {
        self.0 = State::Starting { stopping: false };
    }

    pub fn started(&mut self, id: String) -> bool {
        let State::Starting { stopping } = self.0 else {
            return false;
        };
        self.0 = State::Running { id, stopping };
        true
    }

    pub fn request_stop(&mut self) {
        match &mut self.0 {
            State::Starting { stopping } | State::Running { stopping, .. } => *stopping = true,
            _ => {}
        }
    }

    pub fn stop_failed(&mut self) {
        if let State::Running { stopping, .. } = &mut self.0 {
            *stopping = false;
        }
    }

    pub fn finish(&mut self, id: &str) -> bool {
        if !self.is_busy() || self.id().is_some_and(|current| current != id) {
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
    fn stop_requested_before_start_waits_for_the_selected_turn() {
        let mut turn = Turn::default();
        turn.begin();
        turn.request_stop();
        assert!(turn.is_busy() && turn.is_stopping());
        assert_eq!(turn.id(), None);
        assert!(turn.started("selected".into()));
        assert!(turn.is_stopping());
        assert!(!turn.started("duplicate".into()));
        assert!(!turn.finish("unrelated"));
        assert_eq!(turn.id(), Some("selected"));
        turn.stop_failed();
        assert!(turn.is_busy() && !turn.is_stopping());
        assert!(turn.finish("selected"));
        assert!(!turn.is_busy());
        assert_eq!(turn.id(), None);
    }
}
