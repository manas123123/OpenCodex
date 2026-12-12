//! Tracks outstanding JSON-RPC requests and their individual deadlines.

use std::{
    collections::HashMap,
    io::Write,
    time::{Duration, Instant},
};

use async_channel::Sender;
use serde_json::{Value, json};

use super::{Event, Pending, request_failed, write_json};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

pub(in crate::codex) struct Requests {
    next_id: u64,
    pending: HashMap<u64, (Instant, Pending)>,
}

impl Default for Requests {
    fn default() -> Self {
        Self {
            next_id: 1,
            pending: HashMap::new(),
        }
    }
}

impl Requests {
    pub fn send(
        &mut self,
        stdin: &mut impl Write,
        method: &str,
        params: Value,
        kind: Pending,
    ) -> Result<(), String> {
        let id = self.next_id;
        let deadline = Instant::now() + REQUEST_TIMEOUT;
        write_json(stdin, json!({"id":id,"method":method,"params":params}))?;
        self.next_id = id.checked_add(1).ok_or("Request ID overflow")?;
        self.pending.insert(id, (deadline, kind));
        Ok(())
    }

    pub(super) fn receive(&mut self, id: u64) -> Result<Option<Pending>, String> {
        if id == 0 || id >= self.next_id {
            return Err("Unexpected App Server response ID".into());
        }
        // IDs below next_id were issued. A response may arrive after its deadline.
        Ok(self.pending.remove(&id).map(|(_, kind)| kind))
    }

    pub(super) fn kinds_mut(&mut self) -> impl Iterator<Item = &mut Pending> {
        self.pending.values_mut().map(|(_, kind)| kind)
    }

    pub fn next_deadline(&self) -> Option<Instant> {
        self.pending.values().map(|(deadline, _)| *deadline).min()
    }

    pub fn expire(&mut self, now: Instant, events: &Sender<Event>) -> Result<(), String> {
        while let Some(id) = self
            .pending
            .iter()
            .find_map(|(&id, (deadline, _))| (*deadline <= now).then_some(id))
        {
            let (_, kind) = self.pending.remove(&id).expect("pending request exists");
            request_failed(kind, "App Server request timed out", true, events)?;
        }
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn insert(&mut self, id: u64, kind: Pending) {
        self.next_id = self.next_id.max(id + 1);
        self.pending
            .insert(id, (Instant::now() + REQUEST_TIMEOUT, kind));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expiry_is_scoped_and_late_responses_cannot_restart_an_operation() {
        let now = Instant::now();
        let mut requests = Requests::default();
        requests.insert(
            1,
            Pending::Load {
                thread_id: "history".into(),
                prepend: true,
            },
        );
        requests.insert(2, Pending::List);
        requests.pending.get_mut(&1).unwrap().0 = now;
        let (events, received) = async_channel::bounded(4);

        requests.expire(now, &events).unwrap();
        assert!(
            matches!(received.try_recv().unwrap(), Event::HistoryFailed {
            thread_id, prepend: true, ..
        } if thread_id == "history")
        );
        assert!(requests.receive(1).unwrap().is_none());
        assert!(matches!(requests.receive(2), Ok(Some(Pending::List))));
        assert!(requests.receive(3).is_err());
        assert!(received.is_empty() && requests.next_deadline().is_none());
    }

    #[test]
    fn a_send_timeout_is_uncertain_and_cannot_be_automatically_retried() {
        let now = Instant::now();
        let mut requests = Requests::default();
        requests.insert(
            1,
            Pending::NewThread {
                prompt: crate::codex::Prompt {
                    text: "Hello".into(),
                    ..Default::default()
                },
                settings: Default::default(),
            },
        );
        requests.pending.get_mut(&1).unwrap().0 = now;
        let (events, received) = async_channel::bounded(4);
        let error = requests.expire(now, &events).unwrap_err();
        assert!(error.contains("check chat history"));
        assert!(received.is_empty());
        assert!(requests.receive(1).unwrap().is_none());
    }
}
