//! Version-matched wire requests, responses, and notifications.

mod requests;

pub(super) use requests::Requests;
use std::io::Write;

use async_channel::Sender as EventSender;
use serde_json::{Value, json};

use super::{
    Access, ActivityKind, ActivityState, Event, HistoryTurn, Message, Model, ModelSettings, Prompt,
    ReviewTarget, Role, ThreadSummary, TurnStatus, append_activity,
};

pub(super) enum Pending {
    Initialize,
    List,
    CommandOutput {
        generation: u64,
    },
    Rename {
        id: String,
        name: String,
    },
    Archive(String),
    Library(super::Library),
    LibraryChange(super::Library),
    Models {
        models: Vec<Model>,
        pages_left: u8,
    },
    WorkspaceSettings(Option<std::path::PathBuf>),
    RateLimits,
    AccountTokens,
    AccountRead,
    LoginStart,
    LoginCancel,
    Logout,
    PrepareReview {
        thread_id: String,
        target: ReviewTarget,
    },
    Review {
        thread_id: String,
        early: Vec<Event>,
        early_bytes: usize,
    },
    Load {
        thread_id: String,
        prepend: bool,
    },
    NewThread {
        prompt: Prompt,
        settings: ModelSettings,
        access: Access,
    },
    Resume {
        thread_id: String,
        prompt: Prompt,
        settings: ModelSettings,
        access: Access,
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
        thread: Option<ThreadSummary>,
        early: Vec<Event>,
        early_bytes: usize,
        images: Vec<super::ImageAttachment>,
    },
}

fn write_json(stdin: &mut impl Write, value: Value) -> Result<(), String> {
    serde_json::to_writer(&mut *stdin, &value).map_err(|e| e.to_string())?;
    stdin
        .write_all(b"\n")
        .and_then(|_| stdin.flush())
        .map_err(|e| format!("App Server write failed: {e}"))
}

pub(super) fn handle_wire(
    value: Value,
    stdin: &mut impl Write,
    pending: &mut Requests,
    events: &EventSender<Event>,
) -> Result<(), String> {
    if let Some(method) = value.get("method").and_then(Value::as_str) {
        if let Some(id) = value.get("id") {
            return pending.receive_approval(stdin, events, method, id, &value["params"]);
        }
        let params = &value["params"];
        match method {
            "serverRequest/resolved" => {
                if let Some(thread_id) = field(params, "threadId") {
                    pending.resolve_approval(events, thread_id, &params["requestId"]);
                }
            }
            "account/rateLimits/updated" => {
                emit(
                    events,
                    Event::RateLimits(Ok(super::usage::rate_limits(params))),
                );
            }
            "account/login/completed" => {
                let success = params["success"].as_bool().unwrap_or(false);
                let login_id = field(params, "loginId").map(str::to_owned);
                let error = field(params, "error").map(display_text);
                emit(
                    events,
                    Event::LoginCompleted {
                        login_id,
                        success,
                        error,
                    },
                );
            }
            "thread/tokenUsage/updated" => {
                if let Some(thread_id) = field(params, "threadId") {
                    emit(
                        events,
                        Event::ThreadTokens {
                            thread_id: thread_id.into(),
                            usage: super::usage::tokens(&params["tokenUsage"]),
                        },
                    );
                }
            }
            "item/agentMessage/delta" => {
                if let (Some(thread_id), Some(turn_id), Some(item_id), Some(text)) = (
                    field(params, "threadId"),
                    field(params, "turnId"),
                    field(params, "itemId"),
                    field(params, "delta"),
                ) {
                    emit_turn(
                        pending,
                        events,
                        Event::Delta {
                            item_id: item_id.into(),
                            thread_id: thread_id.into(),
                            turn_id: turn_id.into(),
                            text: text.into(),
                        },
                    )?;
                } else {
                    return Err("Malformed agent message delta".into());
                }
            }
            "item/started" | "item/completed" => {
                let item = &params["item"];
                let message =
                    if field(item, "type") == Some("agentMessage") && method == "item/completed" {
                        field(item, "text").map(|text| Message {
                            role: agent_role(item),
                            text: text.into(),
                        })
                    } else {
                        super::activity::parse_item(item, method == "item/completed")
                    };
                if let Some(message) = message {
                    if let (Some(thread_id), Some(turn_id), Some(item_id)) = (
                        field(params, "threadId"),
                        field(params, "turnId"),
                        field(item, "id"),
                    ) {
                        emit_turn(
                            pending,
                            events,
                            Event::AgentMessage {
                                item_id: item_id.into(),
                                role: message.role,
                                thread_id: thread_id.into(),
                                turn_id: turn_id.into(),
                                text: message.text,
                            },
                        )?;
                    } else {
                        return Err("Malformed App Server thread item".into());
                    }
                }
            }
            "item/commandExecution/outputDelta" | "item/fileChange/outputDelta" => {
                if let (Some(thread_id), Some(turn_id), Some(item_id), Some(delta)) = (
                    field(params, "threadId"),
                    field(params, "turnId"),
                    field(params, "itemId"),
                    field(params, "delta"),
                ) {
                    let mut text = String::new();
                    append_activity(&mut text, delta);
                    emit_turn(
                        pending,
                        events,
                        Event::ActivityOutput {
                            thread_id: thread_id.into(),
                            turn_id: turn_id.into(),
                            item_id: item_id.into(),
                            text,
                        },
                    )?;
                }
            }
            "turn/diff/updated" => {
                if let (Some(thread_id), Some(turn_id), Some(diff)) = (
                    field(params, "threadId"),
                    field(params, "turnId"),
                    field(params, "diff"),
                ) && !diff.is_empty()
                {
                    let mut text = String::new();
                    append_activity(&mut text, diff);
                    emit_turn(
                        pending,
                        events,
                        Event::AgentMessage {
                            thread_id: thread_id.into(),
                            turn_id: turn_id.into(),
                            item_id: format!("turn-diff:{turn_id}"),
                            text,
                            role: Role::Activity(ActivityKind::Diff, ActivityState::Completed),
                        },
                    )?;
                }
            }
            "turn/completed" => {
                if let (Some(thread_id), Some(turn_id), Some(status)) = (
                    field(params, "threadId"),
                    field(&params["turn"], "id"),
                    field(&params["turn"], "status"),
                ) {
                    pending.resolve_turn(events, thread_id, turn_id);
                    emit_turn(
                        pending,
                        events,
                        Event::TurnFinished {
                            thread_id: thread_id.into(),
                            turn_id: turn_id.into(),
                            status: parse_turn_status(status),
                            duration_ms: params["turn"]["durationMs"].as_u64(),
                        },
                    )?;
                } else {
                    return Err("Malformed turn completion".into());
                }
            }
            "error" => emit(
                events,
                Event::Notice(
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
    let Some(kind) = pending.receive(id)? else {
        return Ok(());
    };
    if let Some(error) = value.get("error") {
        return request_failed(
            kind,
            field(error, "message").unwrap_or("Unknown App Server error"),
            false,
            events,
        );
    }
    let result = value
        .get("result")
        .ok_or("App Server response missing result")?;
    match kind {
        Pending::PrepareReview { thread_id, target } => {
            pending.send(
                stdin,
                "review/start",
                json!({
                    "threadId":thread_id,"delivery":"inline","target":target.wire(),
                }),
                Pending::Review {
                    thread_id,
                    early: Vec::new(),
                    early_bytes: 0,
                },
            )?;
        }
        Pending::Review {
            thread_id, early, ..
        } => {
            let turn_id = field(&result["turn"], "id").ok_or("Review start missing turn ID")?;
            if field(result, "reviewThreadId") != Some(&thread_id) {
                return Err("App Server returned an unexpected review chat".into());
            }
            emit(
                events,
                Event::ReviewAccepted {
                    thread_id,
                    turn_id: turn_id.into(),
                },
            );
            for event in early {
                if turn_scope(&event).is_some_and(|(_, id, _)| id == turn_id) {
                    emit(events, event);
                }
            }
        }
        Pending::RateLimits => emit(
            events,
            Event::RateLimits(Ok(super::usage::rate_limits(result))),
        ),
        Pending::AccountTokens => emit(
            events,
            Event::AccountTokens(Ok(result["summary"]["lifetimeTokens"].as_u64())),
        ),
        Pending::AccountRead => emit(
            events,
            Event::AccountStatus(Ok(parse_account_status(result))),
        ),
        Pending::LoginStart => emit(events, Event::LoginStarted(parse_login_start(result))),
        Pending::LoginCancel => {}
        Pending::Logout => emit(events, Event::LoggedOut(Ok(()))),
        Pending::Initialize => {
            for name in ["codexHome", "platformFamily", "platformOs", "userAgent"] {
                if field(result, name).is_none() {
                    return Err(format!("App Server initialize missing {name}"));
                }
            }
            write_json(stdin, json!({"method":"initialized"}))?;
            emit(events, Event::Connected);
            pending.send(stdin, "thread/list", json!({"limit":50}), Pending::List)?;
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
        Pending::CommandOutput { generation } => {
            let output = match (
                field(result, "stdout"),
                field(result, "stderr"),
                result["exitCode"].as_i64(),
            ) {
                (Some(stdout), Some(stderr), Some(code)) => {
                    use std::fmt::Write as _;
                    let mut output = String::new();
                    append_activity(&mut output, stdout);
                    append_activity(&mut output, stderr);
                    let _ = write!(output, "\nExit code: {code}");
                    Ok(output)
                }
                _ => Err("Invalid command output from App Server".into()),
            };
            emit(events, Event::CommandOutput { generation, output });
        }
        Pending::Rename { id, name } => emit(events, Event::ThreadRenamed { id, name }),
        Pending::Archive(id) => emit(events, Event::ThreadArchived(id)),
        Pending::LibraryChange(kind) => emit(events, Event::LibraryChanged(kind)),
        Pending::Library(kind) => emit(
            events,
            Event::Library {
                kind,
                entries: kind.parse(result),
            },
        ),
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
                pending.send(
                    stdin,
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
        Pending::WorkspaceSettings(cwd) => {
            let config = &result["config"];
            emit(
                events,
                Event::WorkspaceSettings(cwd, read_settings(config, "model_reasoning_effort")),
            );
        }
        Pending::Load { thread_id, prepend } => {
            let data = result
                .get("data")
                .and_then(Value::as_array)
                .ok_or("Invalid turn list")?;
            let turns = data
                .iter()
                .rev()
                .map(|turn| HistoryTurn {
                    messages: turn
                        .get("items")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(parse_message)
                        .collect(),
                    status: field(turn, "status").map(parse_turn_status),
                    duration_ms: turn["durationMs"].as_u64(),
                })
                .collect::<Vec<_>>();
            let older_cursor = result
                .get("nextCursor")
                .and_then(Value::as_str)
                .map(str::to_owned);
            emit(
                events,
                Event::History {
                    thread_id,
                    turns,
                    older_cursor,
                    prepend,
                },
            );
        }
        Pending::NewThread {
            prompt,
            settings,
            access,
        } => {
            let thread = parse_thread(&result["thread"])?;
            let id = thread.id.clone();
            start_turn(
                stdin,
                pending,
                SendTurn {
                    thread_id: id,
                    prompt,
                    settings,
                    thread: Some(thread),
                    access,
                },
                result,
            )?;
        }
        Pending::Resume {
            thread_id,
            prompt,
            settings,
            access,
        } => start_turn(
            stdin,
            pending,
            SendTurn {
                thread_id,
                prompt,
                settings,
                thread: None,
                access,
            },
            result,
        )?,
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
            let status = turn
                .and_then(|turn| field(turn, "status"))
                .map(parse_turn_status);
            let event = match status {
                Some(status) if status.is_terminal() => Event::TurnFinished {
                    thread_id,
                    turn_id,
                    status,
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
            thread,
            early,
            images,
            ..
        } => {
            let turn_id = field(&result["turn"], "id").ok_or("Turn start missing ID")?;
            pending.retain_turn_images(thread_id.clone(), turn_id.to_owned(), images);
            emit(
                events,
                Event::TurnAccepted {
                    thread_id,
                    turn_id: turn_id.into(),
                    thread,
                    settings,
                },
            );
            for event in early {
                if turn_scope(&event).is_some_and(|(_, id, _)| id == turn_id) {
                    emit(events, event);
                }
            }
        }
    }
    Ok(())
}

struct SendTurn {
    thread_id: String,
    prompt: Prompt,
    settings: ModelSettings,
    thread: Option<ThreadSummary>,
    access: Access,
}

fn start_turn(
    stdin: &mut impl Write,
    pending: &mut Requests,
    send: SendTurn,
    thread_settings: &Value,
) -> Result<(), String> {
    let SendTurn {
        thread_id,
        prompt,
        settings,
        thread,
        access,
    } = send;
    let mut input = Vec::with_capacity(prompt.images.len() + 1);
    if !prompt.text.is_empty() {
        input.push(json!({"type":"text","text":prompt.text}));
    }
    for attachment in &prompt.images {
        input.push(json!({"type":"localImage","path":attachment.path()}));
    }
    let mut params = json!({"threadId":thread_id,"input":input,"approvalPolicy":access.approval_policy(),"sandboxPolicy":access.policy()});
    let mut effective = read_settings(thread_settings, "reasoningEffort");
    if let Some(model) = settings.model {
        params["model"] = json!(model);
        effective.model = Some(model);
    }
    if let Some(effort) = settings.effort {
        params["effort"] = json!(effort);
        effective.effort = Some(effort);
    }
    pending.send(
        stdin,
        "turn/start",
        params,
        Pending::StartTurn {
            thread_id,
            settings: effective,
            thread,
            early: Vec::new(),
            early_bytes: 0,
            images: prompt.images,
        },
    )
}

fn turn_scope(event: &Event) -> Option<(&str, &str, usize)> {
    match event {
        Event::Delta {
            thread_id,
            turn_id,
            item_id,
            text,
            ..
        }
        | Event::AgentMessage {
            thread_id,
            turn_id,
            item_id,
            text,
            ..
        }
        | Event::ActivityOutput {
            thread_id,
            turn_id,
            item_id,
            text,
        } => Some((
            thread_id,
            turn_id,
            thread_id.len() + turn_id.len() + item_id.len() + text.len(),
        )),
        Event::TurnFinished {
            thread_id,
            turn_id,
            status,
            ..
        } => Some((
            thread_id,
            turn_id,
            thread_id.len() + turn_id.len() + status.label().len(),
        )),
        _ => None,
    }
}

fn emit_turn(
    pending: &mut Requests,
    events: &EventSender<Event>,
    event: Event,
) -> Result<(), String> {
    let (target, _, bytes) = turn_scope(&event).expect("turn notification");
    for request in pending.kinds_mut() {
        if let Pending::StartTurn {
            thread_id,
            early,
            early_bytes,
            ..
        }
        | Pending::Review {
            thread_id,
            early,
            early_bytes,
        } = request
            && thread_id == target
        {
            // Some notifications precede the response that identifies our turn.
            if early.len() == 256 || *early_bytes + bytes > super::MAX_LINE_BYTES {
                return Err("Too many notifications before turn acceptance".into());
            }
            *early_bytes += bytes;
            early.push(event);
            return Ok(());
        }
    }
    emit(events, event);
    Ok(())
}

fn request_failed(
    request: Pending,
    message: &str,
    timed_out: bool,
    events: &EventSender<Event>,
) -> Result<(), String> {
    let event = match request {
        Pending::Initialize => {
            return Err(format!(
                "App Server initialization failed: {}",
                display_text(message)
            ));
        }
        Pending::List => Event::Notice(format!("Could not list chats: {}", display_text(message))),
        Pending::Models { .. } => Event::Models(Err(display_text(message))),
        Pending::CommandOutput { generation } => Event::CommandOutput {
            generation,
            output: Err(display_text(message)),
        },
        Pending::Rename { .. } => Event::Notice(format!(
            "Could not confirm thread rename: {}",
            display_text(message)
        )),
        Pending::Archive(id) => Event::ThreadArchiveFailed(id, display_text(message)),
        Pending::LibraryChange(_) => Event::Notice(format!(
            "Could not confirm extension change: {}",
            display_text(message)
        )),
        Pending::Library(kind) => Event::Library {
            kind,
            entries: Err(display_text(message)),
        },
        Pending::WorkspaceSettings(_) => return Ok(()),
        Pending::Review { .. } if timed_out => {
            return Err("Review start timed out. Check chat history before trying again.".into());
        }
        Pending::PrepareReview { .. } | Pending::Review { .. } => {
            Event::ReviewRejected(display_text(message))
        }
        Pending::RateLimits => Event::RateLimits(Err(display_text(message))),
        Pending::AccountTokens => Event::AccountTokens(Err(display_text(message))),
        Pending::AccountRead => Event::AccountStatus(Err(display_text(message))),
        Pending::LoginStart => Event::LoginStarted(Err(display_text(message))),
        Pending::LoginCancel => return Ok(()),
        Pending::Logout => Event::LoggedOut(Err(display_text(message))),
        Pending::Interrupt { thread_id, turn_id }
        | Pending::CheckInterruptedTurn { thread_id, turn_id } => Event::InterruptFailed {
            thread_id,
            turn_id,
            message: display_text(message),
        },
        Pending::Load { thread_id, prepend }
            if !timed_out && message.contains("not materialized yet") =>
        {
            Event::History {
                thread_id,
                turns: Vec::new(),
                older_cursor: None,
                prepend,
            }
        }
        Pending::Load { thread_id, prepend } => Event::HistoryFailed {
            thread_id,
            prepend,
            message: display_text(message),
        },
        Pending::NewThread { .. } | Pending::StartTurn { .. } if timed_out => {
            return Err(
                "Send timed out. Restart OpenCodex and check chat history before retrying.".into(),
            );
        }
        Pending::NewThread { .. } | Pending::Resume { .. } | Pending::StartTurn { .. } => {
            Event::SendRejected(display_text(message))
        }
    };
    emit(events, event);
    Ok(())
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

fn parse_turn_status(status: &str) -> TurnStatus {
    match status {
        "completed" => TurnStatus::Completed,
        "interrupted" => TurnStatus::Interrupted,
        "failed" => TurnStatus::Failed,
        "inProgress" => TurnStatus::InProgress,
        other => TurnStatus::Other(other.to_owned()),
    }
}

fn parse_thread(value: &Value) -> Result<ThreadSummary, String> {
    let id = field(value, "id").ok_or("Thread missing ID")?.to_owned();
    let title = field(value, "name")
        .filter(|s| !s.is_empty())
        .or_else(|| field(value, "preview").filter(|s| !s.is_empty()))
        .unwrap_or("Untitled chat");
    let title = display_text(title);
    let cwd = field(value, "cwd")
        .filter(|path| !path.is_empty())
        .map(Into::into);
    Ok(ThreadSummary { id, title, cwd })
}

fn parse_account_status(result: &Value) -> super::AccountStatus {
    let requires_openai_auth = result["requiresOpenaiAuth"].as_bool().unwrap_or(true);
    let account = result.get("account").and_then(|acc| {
        let kind = field(acc, "type")?.to_owned();
        Some(super::AccountInfo {
            kind,
            email: field(acc, "email")
                .filter(|s| !s.is_empty())
                .map(display_text),
            plan_type: field(acc, "planType")
                .filter(|s| !s.is_empty() && *s != "unknown")
                .map(display_text),
            workspace_name: field(acc, "workspaceName")
                .filter(|s| !s.is_empty())
                .map(display_text),
        })
    });
    super::AccountStatus {
        account,
        requires_openai_auth,
    }
}

fn parse_login_start(result: &Value) -> Result<super::LoginStartInfo, String> {
    match field(result, "type") {
        Some("apiKey") => Ok(super::LoginStartInfo {
            login_id: None,
            auth_url: None,
            verification_url: None,
            user_code: None,
            immediate: true,
        }),
        Some("chatgpt") => {
            let login_id = field(result, "loginId")
                .ok_or("Login response missing loginId")?
                .to_owned();
            let auth_url = field(result, "authUrl")
                .ok_or("Login response missing authUrl")?
                .to_owned();
            Ok(super::LoginStartInfo {
                login_id: Some(login_id),
                auth_url: Some(auth_url),
                verification_url: None,
                user_code: None,
                immediate: false,
            })
        }
        Some("chatgptDeviceCode") => {
            let login_id = field(result, "loginId")
                .ok_or("Device code response missing loginId")?
                .to_owned();
            let verification_url = field(result, "verificationUrl")
                .ok_or("Device code response missing verificationUrl")?
                .to_owned();
            let user_code = field(result, "userCode")
                .ok_or("Device code response missing userCode")?
                .to_owned();
            Ok(super::LoginStartInfo {
                login_id: Some(login_id),
                auth_url: None,
                verification_url: Some(verification_url),
                user_code: Some(user_code),
                immediate: false,
            })
        }
        Some(other) => Err(format!("Unsupported login response type: {other}")),
        None => Err("Login response missing type".into()),
    }
}

fn parse_message(item: &Value) -> Option<Message> {
    match field(item, "type")? {
        "userMessage" => {
            let content = item.get("content")?.as_array()?;
            let text = content
                .iter()
                .filter(|input| field(input, "type") == Some("text"))
                .filter_map(|input| field(input, "text"))
                .collect::<Vec<_>>()
                .join("\n");
            if text.is_empty()
                && content
                    .iter()
                    .any(|input| matches!(field(input, "type"), Some("image" | "localImage")))
            {
                Some(Message {
                    role: Role::User,
                    text: "Image attachment".into(),
                })
            } else {
                (!text.is_empty()).then_some(Message {
                    role: Role::User,
                    text,
                })
            }
        }
        "agentMessage" => field(item, "text").map(|text| Message {
            role: agent_role(item),
            text: text.into(),
        }),
        _ => super::activity::parse_item(item, true),
    }
}

fn agent_role(item: &Value) -> Role {
    if field(item, "phase") == Some("commentary") {
        Role::Progress
    } else {
        Role::Agent
    }
}

fn display_text(text: &str) -> String {
    const MAX_METADATA_BYTES: usize = 64 * 1024;
    if text.len() <= MAX_METADATA_BYTES {
        text.to_owned()
    } else {
        let end = text.floor_char_boundary(MAX_METADATA_BYTES);
        format!("{}\n[Display truncated]", &text[..end])
    }
}

pub(super) fn emit(events: &EventSender<Event>, event: Event) {
    let _ = events.send_blocking(event);
}

#[cfg(test)]
mod tests {
    #[test]
    fn resumed_turn_uses_explicit_picker_settings_and_otherwise_inherits() {
        for explicit in [false, true] {
            let (mut output, mut pending, events, received) = setup();
            pending.insert(
                1,
                Pending::Resume {
                    access: Default::default(),
                    thread_id: "chat".into(),
                    prompt: Prompt {
                        text: "Hello".into(),
                        ..Prompt::default()
                    },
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
                &mut pending,
                &events,
            )
            .unwrap();
            let Event::TurnAccepted {
                thread_id,
                settings,
                ..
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

    type Harness = (Vec<u8>, Requests, EventSender<Event>, EventReceiver<Event>);

    fn setup() -> Harness {
        let (tx, rx) = async_channel::bounded(16);
        (Vec::new(), Requests::default(), tx, rx)
    }

    #[test]
    fn image_only_turn_uses_a_local_image_without_blank_text() {
        let (mut output, mut pending, events, _) = setup();
        let image = crate::codex::ImageAttachment::from_bytes(
            "Clipboard",
            b"\x89PNG\r\n\x1a\nfixture",
            1024,
        )
        .unwrap();
        pending.insert(
            1,
            Pending::Resume {
                access: Default::default(),
                thread_id: "chat".into(),
                prompt: Prompt {
                    text: String::new(),
                    images: vec![image.clone()],
                },
                settings: ModelSettings::default(),
            },
        );
        handle_wire(
            json!({"id":1,"result":{"model":"inherited"}}),
            &mut output,
            &mut pending,
            &events,
        )
        .unwrap();
        let request: Value = serde_json::from_slice(&output).unwrap();
        assert_eq!(request["method"], "turn/start");
        assert_eq!(
            request["params"]["input"],
            json!([{"type":"localImage","path":image.path()}])
        );
        assert_eq!(request["params"]["sandboxPolicy"]["type"], "readOnly");
        let item =
            json!({"type":"userMessage","content":[{"type":"localImage","path":"example.png"}]});
        assert_eq!(parse_message(&item).unwrap().text, "Image attachment");
    }

    #[test]
    fn a_new_chat_and_its_early_notifications_wait_for_confirmed_turn_identity() {
        let (mut output, mut pending, events, received) = setup();
        pending.insert(
            1,
            Pending::NewThread {
                access: Default::default(),
                prompt: Prompt {
                    text: "Hello".into(),
                    ..Prompt::default()
                },
                settings: ModelSettings::default(),
            },
        );
        handle_wire(
            json!({"id":1,"result":{"thread":{"id":"chat"}}}),
            &mut output,
            &mut pending,
            &events,
        )
        .unwrap();
        assert!(received.is_empty());

        for message in [
            json!({"method":"turn/completed","params":{"threadId":"chat","turn":{"id":"unrelated","status":"completed"}}}),
            json!({"method":"item/agentMessage/delta","params":{"threadId":"chat","turnId":"accepted","itemId":"a","delta":"Hello"}}),
            json!({"method":"turn/completed","params":{"threadId":"chat","turn":{"id":"accepted","status":"completed"}}}),
        ] {
            handle_wire(message, &mut output, &mut pending, &events).unwrap();
            assert!(received.is_empty());
        }
        handle_wire(
            json!({"id":2,"result":{"turn":{"id":"accepted"}}}),
            &mut output,
            &mut pending,
            &events,
        )
        .unwrap();
        assert!(matches!(received.try_recv().unwrap(), Event::TurnAccepted {
            turn_id, thread: Some(thread), ..
        } if turn_id == "accepted" && thread.id == "chat"));
        assert!(
            matches!(received.try_recv().unwrap(), Event::Delta { turn_id, text, .. }
            if turn_id == "accepted" && text == "Hello")
        );
        assert!(
            matches!(received.try_recv().unwrap(), Event::TurnFinished { turn_id, .. } if turn_id == "accepted")
        );
        assert!(received.is_empty());
    }

    #[test]
    fn confirmed_send_rejections_are_scoped_and_never_publish_a_new_chat() {
        let requests = [
            Pending::NewThread {
                access: Default::default(),
                prompt: Prompt {
                    text: "Hello".into(),
                    ..Prompt::default()
                },
                settings: ModelSettings::default(),
            },
            Pending::Resume {
                access: Default::default(),
                thread_id: "chat".into(),
                prompt: Prompt {
                    text: "Hello".into(),
                    ..Prompt::default()
                },
                settings: ModelSettings::default(),
            },
            Pending::StartTurn {
                thread_id: "chat".into(),
                thread: Some(ThreadSummary {
                    cwd: None,
                    id: "chat".into(),
                    title: "New".into(),
                }),
                settings: ModelSettings::default(),
                early: vec![],
                early_bytes: 0,
                images: vec![],
            },
        ];
        for kind in requests {
            let (mut output, mut pending, events, received) = setup();
            pending.insert(1, kind);
            handle_wire(
                json!({"id":1,"error":{"message":"Model unavailable"}}),
                &mut output,
                &mut pending,
                &events,
            )
            .unwrap();
            assert!(
                matches!(received.try_recv().unwrap(), Event::SendRejected(error) if error == "Model unavailable")
            );
            assert!(received.is_empty() && output.is_empty());
        }
    }

    #[test]
    fn handshake_uses_verified_fields_and_requests_threads() {
        let (mut output, mut pending, events, received) = setup();
        pending.insert(1, Pending::Initialize);
        handle_wire(json!({"id":1,"result":{"codexHome":"C:/tmp","platformFamily":"windows","platformOs":"windows","userAgent":"codex"}}),&mut output,&mut pending,&events).unwrap();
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
        let (mut output, mut pending, events, received) = setup();
        handle_wire(
            json!({"id":7,"method":"item/commandExecution/requestApproval","params":{}}),
            &mut output,
            &mut pending,
            &events,
        )
        .unwrap();
        let response: Value = serde_json::from_slice(&output).unwrap();
        assert_eq!(response["result"]["decision"], "cancel");
        assert!(matches!(
            received.recv_blocking().unwrap(),
            Event::Notice(_)
        ));
    }

    #[test]
    fn sidebar_list_keeps_first_entry_for_each_chat_id() {
        let (mut output, mut pending, events, received) = setup();
        pending.insert(1, Pending::List);
        handle_wire(
            json!({"id":1,"result":{"data":[
                {"id":"a","name":"Newest title","cwd":"C:/example"},
                {"id":"b","name":"Another chat","cwd":"C:/other"},
                {"id":"a","name":"Older title","cwd":"C:/example"}
            ]}}),
            &mut output,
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
        let (mut output, mut pending, events, received) = setup();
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
            handle_wire(reply, &mut output, &mut pending, &events).unwrap();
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
        let (mut output, mut pending, events, received) = setup();
        for (id, turns, finished) in [
            (1, json!([{"id":"different","status":"completed"}]), false),
            (2, json!([{"id":"target","status":"inProgress"}]), false),
            (3, json!([{"id":"target","status":"unknown"}]), false),
            (4, json!([{"id":"target","status":"interrupted"}]), true),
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
                &mut pending,
                &events,
            )
            .unwrap();
            let event = received.try_recv().unwrap();
            if finished {
                assert!(
                    matches!(event, Event::TurnFinished { thread_id, turn_id, status, .. }
                    if thread_id == "chat" && turn_id == "target" && status == TurnStatus::Interrupted)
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
    fn live_completion_preserves_an_unrecognized_status() {
        let (mut output, mut pending, events, received) = setup();
        handle_wire(
            json!({"method":"turn/completed","params":{
                "threadId":"chat","turn":{"id":"turn","status":"futureStatus"}
            }}),
            &mut output,
            &mut pending,
            &events,
        )
        .unwrap();
        assert!(matches!(received.try_recv().unwrap(),
            Event::TurnFinished { status: TurnStatus::Other(status), .. } if status == "futureStatus"));
    }

    #[test]
    fn history_exposes_turn_status_duration_and_message_phase() {
        let (mut output, mut pending, events, received) = setup();
        pending.insert(
            1,
            Pending::Load {
                thread_id: "chat".into(),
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
            &mut pending,
            &events,
        )
        .unwrap();
        let Event::History { turns, .. } = received.try_recv().unwrap() else {
            panic!("expected chat history");
        };
        let [turn] = turns.as_slice() else {
            panic!("expected one turn");
        };
        assert_eq!(turn.status, Some(TurnStatus::Interrupted));
        assert_eq!(turn.duration_ms, Some(4_200));
        assert_eq!(
            turn.messages
                .iter()
                .map(|message| (message.role, message.text.as_str()))
                .collect::<Vec<_>>(),
            [
                (Role::User, "Question"),
                (Role::Progress, "First update"),
                (Role::Progress, "Second update"),
                (Role::Agent, "Partial answer"),
            ]
        );
    }

    #[test]
    fn history_failure_identifies_the_chat_without_disconnect() {
        let (mut output, mut pending, events, received) = setup();
        pending.insert(
            1,
            Pending::Load {
                thread_id: "chat-a".into(),
                prepend: false,
            },
        );
        handle_wire(
            json!({"id":1,"error":{"code":-32602,"message":"History unavailable"}}),
            &mut output,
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
        let (mut output, mut pending, events, received) = setup();
        pending.insert(
            1,
            Pending::Load {
                thread_id: "thread".into(),
                prepend: false,
            },
        );
        let response = json!({"id":1,"result":{"data":[
            {"items":[{"type":"userMessage","content":[{"type":"text","text":"new"}]}]},
            {"items":[{"type":"userMessage","content":[{"type":"text","text":"old"}]},{"type":"agentMessage","text":"reply"}]}
        ]}});
        handle_wire(response, &mut output, &mut pending, &events).unwrap();
        match received.recv_blocking().unwrap() {
            Event::History { turns, .. } => assert_eq!(
                turns
                    .iter()
                    .flat_map(|turn| &turn.messages)
                    .map(|m| m.text.as_str())
                    .collect::<Vec<_>>(),
                vec!["old", "reply", "new"]
            ),
            _ => panic!("expected messages"),
        }
    }

    #[test]
    fn full_history_pages_keep_every_user_message_in_order() {
        let (mut output, mut pending, events, received) = setup();
        pending.insert(
            1,
            Pending::Load {
                thread_id: "thread".into(),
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
            &mut pending,
            &events,
        )
        .unwrap();
        let Event::History {
            turns,
            older_cursor,
            prepend,
            ..
        } = received.try_recv().unwrap()
        else {
            panic!("expected latest page");
        };
        assert_eq!(
            turns
                .iter()
                .flat_map(|turn| &turn.messages)
                .map(|message| message.text.as_str())
                .collect::<Vec<_>>(),
            ["new question one", "new question two", "new answer"]
        );
        assert_eq!(older_cursor.as_deref(), Some("older"));
        assert!(!prepend);
        assert!(
            output.is_empty(),
            "history must wait for the UI to ask for the next page"
        );

        pending.insert(
            2,
            Pending::Load {
                thread_id: "thread".into(),
                prepend: true,
            },
        );
        handle_wire(
            json!({"id":2,"result":{"data":[{"items":[
                {"type":"userMessage","content":[{"type":"text","text":"old question"}]},
                {"type":"agentMessage","phase":"final_answer","text":"old answer"}
            ]}],"nextCursor":null}}),
            &mut output,
            &mut pending,
            &events,
        )
        .unwrap();
        let Event::History {
            turns,
            older_cursor,
            prepend,
            ..
        } = received.try_recv().unwrap()
        else {
            panic!("expected older page");
        };
        assert_eq!(
            turns
                .iter()
                .flat_map(|turn| &turn.messages)
                .map(|message| message.text.as_str())
                .collect::<Vec<_>>(),
            ["old question", "old answer"]
        );
        assert!(older_cursor.is_none() && prepend);
        assert!(output.is_empty());
    }

    #[test]
    fn malformed_stream_delta_is_rejected() {
        let (mut output, mut pending, events, _) = setup();
        assert!(
            handle_wire(
                json!({"method":"item/agentMessage/delta","params":{"threadId":"t","turnId":"u"}}),
                &mut output,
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
    fn keeps_long_live_and_historical_text_intact() {
        let text = format!("{} tail", "Ã©".repeat(40_000));
        for item in [
            json!({"type":"agentMessage","text":text}),
            json!({"type":"userMessage","content":[{"type":"text","text":text}]}),
        ] {
            assert_eq!(parse_message(&item).unwrap().text, text);
        }
        let (mut output, mut pending, events, received) = setup();
        handle_wire(json!({"method":"item/completed","params":{
            "threadId":"chat","turnId":"turn","item":{"id":"item","type":"agentMessage","text":text}
        }}), &mut output, &mut pending, &events).unwrap();
        assert!(
            matches!(received.try_recv().unwrap(), Event::AgentMessage { text: completed, .. } if completed == text)
        );
    }

    #[test]
    fn parses_text_messages_and_supported_activity() {
        assert_eq!(parse_message(&json!({"type":"userMessage","content":[{"type":"text","text":"hello"},{"type":"image","url":"data:"}]})).unwrap().text,"hello");
        let command = parse_message(&json!({"type":"commandExecution","command":"echo fixture","status":"completed","aggregatedOutput":"fixture"})).unwrap();
        assert_eq!(
            command.role,
            Role::Activity(ActivityKind::Command, ActivityState::Completed)
        );
        assert!(command.text.contains("echo fixture"));
    }
    #[test]
    fn preserves_structured_question_reply_source() {
        let text = r#"<send_user_message_question_reply>
          [{"question":"Ready?","answer":"Yes"},{"question":"How?","answer":"Manually"}]
          </send_user_message_question_reply>"#;
        let message =
            parse_message(&json!({"type":"userMessage","content":[{"type":"text","text":text}]}))
                .unwrap();
        assert_eq!(message.text, text);
    }

    #[test]
    fn rejects_thread_without_identity() {
        assert!(parse_thread(&json!({"preview":"hello","cwd":"C:/"})).is_err());
    }
}
