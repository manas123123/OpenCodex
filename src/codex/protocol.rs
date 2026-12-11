//! Version-matched wire requests, responses, and notifications.

use std::io::Write;

use async_channel::Sender as EventSender;
use serde_json::{Value, json};

use super::{Event, MAX_DISPLAY_BYTES, Message, Model, ModelSettings, Role, ThreadSummary};

pub(super) enum Pending {
    Initialize,
    List,
    Models {
        models: Vec<Model>,
        pages_left: u8,
    },
    WorkspaceSettings,
    Load {
        thread_id: String,
        messages: Vec<Message>,
        pages_left: u8,
        prepend: bool,
    },
    NewThread {
        text: String,
        settings: ModelSettings,
    },
    Resume {
        thread_id: String,
        text: String,
        settings: ModelSettings,
    },
    Interrupt {
        thread_id: String,
        turn_id: String,
    },
    CheckInterruptedTurn {
        thread_id: String,
        turn_id: String,
    },
    StartTurn {
        thread_id: String,
        settings: ModelSettings,
    },
}

fn write_json(stdin: &mut impl Write, value: Value) -> Result<(), String> {
    serde_json::to_writer(&mut *stdin, &value).map_err(|e| e.to_string())?;
    stdin
        .write_all(b"\n")
        .and_then(|_| stdin.flush())
        .map_err(|e| format!("App Server write failed: {e}"))
}

pub(super) fn request(
    stdin: &mut impl Write,
    next_id: &mut u64,
    pending: &mut std::collections::HashMap<u64, Pending>,
    method: &str,
    params: Value,
    kind: Pending,
) -> Result<(), String> {
    let id = *next_id;
    *next_id = next_id.checked_add(1).ok_or("Request ID overflow")?;
    write_json(stdin, json!({"id":id,"method":method,"params":params}))?;
    pending.insert(id, kind);
    Ok(())
}

pub(super) fn handle_wire(
    value: Value,
    stdin: &mut impl Write,
    next_id: &mut u64,
    pending: &mut std::collections::HashMap<u64, Pending>,
    events: &EventSender<Event>,
) -> Result<(), String> {
    if let Some(method) = value.get("method").and_then(Value::as_str) {
        if let Some(id) = value.get("id") {
            let response = match method {
                "item/commandExecution/requestApproval" | "item/fileChange/requestApproval" => {
                    json!({"id":id,"result":{"decision":"cancel"}})
                }
                _ => {
                    json!({"id":id,"error":{"code":-32601,"message":"OpenCodex does not support this request"}})
                }
            };
            write_json(stdin, response)?;
            emit(
                events,
                Event::Error(format!("Unsupported App Server request: {method}")),
            );
            return Ok(());
        }
        let params = &value["params"];
        match method {
            "item/agentMessage/delta" => {
                if let (Some(thread_id), Some(turn_id), Some(item_id), Some(text)) = (
                    field(params, "threadId"),
                    field(params, "turnId"),
                    field(params, "itemId"),
                    field(params, "delta"),
                ) {
                    emit(
                        events,
                        Event::Delta {
                            item_id: item_id.into(),
                            thread_id: thread_id.into(),
                            turn_id: turn_id.into(),
                            text: text.into(),
                        },
                    );
                } else {
                    return Err("Malformed agent message delta".into());
                }
            }
            "item/completed" => {
                let item = &params["item"];
                if field(item, "type") == Some("agentMessage") {
                    if let (Some(thread_id), Some(turn_id), Some(item_id), Some(text)) = (
                        field(params, "threadId"),
                        field(params, "turnId"),
                        field(item, "id"),
                        field(item, "text"),
                    ) {
                        emit(
                            events,
                            Event::AgentMessage {
                                item_id: item_id.into(),
                                role: agent_role(item),
                                thread_id: thread_id.into(),
                                turn_id: turn_id.into(),
                                text: display_text(text),
                            },
                        );
                    } else {
                        return Err("Malformed agent message completion".into());
                    }
                }
            }
            "turn/started" => {
                if let (Some(thread_id), Some(turn_id)) =
                    (field(params, "threadId"), field(&params["turn"], "id"))
                {
                    emit(
                        events,
                        Event::TurnStarted {
                            thread_id: thread_id.into(),
                            turn_id: turn_id.into(),
                        },
                    );
                } else {
                    return Err("Malformed turn start".into());
                }
            }
            "turn/completed" => {
                if let (Some(thread_id), Some(turn_id), Some(status)) = (
                    field(params, "threadId"),
                    field(&params["turn"], "id"),
                    field(&params["turn"], "status"),
                ) {
                    emit(
                        events,
                        Event::TurnFinished {
                            thread_id: thread_id.into(),
                            turn_id: turn_id.into(),
                            status: status.into(),
                            duration_ms: params["turn"]["durationMs"].as_u64(),
                        },
                    );
                } else {
                    return Err("Malformed turn completion".into());
                }
            }
            "error" => emit(
                events,
                Event::Error(
                    params
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or("Codex reported an error")
                        .into(),
                ),
            ),
            _ => {} // Additive notifications are allowed by the compatibility policy.
        }
        return Ok(());
    }
    let id = value
        .get("id")
        .and_then(Value::as_u64)
        .ok_or("App Server response missing ID")?;
    let kind = pending
        .remove(&id)
        .ok_or("Unexpected App Server response ID")?;
    if let Some(error) = value.get("error") {
        match kind {
            Pending::Models { .. } => {
                emit(
                    events,
                    Event::Models(Err(display_text(
                        field(error, "message").unwrap_or("Model catalog unavailable"),
                    ))),
                );
                return Ok(());
            }
            Pending::WorkspaceSettings => return Ok(()),
            _ => {}
        }
        if let Pending::Interrupt { thread_id, turn_id }
        | Pending::CheckInterruptedTurn { thread_id, turn_id } = kind
        {
            emit(
                events,
                Event::InterruptFailed {
                    thread_id,
                    turn_id,
                    message: display_text(
                        field(error, "message").unwrap_or("Unknown App Server error"),
                    ),
                },
            );
            return Ok(());
        }
        if let Pending::Load {
            ref thread_id,
            prepend,
            ..
        } = kind
        {
            let message = error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("unknown");
            if message.contains("not materialized yet") {
                emit(
                    events,
                    Event::Messages {
                        thread_id: thread_id.clone(),
                        messages: Vec::new(),
                        older_cursor: None,
                        prepend,
                    },
                );
                return Ok(());
            }
            emit(
                events,
                Event::HistoryFailed {
                    thread_id: thread_id.clone(),
                    prepend,
                    message: display_text(message),
                },
            );
            return Ok(());
        }
        emit(
            events,
            Event::Error(format!(
                "App Server error: {}",
                error
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
            )),
        );
        return Ok(());
    }
    let result = value
        .get("result")
        .ok_or("App Server response missing result")?;
    match kind {
        Pending::Initialize => {
            for name in ["codexHome", "platformFamily", "platformOs", "userAgent"] {
                if field(result, name).is_none() {
                    return Err(format!("App Server initialize missing {name}"));
                }
            }
            write_json(stdin, json!({"method":"initialized"}))?;
            emit(events, Event::Connected);
            request(
                stdin,
                next_id,
                pending,
                "thread/list",
                json!({"limit":50}),
                Pending::List,
            )?;
        }
        Pending::List => {
            let data = result
                .get("data")
                .and_then(Value::as_array)
                .ok_or("Invalid thread list")?;
            let mut seen = std::collections::HashSet::with_capacity(data.len());
            let mut threads = Vec::with_capacity(data.len());
            for entry in data {
                let id = field(entry, "id").ok_or("Thread missing ID")?;
                if seen.insert(id) {
                    threads.push(parse_thread(entry)?);
                }
            }
            emit(events, Event::Threads(threads));
        }
        Pending::Models {
            mut models,
            pages_left,
        } => {
            let Some(data) = result["data"].as_array() else {
                emit(events, Event::Models(Err("Invalid model catalog".into())));
                return Ok(());
            };
            for model in data.iter().take(100).filter_map(parse_model) {
                if !models.iter().any(|entry| entry.id == model.id) {
                    models.push(model);
                }
            }
            if let Some(cursor) = field(result, "nextCursor").filter(|_| pages_left > 1) {
                request(
                    stdin,
                    next_id,
                    pending,
                    "model/list",
                    json!({"limit":100,"includeHidden":false,"cursor":cursor}),
                    Pending::Models {
                        models,
                        pages_left: pages_left - 1,
                    },
                )?;
            } else {
                emit(events, Event::Models(Ok(models)));
            }
        }
        Pending::WorkspaceSettings => {
            let config = &result["config"];
            emit(
                events,
                Event::WorkspaceSettings(read_settings(config, "model_reasoning_effort")),
            );
        }
        Pending::Load {
            thread_id,
            mut messages,
            pages_left,
            prepend,
        } => {
            let data = result
                .get("data")
                .and_then(Value::as_array)
                .ok_or("Invalid turn list")?;
            let page = data
                .iter()
                .rev()
                .flat_map(|turn| {
                    let messages = turn
                        .get("items")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(parse_message);
                    let status = field(turn, "status");
                    if matches!(status, Some("completed" | "interrupted" | "failed")) {
                        summarize_work(
                            messages,
                            turn["durationMs"].as_u64(),
                            status == Some("interrupted"),
                        )
                    } else {
                        messages.collect()
                    }
                })
                .collect::<Vec<_>>();
            messages.splice(0..0, page);
            let older_cursor = result
                .get("nextCursor")
                .and_then(Value::as_str)
                .map(str::to_owned);
            if let Some(cursor) = older_cursor.as_ref().filter(|_| pages_left > 1) {
                request(
                    stdin,
                    next_id,
                    pending,
                    "thread/turns/list",
                    json!({"threadId":thread_id,"limit":10,"sortDirection":"desc","itemsView":"full","cursor":cursor}),
                    Pending::Load {
                        thread_id,
                        messages,
                        pages_left: pages_left - 1,
                        prepend,
                    },
                )?;
                return Ok(());
            }
            emit(
                events,
                Event::Messages {
                    thread_id,
                    messages,
                    older_cursor,
                    prepend,
                },
            );
        }
        Pending::NewThread { text, settings } => {
            let thread = parse_thread(&result["thread"])?;
            let id = thread.id.clone();
            emit(events, Event::ThreadCreated(thread));
            start_turn(stdin, next_id, pending, id, text, settings, result)?;
        }
        Pending::Resume {
            thread_id,
            text,
            settings,
        } => start_turn(stdin, next_id, pending, thread_id, text, settings, result)?,
        Pending::Interrupt { thread_id, turn_id } => {
            emit(events, Event::InterruptAccepted { thread_id, turn_id });
        }
        Pending::CheckInterruptedTurn { thread_id, turn_id } => {
            let turn = result
                .get("data")
                .and_then(Value::as_array)
                .and_then(|turns| {
                    turns
                        .iter()
                        .find(|turn| field(turn, "id") == Some(&turn_id))
                });
            let status = turn.and_then(|turn| field(turn, "status"));
            let event = match status {
                Some(status @ ("completed" | "interrupted" | "failed")) => Event::TurnFinished {
                    thread_id,
                    turn_id,
                    status: status.into(),
                    duration_ms: turn.and_then(|turn| turn["durationMs"].as_u64()),
                },
                _ => Event::InterruptFailed {
                    thread_id,
                    turn_id,
                    message: "Codex has not confirmed that the turn ended. You can try Stop again."
                        .into(),
                },
            };
            emit(events, event);
        }
        Pending::StartTurn {
            thread_id,
            settings,
        } => {
            if field(&result["turn"], "id").is_none() {
                return Err("Turn start missing ID".into());
            }
            emit(
                events,
                Event::TurnSettings {
                    thread_id,
                    settings,
                },
            );
        }
    }
    Ok(())
}

fn start_turn(
    stdin: &mut impl Write,
    next_id: &mut u64,
    pending: &mut std::collections::HashMap<u64, Pending>,
    thread_id: String,
    text: String,
    settings: ModelSettings,
    thread_settings: &Value,
) -> Result<(), String> {
    let mut params = json!({"threadId":thread_id,"input":[{"type":"text","text":text}],"approvalPolicy":"never","sandboxPolicy":{"type":"readOnly"}});
    let mut effective = read_settings(thread_settings, "reasoningEffort");
    if let Some(model) = settings.model {
        params["model"] = json!(model);
        effective.model = Some(model);
    }
    if let Some(effort) = settings.effort {
        params["effort"] = json!(effort);
        effective.effort = Some(effort);
    }
    request(
        stdin,
        next_id,
        pending,
        "turn/start",
        params,
        Pending::StartTurn {
            thread_id,
            settings: effective,
        },
    )
}

fn read_settings(value: &Value, effort_field: &str) -> ModelSettings {
    ModelSettings {
        model: field(value, "model").map(str::to_owned),
        effort: field(value, effort_field).map(str::to_owned),
    }
}

fn parse_model(value: &Value) -> Option<Model> {
    if value["hidden"].as_bool() == Some(true) {
        return None;
    }
    Some(Model {
        id: field(value, "model")?.to_owned(),
        name: display_text(field(value, "displayName")?),
        is_default: value["isDefault"].as_bool().unwrap_or_default(),
        default_effort: field(value, "defaultReasoningEffort")?.to_owned(),
        efforts: value["supportedReasoningEfforts"]
            .as_array()?
            .iter()
            .filter_map(|option| field(option, "reasoningEffort").map(str::to_owned))
            .collect(),
    })
}

fn field<'a>(value: &'a Value, name: &str) -> Option<&'a str> {
    value.get(name).and_then(Value::as_str)
}

fn parse_thread(value: &Value) -> Result<ThreadSummary, String> {
    let id = field(value, "id").ok_or("Thread missing ID")?.to_owned();
    let title = field(value, "name")
        .filter(|s| !s.is_empty())
        .or_else(|| field(value, "preview").filter(|s| !s.is_empty()))
        .unwrap_or("Untitled chat");
    let title = display_text(title);
    Ok(ThreadSummary { id, title })
}

fn parse_message(item: &Value) -> Option<Message> {
    match field(item, "type")? {
        "userMessage" => {
            let text = item
                .get("content")?
                .as_array()?
                .iter()
                .filter(|input| field(input, "type") == Some("text"))
                .filter_map(|input| field(input, "text"))
                .collect::<Vec<_>>()
                .join("\n");
            (!text.is_empty()).then_some(Message {
                role: Role::User,
                text: display_text(&readable_reply(&text)),
            })
        }
        "agentMessage" => field(item, "text").map(|text| Message {
            role: agent_role(item),
            text: display_text(text),
        }),
        _ => None,
    }
}

pub(crate) fn summarize_work(
    messages: impl IntoIterator<Item = Message>,
    duration_ms: Option<u64>,
    interrupted: bool,
) -> Vec<Message> {
    let mut result: Vec<Message> = Vec::new();
    for message in messages {
        if message.role != Role::Progress {
            result.push(message);
        } else if let Some(last) = result.last_mut().filter(|m| {
            matches!(m.role, Role::Work { .. })
                && m.text.len() + message.text.len() < MAX_DISPLAY_BYTES
        }) {
            last.text.push_str("\n\n");
            last.text.push_str(&message.text);
        } else {
            result.push(Message {
                role: Role::Work { duration_ms },
                text: message.text,
            });
        }
    }
    if interrupted {
        result.push(Message {
            role: Role::Interrupted,
            text: "Turn interrupted".into(),
        });
    }
    result
}

fn agent_role(item: &Value) -> Role {
    if field(item, "phase") == Some("commentary") {
        Role::Progress
    } else {
        Role::Agent
    }
}

fn readable_reply(text: &str) -> String {
    let Some(payload) = text
        .trim()
        .strip_prefix("<send_user_message_question_reply>")
        .and_then(|value| value.strip_suffix("</send_user_message_question_reply>"))
    else {
        return text.to_owned();
    };
    let Ok(Value::Array(replies)) = serde_json::from_str::<Value>(payload.trim()) else {
        return text.to_owned();
    };
    let answers = replies
        .iter()
        .filter_map(|reply| reply.get("answer").and_then(Value::as_str))
        .collect::<Vec<_>>();
    if answers.len() == replies.len() && !answers.is_empty() {
        answers.join("\n\n")
    } else {
        text.to_owned()
    }
}

fn display_text(text: &str) -> String {
    if text.len() <= MAX_DISPLAY_BYTES {
        return text.to_owned();
    }
    let mut end = MAX_DISPLAY_BYTES;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n[Display truncated]", &text[..end])
}

pub(crate) fn append_display_delta(target: &mut String, delta: &str) {
    if target.ends_with("[Display truncated]") {
        return;
    }
    let remaining = MAX_DISPLAY_BYTES.saturating_sub(target.len());
    if delta.len() <= remaining {
        target.push_str(delta);
        return;
    }
    let mut end = remaining;
    while !delta.is_char_boundary(end) {
        end -= 1;
    }
    target.push_str(&delta[..end]);
    target.push_str("\n[Display truncated]");
}

pub(super) fn emit(events: &EventSender<Event>, event: Event) {
    let _ = events.send_blocking(event);
}

#[cfg(test)]
mod tests {
    #[test]
    fn resumed_turn_uses_explicit_picker_settings_and_otherwise_inherits() {
        for explicit in [false, true] {
            let (mut output, mut next_id, mut pending, events, received) = setup();
            pending.insert(
                1,
                Pending::Resume {
                    thread_id: "chat".into(),
                    text: "Hello".into(),
                    settings: if explicit {
                        ModelSettings {
                            model: Some("picked".into()),
                            effort: Some("high".into()),
                        }
                    } else {
                        ModelSettings::default()
                    },
                },
            );
            handle_wire(
                json!({"id":1,"result":{"model":"inherited","reasoningEffort":"medium"}}),
                &mut output,
                &mut next_id,
                &mut pending,
                &events,
            )
            .unwrap();
            let request: Value = serde_json::from_slice(&output).unwrap();
            assert_eq!(request["method"], "turn/start");
            let params = &request["params"];
            assert_eq!(params["threadId"], "chat");
            assert_eq!(params["sandboxPolicy"]["type"], "readOnly");
            if explicit {
                assert_eq!(params["model"], "picked");
                assert_eq!(params["effort"], "high");
            } else {
                assert!(params.get("model").is_none() && params.get("effort").is_none());
            }
            handle_wire(
                json!({"id":request["id"],"result":{"turn":{"id":"turn"}}}),
                &mut output,
                &mut next_id,
                &mut pending,
                &events,
            )
            .unwrap();
            let Event::TurnSettings {
                thread_id,
                settings,
            } = received.try_recv().unwrap()
            else {
                panic!("expected confirmed turn settings");
            };
            assert_eq!(thread_id, "chat");
            assert_eq!(
                settings.model.as_deref(),
                Some(if explicit { "picked" } else { "inherited" })
            );
            assert_eq!(
                settings.effort.as_deref(),
                Some(if explicit { "high" } else { "medium" })
            );
        }
    }

    use super::super::process::{Input, read_lines};
    use super::*;
    use crate::codex::MAX_LINE_BYTES;
    use async_channel::Receiver as EventReceiver;
    use std::sync::mpsc;

    type Harness = (
        Vec<u8>,
        u64,
        std::collections::HashMap<u64, Pending>,
        EventSender<Event>,
        EventReceiver<Event>,
    );

    fn setup() -> Harness {
        let (tx, rx) = async_channel::bounded(16);
        (Vec::new(), 2, std::collections::HashMap::new(), tx, rx)
    }

    #[test]
    fn handshake_uses_verified_fields_and_requests_threads() {
        let (mut output, mut next_id, mut pending, events, received) = setup();
        pending.insert(1, Pending::Initialize);
        handle_wire(json!({"id":1,"result":{"codexHome":"C:/tmp","platformFamily":"windows","platformOs":"windows","userAgent":"codex"}}),&mut output,&mut next_id,&mut pending,&events).unwrap();
        let lines = output
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .map(|line| serde_json::from_slice::<Value>(line).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(lines[0], json!({"method":"initialized"}));
        assert_eq!(lines[1]["method"], "thread/list");
        assert!(matches!(
            received.recv_blocking().unwrap(),
            Event::Connected
        ));
    }

    #[test]
    fn approval_request_is_cancelled() {
        let (mut output, mut next_id, mut pending, events, received) = setup();
        handle_wire(
            json!({"id":7,"method":"item/commandExecution/requestApproval","params":{}}),
            &mut output,
            &mut next_id,
            &mut pending,
            &events,
        )
        .unwrap();
        let response: Value = serde_json::from_slice(&output).unwrap();
        assert_eq!(response["result"]["decision"], "cancel");
        assert!(matches!(received.recv_blocking().unwrap(), Event::Error(_)));
    }

    #[test]
    fn sidebar_list_keeps_first_entry_for_each_chat_id() {
        let (mut output, mut next_id, mut pending, events, received) = setup();
        pending.insert(1, Pending::List);
        handle_wire(
            json!({"id":1,"result":{"data":[
                {"id":"a","name":"Newest title","cwd":"C:/example"},
                {"id":"b","name":"Another chat","cwd":"C:/other"},
                {"id":"a","name":"Older title","cwd":"C:/example"}
            ]}}),
            &mut output,
            &mut next_id,
            &mut pending,
            &events,
        )
        .unwrap();
        let Event::Threads(chats) = received.try_recv().unwrap() else {
            panic!("expected sidebar chats");
        };
        assert_eq!(
            chats
                .iter()
                .map(|chat| (chat.id.as_str(), chat.title.as_str()))
                .collect::<Vec<_>>(),
            [("a", "Newest title"), ("b", "Another chat")]
        );
    }

    #[test]
    fn interrupt_ack_waits_for_turn_completion_and_failure_keeps_identity() {
        let (mut output, mut next_id, mut pending, events, received) = setup();
        for (id, reply) in [
            (1, json!({"id":1,"result":{}})),
            (2, json!({"id":2,"error":{"message":"Turn already ended"}})),
        ] {
            pending.insert(
                id,
                Pending::Interrupt {
                    thread_id: "chat-x".into(),
                    turn_id: "turn-y".into(),
                },
            );
            handle_wire(reply, &mut output, &mut next_id, &mut pending, &events).unwrap();
            if id == 1 {
                assert!(matches!(
                    received.try_recv().unwrap(),
                    Event::InterruptAccepted { thread_id, turn_id }
                    if thread_id == "chat-x" && turn_id == "turn-y"
                ));
                assert!(received.is_empty());
            }
        }
        assert!(
            matches!(received.try_recv().unwrap(), Event::InterruptFailed {
            thread_id, turn_id, ..
        } if thread_id == "chat-x" && turn_id == "turn-y")
        );
    }

    #[test]
    fn interrupt_status_check_requires_a_terminal_status_for_the_requested_turn() {
        let (mut output, mut next_id, mut pending, events, received) = setup();
        for (id, turns, finished) in [
            (1, json!([{"id":"different","status":"completed"}]), false),
            (2, json!([{"id":"target","status":"inProgress"}]), false),
            (3, json!([{"id":"target","status":"interrupted"}]), true),
        ] {
            pending.insert(
                id,
                Pending::CheckInterruptedTurn {
                    thread_id: "chat".into(),
                    turn_id: "target".into(),
                },
            );
            handle_wire(
                json!({"id":id,"result":{"data":turns}}),
                &mut output,
                &mut next_id,
                &mut pending,
                &events,
            )
            .unwrap();
            let event = received.try_recv().unwrap();
            if finished {
                assert!(
                    matches!(event, Event::TurnFinished { thread_id, turn_id, status, .. }
                    if thread_id == "chat" && turn_id == "target" && status == "interrupted")
                );
            } else {
                assert!(
                    matches!(event, Event::InterruptFailed { thread_id, turn_id, .. }
                    if thread_id == "chat" && turn_id == "target")
                );
            }
        }
    }

    #[test]
    fn history_groups_work_without_reordering_answers_and_marks_interruption() {
        let (mut output, mut next_id, mut pending, events, received) = setup();
        pending.insert(
            1,
            Pending::Load {
                thread_id: "chat".into(),
                messages: Vec::new(),
                pages_left: 1,
                prepend: false,
            },
        );
        handle_wire(
            json!({"id":1,"result":{"data":[{
                "id":"turn","status":"interrupted","durationMs":4200,"items":[
                    {"type":"userMessage","content":[{"type":"text","text":"Question"}]},
                    {"type":"agentMessage","phase":"commentary","text":"First update"},
                    {"type":"agentMessage","phase":"commentary","text":"Second update"},
                    {"type":"agentMessage","phase":"final_answer","text":"Partial answer"}
                ]
            }]}}),
            &mut output,
            &mut next_id,
            &mut pending,
            &events,
        )
        .unwrap();
        let Event::Messages { messages, .. } = received.try_recv().unwrap() else {
            panic!("expected chat history");
        };
        assert_eq!(
            messages
                .iter()
                .map(|message| (message.role, message.text.as_str()))
                .collect::<Vec<_>>(),
            [
                (Role::User, "Question"),
                (
                    Role::Work {
                        duration_ms: Some(4200)
                    },
                    "First update\n\nSecond update"
                ),
                (Role::Agent, "Partial answer"),
                (Role::Interrupted, "Turn interrupted"),
            ]
        );
    }

    #[test]
    fn history_failure_identifies_the_chat_without_disconnect() {
        let (mut output, mut next_id, mut pending, events, received) = setup();
        pending.insert(
            1,
            Pending::Load {
                thread_id: "chat-a".into(),
                messages: Vec::new(),
                pages_left: 1,
                prepend: false,
            },
        );
        handle_wire(
            json!({"id":1,"error":{"code":-32602,"message":"History unavailable"}}),
            &mut output,
            &mut next_id,
            &mut pending,
            &events,
        )
        .unwrap();
        assert!(
            matches!(received.try_recv().unwrap(), Event::HistoryFailed {
            thread_id, prepend: false, message,
        } if thread_id == "chat-a" && message == "History unavailable")
        );
        assert!(received.is_empty());
    }

    #[test]
    fn loads_recent_turns_in_conversation_order() {
        let (mut output, mut next_id, mut pending, events, received) = setup();
        pending.insert(
            1,
            Pending::Load {
                thread_id: "thread".into(),
                messages: Vec::new(),
                pages_left: 1,
                prepend: false,
            },
        );
        let response = json!({"id":1,"result":{"data":[
            {"items":[{"type":"userMessage","content":[{"type":"text","text":"new"}]}]},
            {"items":[{"type":"userMessage","content":[{"type":"text","text":"old"}]},{"type":"agentMessage","text":"reply"}]}
        ]}});
        handle_wire(response, &mut output, &mut next_id, &mut pending, &events).unwrap();
        match received.recv_blocking().unwrap() {
            Event::Messages { messages, .. } => assert_eq!(
                messages.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(),
                vec!["old", "reply", "new"]
            ),
            _ => panic!("expected messages"),
        }
    }

    #[test]
    fn full_history_pages_keep_every_user_message_in_order() {
        let (mut output, mut next_id, mut pending, events, received) = setup();
        pending.insert(
            1,
            Pending::Load {
                thread_id: "thread".into(),
                messages: Vec::new(),
                pages_left: 2,
                prepend: false,
            },
        );
        handle_wire(
            json!({"id":1,"result":{"data":[{"items":[
            {"type":"userMessage","content":[{"type":"text","text":"new question one"}]},
            {"type":"userMessage","content":[{"type":"text","text":"new question two"}]},
            {"type":"agentMessage","phase":"final_answer","text":"new answer"}
        ]}],"nextCursor":"older"}}),
            &mut output,
            &mut next_id,
            &mut pending,
            &events,
        )
        .unwrap();
        assert!(received.is_empty());
        let request: Value = serde_json::from_slice(
            output
                .split(|byte| *byte == b'\n')
                .find(|line| !line.is_empty())
                .unwrap(),
        )
        .unwrap();
        assert_eq!(request["params"]["itemsView"], "full");
        assert_eq!(request["params"]["cursor"], "older");
        handle_wire(
            json!({"id":2,"result":{"data":[{"items":[
            {"type":"userMessage","content":[{"type":"text","text":"old question"}]},
            {"type":"agentMessage","phase":"final_answer","text":"old answer"}
        ]}],"nextCursor":null}}),
            &mut output,
            &mut next_id,
            &mut pending,
            &events,
        )
        .unwrap();
        match received.recv_blocking().unwrap() {
            Event::Messages {
                messages,
                older_cursor,
                prepend,
                ..
            } => {
                assert_eq!(
                    messages
                        .iter()
                        .map(|message| message.text.as_str())
                        .collect::<Vec<_>>(),
                    vec![
                        "old question",
                        "old answer",
                        "new question one",
                        "new question two",
                        "new answer"
                    ]
                );
                assert!(older_cursor.is_none());
                assert!(!prepend);
            }
            _ => panic!("expected full history"),
        }
    }

    #[test]
    fn malformed_stream_delta_is_rejected() {
        let (mut output, mut next_id, mut pending, events, _) = setup();
        assert!(
            handle_wire(
                json!({"method":"item/agentMessage/delta","params":{"threadId":"t","turnId":"u"}}),
                &mut output,
                &mut next_id,
                &mut pending,
                &events
            )
            .is_err()
        );
    }

    #[test]
    fn wire_line_limit_is_enforced_before_unbounded_allocation() {
        let (sender, receiver) = mpsc::sync_channel(1);
        read_lines(
            std::io::Cursor::new(vec![b'x'; MAX_LINE_BYTES + 10]),
            sender,
        );
        assert!(matches!(receiver.recv().unwrap(), Input::Wire(Err(_))));
    }

    #[test]
    fn streamed_display_is_bounded() {
        let mut target = String::new();
        append_display_delta(&mut target, &"é".repeat(MAX_DISPLAY_BYTES));
        assert!(target.len() < MAX_DISPLAY_BYTES + 40);
        assert!(target.ends_with("[Display truncated]"));
    }

    #[test]
    fn parses_text_messages_only() {
        assert_eq!(parse_message(&json!({"type":"userMessage","content":[{"type":"text","text":"hello"},{"type":"image","url":"data:"}]})).unwrap().text,"hello");
        assert!(parse_message(&json!({"type":"commandExecution"})).is_none());
    }
    #[test]
    fn presents_structured_question_replies_as_answers() {
        let text = r#"<send_user_message_question_reply>
          [{"question":"Ready?","answer":"Yes"},{"question":"How?","answer":"Manually"}]
          </send_user_message_question_reply>"#;
        let message =
            parse_message(&json!({"type":"userMessage","content":[{"type":"text","text":text}]}))
                .unwrap();
        assert_eq!(message.text, "Yes\n\nManually");
        let malformed =
            "<send_user_message_question_reply>bad JSON</send_user_message_question_reply>";
        assert_eq!(readable_reply(malformed), malformed);
    }

    #[test]
    fn rejects_thread_without_identity() {
        assert!(parse_thread(&json!({"preview":"hello","cwd":"C:/"})).is_err());
    }
}
