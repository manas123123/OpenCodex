//! Child lifecycle, bounded queues, and stdio I/O.

#[cfg(windows)]
mod job;

use std::{
    io::{BufRead, BufReader, Read},
    process::{Command as ProcessCommand, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    thread,
    time::{Duration, Instant},
};

use async_channel::{Receiver as EventReceiver, Sender as EventSender};
use serde_json::{Value, json};

use super::protocol::{Pending, emit, handle_wire, request};
use super::{
    Event, MAX_LINE_BYTES, MAX_PROMPT_BYTES, ModelSettings, SCHEMA_SHA256, SUPPORTED_VERSION,
};

pub(super) enum Command {
    List,
    Models,
    Load(String),
    LoadOlder {
        thread_id: String,
        cursor: String,
    },
    Send {
        thread_id: Option<String>,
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
    Shutdown,
}

pub(super) enum Input {
    Command(Command),
    Wire(Result<Value, String>),
}

pub(crate) struct Client {
    commands: SyncSender<Input>,
    pub events: EventReceiver<Event>,
    workspace: String,
}

impl Client {
    pub fn launch() -> Self {
        let workspace = std::env::var_os("OPENCODEX_WORKSPACE")
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::current_dir().ok())
            .and_then(|path| path.canonicalize().ok().filter(|path| path.is_dir()))
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_default();
        let (commands, input) = mpsc::sync_channel(256);
        let (events, event_rx) = async_channel::bounded(256);
        let wire_sender = commands.clone();
        let worker_workspace = workspace.clone();
        thread::spawn(move || run(input, wire_sender, events, worker_workspace));
        Self {
            commands,
            events: event_rx,
            workspace,
        }
    }

    pub fn list(&self) -> Result<(), String> {
        self.enqueue(Command::List)
    }
    pub fn models(&self) -> Result<(), String> {
        self.enqueue(Command::Models)
    }
    pub fn load(&self, id: String) -> Result<(), String> {
        self.enqueue(Command::Load(id))
    }
    pub fn load_older(&self, thread_id: String, cursor: String) -> Result<(), String> {
        self.enqueue(Command::LoadOlder { thread_id, cursor })
    }
    pub fn interrupt(&self, thread_id: String, turn_id: String) -> Result<(), String> {
        self.enqueue(Command::Interrupt { thread_id, turn_id })
    }

    pub fn check_interrupted_turn(&self, thread_id: String, turn_id: String) -> Result<(), String> {
        self.enqueue(Command::CheckInterruptedTurn { thread_id, turn_id })
    }
    pub fn send(
        &self,
        thread_id: Option<String>,
        text: String,
        settings: ModelSettings,
    ) -> Result<(), String> {
        if text.trim().is_empty() {
            return Err("Message is empty".into());
        }
        if text.len() > MAX_PROMPT_BYTES {
            return Err("Message exceeds the 16 KiB first-slice limit".into());
        }
        if thread_id.is_none() && self.workspace.is_empty() {
            return Err(
                "Set OPENCODEX_WORKSPACE to an existing folder before starting a chat".into(),
            );
        }
        self.enqueue(Command::Send {
            thread_id,
            text,
            settings,
        })
    }
    fn enqueue(&self, command: Command) -> Result<(), String> {
        self.commands
            .try_send(Input::Command(command))
            .map_err(|_| "Codex is unavailable or busy".into())
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.commands.try_send(Input::Command(Command::Shutdown));
    }
}

fn run(
    input: Receiver<Input>,
    sender: SyncSender<Input>,
    events: EventSender<Event>,
    workspace: String,
) {
    let binary = std::env::var_os("OPENCODEX_CODEX_BIN").unwrap_or_else(|| "codex".into());
    let mut version_command = ProcessCommand::new(&binary);
    let mut server_command = ProcessCommand::new(&binary);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use windows::Win32::System::Threading::CREATE_NO_WINDOW;
        version_command.creation_flags(CREATE_NO_WINDOW.0);
        server_command.creation_flags(CREATE_NO_WINDOW.0);
    }
    let version = match version_command.arg("--version").output() {
        Ok(output) if output.status.success() => {
            String::from_utf8_lossy(&output.stdout).trim().to_owned()
        }
        Ok(_) => {
            emit(
                &events,
                Event::Disconnected("Could not check Codex version".into()),
            );
            return;
        }
        Err(error) => {
            emit(
                &events,
                Event::Disconnected(format!("Could not launch Codex: {error}")),
            );
            return;
        }
    };
    if version != SUPPORTED_VERSION {
        emit(
            &events,
            Event::Disconnected(format!(
                "Unsupported Codex version: {version}; expected {SUPPORTED_VERSION} (schema {})",
                &SCHEMA_SHA256[..12]
            )),
        );
        return;
    }
    let mut child = match server_command
        .args(["app-server", "--stdio"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            emit(
                &events,
                Event::Disconnected(format!("Could not start App Server: {error}")),
            );
            return;
        }
    };
    #[cfg(windows)]
    let _job = match job::contain(&child) {
        Ok(job) => job,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            emit(
                &events,
                Event::Disconnected(format!("Could not manage the App Server process: {error}")),
            );
            return;
        }
    };
    let Some(stdout) = child.stdout.take() else {
        emit(
            &events,
            Event::Disconnected("App Server stdout unavailable".into()),
        );
        let _ = child.kill();
        let _ = child.wait();
        return;
    };
    let Some(mut stdin) = child.stdin.take() else {
        emit(
            &events,
            Event::Disconnected("App Server stdin unavailable".into()),
        );
        let _ = child.kill();
        let _ = child.wait();
        return;
    };
    let reader = thread::spawn(move || read_lines(stdout, sender));
    let mut next_id = 1_u64;
    let mut pending = std::collections::HashMap::<u64, Pending>::new();
    let init = json!({"clientInfo":{"name":"opencodex","version":env!("CARGO_PKG_VERSION")}});
    if request(
        &mut stdin,
        &mut next_id,
        &mut pending,
        "initialize",
        init,
        Pending::Initialize,
    )
    .is_err()
    {
        emit(
            &events,
            Event::Disconnected("Could not initialize App Server".into()),
        );
    } else {
        let mut pending_since = Instant::now();
        loop {
            let item = match input.recv_timeout(Duration::from_secs(5)) {
                Ok(item) => item,
                Err(RecvTimeoutError::Timeout) => {
                    if !pending.is_empty() && pending_since.elapsed() > Duration::from_secs(30) {
                        emit(
                            &events,
                            Event::Disconnected("App Server request timed out".into()),
                        );
                        break;
                    }
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => break,
            };
            let had_pending = !pending.is_empty();
            let result = match item {
                Input::Command(Command::Shutdown) => break,
                Input::Command(Command::List) => request(
                    &mut stdin,
                    &mut next_id,
                    &mut pending,
                    "thread/list",
                    json!({"limit":50}),
                    Pending::List,
                ),
                Input::Command(Command::Models) => request(
                    &mut stdin, &mut next_id, &mut pending, "model/list",
                    json!({"limit":100,"includeHidden":false}),
                    Pending::Models { models: Vec::new(), pages_left: 4 },
                ).and_then(|()| request(
                    &mut stdin, &mut next_id, &mut pending, "config/read",
                    json!({"cwd":(!workspace.is_empty()).then_some(&workspace),"includeLayers":false}),
                    Pending::WorkspaceSettings,
                )),
                Input::Command(Command::Load(id)) => request(
                    &mut stdin,
                    &mut next_id,
                    &mut pending,
                    "thread/turns/list",
                    json!({"threadId":id,"limit":10,"sortDirection":"desc","itemsView":"full"}),
                    Pending::Load {
                        thread_id: id,
                        messages: Vec::new(),
                        pages_left: 1,
                        prepend: false,
                    },
                ),
                Input::Command(Command::LoadOlder { thread_id, cursor }) => request(
                    &mut stdin,
                    &mut next_id,
                    &mut pending,
                    "thread/turns/list",
                    json!({"threadId":thread_id,"limit":10,"sortDirection":"desc","itemsView":"full","cursor":cursor}),
                    Pending::Load {
                        thread_id,
                        messages: Vec::new(),
                        pages_left: 1,
                        prepend: true,
                    },
                ),
                Input::Command(Command::Send {
                    thread_id: None,
                    text,
                    settings,
                }) => request(
                    &mut stdin,
                    &mut next_id,
                    &mut pending,
                    "thread/start",
                    json!({"cwd":workspace,"sandbox":"read-only","approvalPolicy":"never"}),
                    Pending::NewThread { text, settings },
                ),
                Input::Command(Command::Send {
                    thread_id: Some(id),
                    text,
                    settings,
                }) => request(
                    &mut stdin,
                    &mut next_id,
                    &mut pending,
                    "thread/resume",
                    json!({"threadId":id,"excludeTurns":true,"sandbox":"read-only","approvalPolicy":"never"}),
                    Pending::Resume {
                        thread_id: id,
                        text,
                        settings,
                    },
                ),
                Input::Command(Command::Interrupt { thread_id, turn_id }) => request(
                    &mut stdin,
                    &mut next_id,
                    &mut pending,
                    "turn/interrupt",
                    json!({"threadId":thread_id,"turnId":turn_id}),
                    Pending::Interrupt { thread_id, turn_id },
                ),
                Input::Command(Command::CheckInterruptedTurn { thread_id, turn_id }) => request(
                    &mut stdin,
                    &mut next_id,
                    &mut pending,
                    "thread/turns/list",
                    json!({"threadId":thread_id,"limit":10,"sortDirection":"desc","itemsView":"notLoaded"}),
                    Pending::CheckInterruptedTurn { thread_id, turn_id },
                ),
                Input::Wire(Ok(value)) => {
                    handle_wire(value, &mut stdin, &mut next_id, &mut pending, &events)
                }
                Input::Wire(Err(error)) => {
                    emit(&events, Event::Disconnected(error));
                    break;
                }
            };
            if let Err(error) = result {
                emit(&events, Event::Disconnected(error));
                break;
            }
            if !had_pending && !pending.is_empty() {
                pending_since = Instant::now();
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    drop(input);
    let _ = reader.join();
}

pub(super) fn read_lines(stdout: impl std::io::Read, sender: SyncSender<Input>) {
    let mut reader = BufReader::new(stdout);
    loop {
        let mut line = Vec::new();
        let mut limited = (&mut reader).take((MAX_LINE_BYTES + 1) as u64);
        match limited.read_until(b'\n', &mut line) {
            Ok(0) => {
                let _ = sender.send(Input::Wire(Err("App Server closed its output".into())));
                break;
            }
            Ok(_) if line.len() > MAX_LINE_BYTES => {
                let _ = sender.send(Input::Wire(Err("App Server message exceeded limit".into())));
                break;
            }
            Ok(_) => match serde_json::from_slice(&line) {
                Ok(value) => {
                    if sender.send(Input::Wire(Ok(value))).is_err() {
                        break;
                    }
                }
                Err(_) => {
                    let _ = sender.send(Input::Wire(Err("Invalid App Server JSON".into())));
                    break;
                }
            },
            Err(error) => {
                let _ = sender.send(Input::Wire(Err(format!("App Server read failed: {error}"))));
                break;
            }
        }
    }
}
