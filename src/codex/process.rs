//! Child lifecycle, bounded queues, and stdio I/O.

#[cfg(windows)]
mod job;

use std::{
    io::{BufRead, BufReader, Read},
    process::{Command as ProcessCommand, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    thread,
    time::Instant,
};

use async_channel::{Receiver as EventReceiver, Sender as EventSender};
use serde_json::{Value, json};

use super::protocol::{Pending, Requests, emit, handle_wire};
use super::{
    Access, ApprovalAnswer, Event, MAX_LINE_BYTES, MAX_PROMPT_BYTES, ModelSettings, Prompt,
    ReviewTarget, SCHEMA_SHA256, SUPPORTED_VERSION,
};

pub(super) enum Command {
    List,
    Rename {
        id: String,
        name: String,
    },
    Archive(String),
    ChangeLibrary(super::LibraryAction),
    Library {
        kind: super::Library,
        cwd: std::path::PathBuf,
    },
    Models,
    ReadWorkspace(Option<std::path::PathBuf>),
    RunShell {
        cwd: std::path::PathBuf,
        command: String,
        generation: u64,
    },
    Usage,
    ReadAccount,
    StartLogin(super::LoginMethod),
    CancelLogin(String),
    Logout,
    ApprovalAnswer {
        key: u64,
        answer: ApprovalAnswer,
    },
    Review {
        thread_id: String,
        target: ReviewTarget,
    },
    Load(String),
    LoadOlder {
        thread_id: String,
        cursor: String,
    },
    Send {
        thread_id: Option<String>,
        cwd: std::path::PathBuf,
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
    #[cfg(test)]
    pub(crate) fn disconnected() -> Self {
        let (commands, _) = mpsc::sync_channel(1);
        let (_, events) = async_channel::bounded(1);
        Self {
            commands,
            events,
            workspace: String::new(),
        }
    }

    #[cfg(test)]
    pub(crate) fn capture_history_requests() -> (Self, impl Fn() -> Option<(String, String)>) {
        let (commands, input) = mpsc::sync_channel(8);
        let (_, events) = async_channel::bounded(1);
        let read_request = move || match input.try_recv().ok()? {
            Input::Command(Command::LoadOlder { thread_id, cursor }) => Some((thread_id, cursor)),
            _ => panic!("Unexpected request in the history fixture"),
        };
        (
            Self {
                commands,
                events,
                workspace: String::new(),
            },
            read_request,
        )
    }

    pub fn launch() -> Self {
        let workspace = std::env::var_os("OPENCODEX_WORKSPACE")
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::current_dir().ok())
            .and_then(|path| path.canonicalize().ok().filter(|path| path.is_dir()))
            .map(|path| {
                let s = path.to_string_lossy();
                if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
                    format!(r"\\{rest}")
                } else if let Some(rest) = s.strip_prefix(r"\\?\") {
                    rest.to_owned()
                } else {
                    s.into_owned()
                }
            })
            .unwrap_or_default();
        let (commands, input) = mpsc::sync_channel(256);
        let (events, event_rx) = async_channel::bounded(256);
        let wire_sender = commands.clone();
        thread::spawn(move || run(input, wire_sender, events));
        Self {
            commands,
            events: event_rx,
            workspace,
        }
    }

    pub fn list(&self) -> Result<(), String> {
        self.enqueue(Command::List)
    }
    pub fn workspace(&self) -> Option<std::path::PathBuf> {
        (!self.workspace.is_empty()).then(|| self.workspace.clone().into())
    }
    pub fn rename(&self, id: String, name: String) -> Result<(), String> {
        self.enqueue(Command::Rename { id, name })
    }
    pub fn archive(&self, id: String) -> Result<(), String> {
        self.enqueue(Command::Archive(id))
    }
    pub fn change_library(&self, action: super::LibraryAction) -> Result<(), String> {
        self.enqueue(Command::ChangeLibrary(action))
    }
    pub fn library(&self, kind: super::Library, cwd: std::path::PathBuf) -> Result<(), String> {
        self.enqueue(Command::Library { kind, cwd })
    }
    pub fn run_command(
        &self,
        cwd: std::path::PathBuf,
        command: String,
        generation: u64,
    ) -> Result<(), String> {
        if !cwd.is_absolute() || command.len() > 4096 || command.contains('\0') {
            return Err(
                "The command requires an absolute workspace folder and at most 4096 bytes".into(),
            );
        }
        self.enqueue(Command::RunShell {
            cwd,
            command,
            generation,
        })
    }
    pub fn read_workspace(&self, cwd: Option<std::path::PathBuf>) -> Result<(), String> {
        self.enqueue(Command::ReadWorkspace(cwd))
    }
    pub fn models(&self) -> Result<(), String> {
        self.enqueue(Command::Models)
    }

    pub fn usage(&self) -> Result<(), String> {
        self.enqueue(Command::Usage)
    }

    pub fn read_account(&self) -> Result<(), String> {
        self.enqueue(Command::ReadAccount)
    }

    pub fn start_login(&self, method: super::LoginMethod) -> Result<(), String> {
        self.enqueue(Command::StartLogin(method))
    }

    pub fn cancel_login(&self, login_id: String) -> Result<(), String> {
        self.enqueue(Command::CancelLogin(login_id))
    }

    pub fn logout(&self) -> Result<(), String> {
        self.enqueue(Command::Logout)
    }

    pub fn answer_approval(&self, key: u64, answer: ApprovalAnswer) -> Result<(), String> {
        self.enqueue(Command::ApprovalAnswer { key, answer })
    }

    pub fn review(&self, thread_id: String, target: ReviewTarget) -> Result<(), String> {
        self.enqueue(Command::Review { thread_id, target })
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
        cwd: Option<std::path::PathBuf>,
        prompt: Prompt,
        settings: ModelSettings,
        access: Access,
    ) -> Result<(), String> {
        if prompt.text.trim().is_empty() && prompt.images.is_empty() {
            return Err("Message is empty".into());
        }
        if prompt.text.len() > MAX_PROMPT_BYTES {
            return Err("Message exceeds the 16 KiB first-slice limit".into());
        }
        let cwd = cwd.or_else(|| self.workspace()).unwrap_or_default();
        if thread_id.is_none() && !cwd.is_dir() {
            return Err("Choose an existing project folder before starting a chat".into());
        }
        self.enqueue(Command::Send {
            thread_id,
            cwd,
            prompt,
            settings,
            access,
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

fn run(input: Receiver<Input>, sender: SyncSender<Input>, events: EventSender<Event>) {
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
    if !super::is_supported_codex_version(&version) {
        emit(
            &events,
            Event::Disconnected(format!(
                "Unsupported Codex version: {version}; expected {SUPPORTED_VERSION}+ (< 1.0.0, baseline schema {})",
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
    let mut pending = Requests::default();
    let init = json!({"clientInfo":{"name":"opencodex","version":env!("CARGO_PKG_VERSION")}});
    if pending
        .send(&mut stdin, "initialize", init, Pending::Initialize)
        .is_err()
    {
        emit(
            &events,
            Event::Disconnected("Could not initialize App Server".into()),
        );
    } else {
        loop {
            let item = match pending.next_deadline() {
                Some(deadline) => {
                    input.recv_timeout(deadline.saturating_duration_since(Instant::now()))
                }
                None => input.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            if let Err(error) = pending.expire(Instant::now(), &events) {
                emit(&events, Event::Disconnected(error));
                break;
            }
            let item = match item {
                Ok(item) => item,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => break,
            };
            let result = match item {
                Input::Command(Command::Shutdown) => break,
                Input::Command(Command::List) => pending.send(&mut stdin,
                    "thread/list",
                    json!({"limit":50}),
                    Pending::List,
                ),
                Input::Command(Command::Rename { id, name }) => pending.send(
                    &mut stdin, "thread/name/set", json!({"threadId":id,"name":name}),
                    Pending::Rename { id, name },
                ),
                Input::Command(Command::Archive(id)) => pending.send(
                    &mut stdin, "thread/archive", json!({"threadId":id}), Pending::Archive(id),
                ),
                Input::Command(Command::ChangeLibrary(action)) => {
                    let (kind, method, params) = action.request();
                    pending.send(&mut stdin, method, params, Pending::LibraryChange(kind))
                }
                Input::Command(Command::Library { kind, cwd }) => {
                    let (method, params) = kind.request(cwd);
                    pending.send(&mut stdin, method, params, Pending::Library(kind))
                }
                Input::Command(Command::RunShell { cwd, command, generation }) => {
                    let argv = if cfg!(windows) {
                        vec!["powershell.exe", "-NoProfile", "-NonInteractive", "-Command", &command]
                    } else {
                        vec!["/bin/sh", "-c", &command]
                    };
                    // The Windows sandbox requires the server's default output limit.
                    pending.send(&mut stdin, "command/exec", json!({
                        "command":argv,"cwd":cwd,"sandboxPolicy":{"type":"readOnly"},
                        "timeoutMs":10000,
                    }), Pending::CommandOutput { generation })
                }
                Input::Command(Command::Models) => pending.send(&mut stdin, "model/list",
                    json!({"limit":100,"includeHidden":false}),
                    Pending::Models { models: Vec::new(), pages_left: 4 },
                ),
                Input::Command(Command::ReadWorkspace(cwd)) => pending.send(
                    &mut stdin, "config/read", json!({"cwd":cwd,"includeLayers":false}),
                    Pending::WorkspaceSettings(cwd),
                ),
                Input::Command(Command::Usage) => pending.send(
                    &mut stdin, "account/rateLimits/read", Value::Null, Pending::RateLimits,
                ).and_then(|()| pending.send(
                    &mut stdin, "account/usage/read", Value::Null, Pending::AccountTokens,
                )),
                Input::Command(Command::ReadAccount) => pending.send(
                    &mut stdin,
                    "account/read",
                    json!({"refreshToken": false}),
                    Pending::AccountRead,
                ),
                Input::Command(Command::StartLogin(method)) => {
                    let params = match method {
                        super::LoginMethod::ChatGpt => json!({"type": "chatgpt"}),
                        super::LoginMethod::DeviceCode => json!({"type": "chatgptDeviceCode"}),
                        super::LoginMethod::ApiKey(api_key) => {
                            json!({"type": "apiKey", "apiKey": api_key})
                        }
                    };
                    pending.send(&mut stdin, "account/login/start", params, Pending::LoginStart)
                }
                Input::Command(Command::CancelLogin(login_id)) => pending.send(
                    &mut stdin,
                    "account/login/cancel",
                    json!({"loginId": login_id}),
                    Pending::LoginCancel,
                ),
                Input::Command(Command::Logout) => {
                    pending.send(&mut stdin, "account/logout", json!({}), Pending::Logout)
                }
                Input::Command(Command::ApprovalAnswer { key, answer }) => pending.answer_approval(&mut stdin, &events, key, answer),
                Input::Command(Command::Review { thread_id, target }) => pending.send(
                    &mut stdin, "thread/resume",
                    json!({"threadId":thread_id,"excludeTurns":true,"sandbox":"read-only","approvalPolicy":"never"}),
                    Pending::PrepareReview { thread_id, target },
                ),
                Input::Command(Command::Load(id)) => pending.send(&mut stdin,
                    "thread/turns/list",
                    json!({"threadId":id,"limit":10,"sortDirection":"desc","itemsView":"full"}),
                    Pending::Load {
                        thread_id: id,
                        prepend: false,
                    },
                ),
                Input::Command(Command::LoadOlder { thread_id, cursor }) => pending.send(&mut stdin,
                    "thread/turns/list",
                    json!({"threadId":thread_id,"limit":10,"sortDirection":"desc","itemsView":"full","cursor":cursor}),
                    Pending::Load {
                        thread_id,
                        prepend: true,
                    },
                ),
                Input::Command(Command::Send {
                    thread_id: None,
                    cwd,
                    prompt,
                    settings,
                    access,
                }) => pending.send(&mut stdin,
                    "thread/start",
                    json!({"cwd":cwd,"sandbox":access.sandbox(),"approvalPolicy":access.approval_policy()}),
                    Pending::NewThread { prompt, settings, access },
                ),
                Input::Command(Command::Send {
                    thread_id: Some(id),
                    cwd: _,
                    prompt,
                    settings,
                    access,
                }) => pending.send(&mut stdin,
                    "thread/resume",
                    json!({"threadId":id,"excludeTurns":true,"sandbox":access.sandbox(),"approvalPolicy":access.approval_policy()}),
                    Pending::Resume {
                        thread_id: id,
                        prompt,
                        settings,
                        access,
                    },
                ),
                Input::Command(Command::Interrupt { thread_id, turn_id }) => pending.send(&mut stdin,
                    "turn/interrupt",
                    json!({"threadId":thread_id,"turnId":turn_id}),
                    Pending::Interrupt { thread_id, turn_id },
                ),
                Input::Command(Command::CheckInterruptedTurn { thread_id, turn_id }) => pending.send(&mut stdin,
                    "thread/turns/list",
                    json!({"threadId":thread_id,"limit":10,"sortDirection":"desc","itemsView":"notLoaded"}),
                    Pending::CheckInterruptedTurn { thread_id, turn_id },
                ),
                Input::Wire(Ok(value)) => {
                    handle_wire(value, &mut stdin, &mut pending, &events)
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
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    #[cfg(windows)]
    drop(_job);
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
