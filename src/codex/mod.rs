//! Narrow owner of the official App Server child and its 0.172.0 stdio protocol.
//! No Codex history or credentials are read directly by this process.

mod process;
mod protocol;

pub(crate) use process::Client;
pub(crate) use protocol::{append_display_delta, summarize_work};

const SUPPORTED_VERSION: &str = "codex-cli 0.172.0";
// SHA-256 of the generated default v2 schema from the supported executable.
const SCHEMA_SHA256: &str = "0ACEE8C04A62C5F78C81D89AFAE41384833043A1908DEE07EFB22E4DE69DF46C";
const MAX_LINE_BYTES: usize = 4 * 1024 * 1024;
const MAX_PROMPT_BYTES: usize = 16 * 1024;
const MAX_DISPLAY_BYTES: usize = 64 * 1024;

#[derive(Clone, Debug)]
pub(crate) struct ThreadSummary {
    pub id: String,
    pub title: String,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ModelSettings {
    pub model: Option<String>,
    pub effort: Option<String>,
}

pub(crate) struct Model {
    pub id: String,
    pub name: String,
    pub efforts: Vec<String>,
    pub default_effort: String,
    pub is_default: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Role {
    User,
    Agent,
    Progress,
    Work { duration_ms: Option<u64> },
    Interrupted,
}

#[derive(Clone, Debug)]
pub(crate) struct Message {
    pub role: Role,
    pub text: String,
}

pub(crate) enum Event {
    Connected,
    Threads(Vec<ThreadSummary>),
    Models(Result<Vec<Model>, String>),
    WorkspaceSettings(ModelSettings),
    TurnSettings {
        thread_id: String,
        settings: ModelSettings,
    },
    Messages {
        thread_id: String,
        messages: Vec<Message>,
        older_cursor: Option<String>,
        prepend: bool,
    },
    HistoryFailed {
        thread_id: String,
        prepend: bool,
        message: String,
    },
    ThreadCreated(ThreadSummary),
    TurnStarted {
        thread_id: String,
        turn_id: String,
    },
    Delta {
        item_id: String,
        thread_id: String,
        turn_id: String,
        text: String,
    },
    AgentMessage {
        item_id: String,
        role: Role,
        thread_id: String,
        turn_id: String,
        text: String,
    },
    TurnFinished {
        thread_id: String,
        turn_id: String,
        status: String,
        duration_ms: Option<u64>,
    },
    InterruptAccepted {
        thread_id: String,
        turn_id: String,
    },
    InterruptFailed {
        thread_id: String,
        turn_id: String,
        message: String,
    },
    Error(String),
    Disconnected(String),
}
