//! Narrow owner of the official App Server child and its 0.172.0 stdio protocol.
//! No Codex history or credentials are read directly by this process.

mod activity;
mod approval;
mod image;
mod library;
mod process;
mod protocol;
mod usage;

pub(crate) use activity::{ActivityKind, ActivityState, ReviewTarget, append as append_activity};
pub(crate) use approval::{Access, Approval, ApprovalAnswer};
pub(crate) use image::{ImageAttachment, MAX_IMAGE_BYTES};
pub(crate) use library::{Library, LibraryAction, LibraryEntry};
pub(crate) use process::Client;
pub(crate) use usage::{RateLimit, TokenUsage};

const SUPPORTED_VERSION: &str = "codex-cli 0.172.0";
const MIN_SUPPORTED_VERSION: (u64, u64, u64) = (0, 172, 0);
// SHA-256 of the generated default v2 schema from the baseline supported executable.
const SCHEMA_SHA256: &str = "0ACEE8C04A62C5F78C81D89AFAE41384833043A1908DEE07EFB22E4DE69DF46C";
const MAX_LINE_BYTES: usize = 32 * 1024 * 1024;
const MAX_PROMPT_BYTES: usize = 16 * 1024;

/// Parses `"codex-cli X.Y.Z"` (ignoring optional prerelease suffixes like `-alpha.5.1`).
pub(crate) fn parse_codex_version(version: &str) -> Option<(u64, u64, u64)> {
    let raw = version.trim().strip_prefix("codex-cli")?.trim();
    let core = raw.split(['-', '+', ' ']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Accepts `0.172.0 <= ver < 1.0.0` (verified schema-compatible through `0.180.0`).
pub(crate) fn is_supported_codex_version(version: &str) -> bool {
    parse_codex_version(version).is_some_and(|v| v >= MIN_SUPPORTED_VERSION && v.0 == 0)
}

#[derive(Default)]
pub(crate) struct Prompt {
    pub text: String,
    pub images: Vec<ImageAttachment>,
}

#[derive(Clone, Debug)]
pub(crate) struct ThreadSummary {
    pub id: String,
    pub title: String,
    pub cwd: Option<std::path::PathBuf>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ModelSettings {
    pub model: Option<String>,
    pub effort: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AccountInfo {
    pub kind: String,
    pub email: Option<String>,
    pub plan_type: Option<String>,
    pub workspace_name: Option<String>,
}

impl AccountInfo {
    pub(crate) fn display_label(&self) -> &'static str {
        match self.kind.as_str() {
            "apiKey" => "API key",
            "chatgpt" => "ChatGPT",
            "amazonBedrock" => "Amazon Bedrock",
            "gcp" => "Google Cloud",
            _ => "Codex account",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AccountStatus {
    pub account: Option<AccountInfo>,
    pub requires_openai_auth: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum LoginMethod {
    ChatGpt,
    DeviceCode,
    ApiKey(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct LoginStartInfo {
    pub login_id: Option<String>,
    pub auth_url: Option<String>,
    pub verification_url: Option<String>,
    pub user_code: Option<String>,
    pub immediate: bool,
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
    Activity(ActivityKind, ActivityState),
}

#[derive(Clone, Debug)]
pub(crate) struct Message {
    pub role: Role,
    pub text: String,
}

pub(crate) struct HistoryTurn {
    pub messages: Vec<Message>,
    pub status: Option<TurnStatus>,
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum TurnStatus {
    Completed,
    Interrupted,
    Failed,
    InProgress,
    Other(String),
}

impl TurnStatus {
    pub fn is_terminal(&self) -> bool {
        matches!(self, Self::Completed | Self::Interrupted | Self::Failed)
    }

    pub fn label(&self) -> &str {
        match self {
            Self::Completed => "completed",
            Self::Interrupted => "interrupted",
            Self::Failed => "failed",
            Self::InProgress => "inProgress",
            Self::Other(status) => status,
        }
    }
}

pub(crate) enum Event {
    Connected,
    Threads(Vec<ThreadSummary>),
    CommandOutput {
        generation: u64,
        output: Result<String, String>,
    },
    ThreadRenamed {
        id: String,
        name: String,
    },
    ThreadArchived(String),
    ThreadArchiveFailed(String, String),
    LibraryChanged(Library),
    Library {
        kind: Library,
        entries: Result<Vec<LibraryEntry>, String>,
    },
    Models(Result<Vec<Model>, String>),
    WorkspaceSettings(Option<std::path::PathBuf>, ModelSettings),
    Approval(Approval),
    ApprovalResolved(u64),
    ApprovalRejected(u64),
    RateLimits(Result<Vec<RateLimit>, String>),
    AccountTokens(Result<Option<u64>, String>),
    ThreadTokens {
        thread_id: String,
        usage: TokenUsage,
    },
    History {
        thread_id: String,
        turns: Vec<HistoryTurn>,
        older_cursor: Option<String>,
        prepend: bool,
    },
    HistoryFailed {
        thread_id: String,
        prepend: bool,
        message: String,
    },
    TurnAccepted {
        thread_id: String,
        turn_id: String,
        thread: Option<ThreadSummary>,
        settings: ModelSettings,
    },
    SendRejected(String),
    ReviewAccepted {
        thread_id: String,
        turn_id: String,
    },
    ReviewRejected(String),
    ActivityOutput {
        thread_id: String,
        turn_id: String,
        item_id: String,
        text: String,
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
        status: TurnStatus,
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
    Notice(String),
    Disconnected(String),
    AccountStatus(Result<AccountStatus, String>),
    LoginStarted(Result<LoginStartInfo, String>),
    LoginCompleted {
        login_id: Option<String>,
        success: bool,
        error: Option<String>,
    },
    LoggedOut(Result<(), String>),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codex_version_gate_accepts_0_172_through_0_180_and_rejects_old_or_major() {
        assert!(is_supported_codex_version("codex-cli 0.172.0"));
        assert!(is_supported_codex_version("codex-cli 0.180.0"));
        assert!(is_supported_codex_version("codex-cli 0.180.0-alpha.5.1"));
        assert!(is_supported_codex_version("  codex-cli 0.199.3  "));
        assert!(!is_supported_codex_version("codex-cli 0.171.9"));
        assert!(!is_supported_codex_version("codex-cli 1.0.0"));
        assert!(!is_supported_codex_version("unknown"));
    }
}
