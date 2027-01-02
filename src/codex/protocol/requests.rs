//! Tracks outstanding JSON-RPC requests and their individual deadlines.

use std::{
    collections::HashMap,
    io::Write,
    time::{Duration, Instant},
};

use async_channel::Sender;
use serde_json::{Value, json};

use super::{Event, Pending, request_failed, write_json};
use crate::codex::approval::{self, ApprovalAnswer, Reply};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

struct PendingApproval {
    key: u64,
    id: Value,
    thread: String,
    turn: Option<String>,
    reply: Reply,
}

pub(in crate::codex) struct Requests {
    next_id: u64,
    pending: HashMap<u64, (Instant, Pending)>,
    next_approval: u64,
    approvals: Vec<PendingApproval>,
    /// Keeps temporary `localImage` snapshots alive on disk until `turn/completed`.
    active_turn_images: HashMap<(String, String), Vec<crate::codex::ImageAttachment>>,
}

impl Default for Requests {
    fn default() -> Self {
        Self {
            next_id: 1,
            pending: HashMap::new(),
            next_approval: 1,
            approvals: Vec::new(),
            active_turn_images: HashMap::new(),
        }
    }
}

impl Requests {
    pub(super) fn receive_approval(
        &mut self,
        stdin: &mut impl Write,
        events: &Sender<Event>,
        method: &str,
        id: &Value,
        params: &Value,
    ) -> Result<(), String> {
        if !(id.is_string() || id.is_i64() || id.is_u64()) {
            return Err("Invalid App Server request ID".into());
        }
        if self.approvals.iter().any(|active| &active.id == id) {
            return Err("Duplicate App Server request ID".into());
        }
        if self.approvals.len() < 16
            && let Some((approval, reply)) = approval::decode(method, params, self.next_approval)
        {
            self.next_approval = self
                .next_approval
                .checked_add(1)
                .ok_or("Approval counter overflow")?;
            self.approvals.push(PendingApproval {
                key: approval.key,
                id: id.clone(),
                thread: approval.thread_id.clone(),
                turn: approval.turn_id.clone(),
                reply,
            });
            super::emit(events, Event::Approval(approval));
            return Ok(());
        }
        let response = match approval::refuse(method) {
            Some(result) => json!({"id":id,"result":result}),
            None => {
                json!({"id":id,"error":{"code":-32601,"message":"Unsupported App Server request"}})
            }
        };
        write_json(stdin, response)?;
        super::emit(
            events,
            Event::Notice(format!("App Server request unavailable: {method}")),
        );
        Ok(())
    }

    pub fn answer_approval(
        &mut self,
        stdin: &mut impl Write,
        events: &Sender<Event>,
        key: u64,
        answer: ApprovalAnswer,
    ) -> Result<(), String> {
        let Some(index) = self.approvals.iter().position(|active| active.key == key) else {
            super::emit(events, Event::ApprovalResolved(key));
            return Ok(());
        };
        let request = &self.approvals[index];
        if let Some(result) = request.reply.result(answer) {
            write_json(stdin, json!({"id":request.id,"result":result}))?;
            self.approvals.swap_remove(index);
            super::emit(events, Event::ApprovalResolved(key));
        } else {
            super::emit(events, Event::ApprovalRejected(key));
        }
        Ok(())
    }

    pub(super) fn resolve_approval(&mut self, events: &Sender<Event>, thread: &str, id: &Value) {
        if let Some(index) = self
            .approvals
            .iter()
            .position(|active| &active.id == id && active.thread == thread)
        {
            let active = self.approvals.swap_remove(index);
            super::emit(events, Event::ApprovalResolved(active.key));
        }
    }

    pub(super) fn retain_turn_images(
        &mut self,
        thread_id: String,
        turn_id: String,
        images: Vec<crate::codex::ImageAttachment>,
    ) {
        if !images.is_empty() {
            self.active_turn_images.insert((thread_id, turn_id), images);
        }
    }

    pub(super) fn resolve_turn(&mut self, events: &Sender<Event>, thread: &str, turn: &str) {
        self.active_turn_images
            .remove(&(thread.to_owned(), turn.to_owned()));
        self.approvals.retain(|active| {
            let done = active.thread == thread && active.turn.as_deref() == Some(turn);
            if done {
                super::emit(events, Event::ApprovalResolved(active.key));
            }
            !done
        });
    }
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
    fn approvals_round_trip_only_the_matching_wire_id_and_reject_a_late_click() {
        let mut requests = Requests::default();
        let (events, received) = async_channel::bounded(16);
        let mut wire = Vec::new();
        requests
            .receive_approval(
                &mut wire,
                &events,
                "item/permissions/requestApproval",
                &json!("permission-1"),
                &json!({
                    "itemId":"item","threadId":"chat","turnId":"turn",
                    "permissions":{"fileSystem":{"write":["C:/fixture"]}}
                }),
            )
            .unwrap();
        let Event::Approval(approval) = received.try_recv().unwrap() else {
            panic!("expected a request")
        };
        assert!(wire.is_empty());
        requests.resolve_approval(&events, "another-chat", &json!("permission-1"));
        requests
            .answer_approval(&mut wire, &events, approval.key, ApprovalAnswer::Allow)
            .unwrap();
        let response: Value = serde_json::from_slice(&wire).unwrap();
        assert_eq!(
            response,
            json!({"id":"permission-1","result":{
                "permissions":{"fileSystem":{"write":["C:/fixture"]}},"scope":"turn"
            }})
        );
        assert!(
            matches!(received.try_recv(), Ok(Event::ApprovalResolved(key)) if key == approval.key)
        );
        wire.clear();
        requests
            .answer_approval(&mut wire, &events, approval.key, ApprovalAnswer::Allow)
            .unwrap();
        assert!(wire.is_empty());
    }

    #[test]
    fn resolving_or_finishing_a_request_prevents_a_later_grant() {
        let mut requests = Requests::default();
        let (events, received) = async_channel::bounded(16);
        let mut wire = Vec::new();
        let details =
            json!({"threadId":"chat","turnId":"turn","command":"echo fixture","itemId":"item"});
        requests
            .receive_approval(
                &mut wire,
                &events,
                "item/commandExecution/requestApproval",
                &json!(8),
                &details,
            )
            .unwrap();
        let Event::Approval(request) = received.try_recv().unwrap() else {
            panic!("expected a request")
        };
        requests.resolve_turn(&events, "chat", "turn");
        requests
            .answer_approval(&mut wire, &events, request.key, ApprovalAnswer::Allow)
            .unwrap();
        assert!(wire.is_empty());
    }

    #[test]
    fn tool_answers_use_the_supplied_question_ids_and_validate_choices() {
        let mut requests = Requests::default();
        let (events, received) = async_channel::bounded(16);
        let mut wire = Vec::new();
        let details = json!({"threadId":"chat","turnId":"turn","questions":[
            {"id":"choice","question":"Choose","options":[{"label":"Yes","description":"Proceed with the local fixture"}]},
            {"id":"note","question":"Note"}
        ]});
        requests
            .receive_approval(
                &mut wire,
                &events,
                "item/tool/requestUserInput",
                &json!("ask"),
                &details,
            )
            .unwrap();
        let Event::Approval(request) = received.try_recv().unwrap() else {
            panic!("expected a request")
        };
        requests
            .answer_approval(
                &mut wire,
                &events,
                request.key,
                ApprovalAnswer::Answers(vec!["No".into(), "Note".into()]),
            )
            .unwrap();
        assert!(wire.is_empty());
        requests
            .answer_approval(
                &mut wire,
                &events,
                request.key,
                ApprovalAnswer::Answers(vec!["Yes".into(), "Note".into()]),
            )
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&wire).unwrap(),
            json!({"id":"ask","result":{
                "answers":{"choice":{"answers":["Yes"]},"note":{"answers":["Note"]}}
            }})
        );
    }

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
                access: Default::default(),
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
