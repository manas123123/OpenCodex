use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

const MAX_STEPS: usize = 100;
const MAX_BYTES: usize = 256 * 1024;

pub(super) struct Snapshot {
    pub(super) text: String,
    pub(super) anchor: usize,
    pub(super) cursor: usize,
}

#[derive(Default)]
pub(super) struct History {
    undo: VecDeque<Snapshot>,
    redo: VecDeque<Snapshot>,
    last_typed: Option<Instant>,
}

impl History {
    pub(super) fn is_empty(&self) -> bool {
        self.undo.is_empty() && self.redo.is_empty()
    }

    pub(super) fn record(
        &mut self,
        text: &str,
        anchor: usize,
        cursor: usize,
        typing: bool,
        composing: bool,
    ) {
        self.redo.clear();
        let now = Instant::now();
        let grouped = typing
            && self
                .last_typed
                .is_some_and(|last| now.duration_since(last) < Duration::from_millis(750));
        self.last_typed = typing.then_some(now);
        if !grouped && !composing {
            if text.len() > MAX_BYTES {
                self.undo.clear();
                return;
            }
            push(
                &mut self.undo,
                Snapshot {
                    text: text.to_owned(),
                    anchor,
                    cursor,
                },
            );
        }
    }

    pub(super) fn break_typing(&mut self) {
        self.last_typed = None;
    }

    pub(super) fn restore(
        &mut self,
        redo: bool,
        text: &mut String,
        anchor: &mut usize,
        cursor: &mut usize,
    ) -> bool {
        self.break_typing();
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        let Some(previous) = from.pop_back() else {
            return false;
        };
        push(
            to,
            Snapshot {
                text: std::mem::replace(text, previous.text),
                anchor: std::mem::replace(anchor, previous.anchor),
                cursor: std::mem::replace(cursor, previous.cursor),
            },
        );
        true
    }
}

fn push(stack: &mut VecDeque<Snapshot>, snapshot: Snapshot) {
    if snapshot.text.len() > MAX_BYTES {
        stack.clear();
        return;
    }
    let mut bytes = snapshot.text.len() + stack.iter().map(|step| step.text.len()).sum::<usize>();
    while bytes > MAX_BYTES || stack.len() == MAX_STEPS {
        if let Some(oldest) = stack.pop_front() {
            bytes -= oldest.text.len();
        }
    }
    stack.push_back(snapshot);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_restores_selection_and_redo_is_discarded_by_new_edits() {
        let mut history = History::default();
        history.record("old draft", 9, 4, false, false);
        let (mut text, mut anchor, mut cursor) = ("old next".to_owned(), 8, 8);
        assert!(history.restore(false, &mut text, &mut anchor, &mut cursor));
        assert_eq!((text.as_str(), anchor, cursor), ("old draft", 9, 4));
        assert!(history.restore(true, &mut text, &mut anchor, &mut cursor));
        assert_eq!((text.as_str(), anchor, cursor), ("old next", 8, 8));
        assert!(history.restore(false, &mut text, &mut anchor, &mut cursor));
        history.record(&text, anchor, cursor, false, false);
        assert!(!history.restore(true, &mut text, &mut anchor, &mut cursor));
    }

    #[test]
    fn one_composition_has_one_undo_step() {
        let mut history = History::default();
        history.record("", 0, 0, false, false);
        history.record("あ", 3, 3, false, true);
        let (mut text, mut anchor, mut cursor) = ("青".to_owned(), 3, 3);
        assert!(history.restore(false, &mut text, &mut anchor, &mut cursor));
        assert_eq!((text.as_str(), anchor, cursor), ("", 0, 0));
        assert!(!history.restore(false, &mut text, &mut anchor, &mut cursor));
    }
}
