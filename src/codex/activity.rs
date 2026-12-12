//! The subset of App Server thread items shown as structured transcript cards.

use serde_json::{Value, json};

use super::{Message, Role};

pub(crate) const MAX_ACTIVITY_BYTES: usize = 16 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ActivityKind {
    Command,
    FileChange,
    Tool,
    Search,
    Subagent,
    Reasoning,
    Review,
    Diff,
}

impl ActivityKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Command => "Command",
            Self::FileChange => "File changes",
            Self::Tool => "Tool",
            Self::Search => "Search",
            Self::Subagent => "Subagent activity",
            Self::Reasoning => "Reasoning summary",
            Self::Review => "Review",
            Self::Diff => "Turn diff",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ActivityState {
    Running,
    Completed,
    Failed,
    Declined,
    Interrupted,
}

impl ActivityState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Running => "Running",
            Self::Completed => "Completed",
            Self::Failed => "Failed",
            Self::Declined => "Declined",
            Self::Interrupted => "Interrupted",
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum ReviewTarget {
    Uncommitted,
    Branch(String),
    Commit(String),
    Custom(String),
}

impl ReviewTarget {
    pub(super) fn wire(self) -> Value {
        match self {
            Self::Uncommitted => json!({"type":"uncommittedChanges"}),
            Self::Branch(branch) => json!({"type":"baseBranch","branch":branch}),
            Self::Commit(sha) => json!({"type":"commit","sha":sha}),
            Self::Custom(instructions) => json!({"type":"custom","instructions":instructions}),
        }
    }
}

pub(super) fn parse_item(item: &Value, complete: bool) -> Option<Message> {
    let text = |name: &str| item[name].as_str().unwrap_or_default();
    let object = |name: &str| {
        if item[name].is_null() {
            String::new()
        } else {
            item[name].to_string()
        }
    };
    let mut state = match text("status") {
        "inProgress" => ActivityState::Running,
        "failed" | "errored" => ActivityState::Failed,
        "declined" => ActivityState::Declined,
        "interrupted" => ActivityState::Interrupted,
        _ if complete => ActivityState::Completed,
        _ => ActivityState::Running,
    };
    let (kind, detail) = match text("type") {
        "commandExecution" => {
            let exit = item["exitCode"]
                .as_i64()
                .map(|exit| format!("\nExit status {exit}"))
                .unwrap_or_default();
            (
                ActivityKind::Command,
                format!(
                    "{}\n{}{}\n{}",
                    text("command"),
                    text("cwd"),
                    exit,
                    text("aggregatedOutput")
                ),
            )
        }
        "fileChange" => {
            let mut detail = String::new();
            if let Some(changes) = item["changes"].as_array() {
                for change in changes {
                    let operation = match change["kind"]["type"].as_str() {
                        Some("add") => "Added ",
                        Some("delete") => "Deleted ",
                        Some("update") => "Updated ",
                        _ => "",
                    };
                    for text in [
                        operation,
                        change["path"].as_str().unwrap_or_default(),
                        "\n",
                        change["diff"].as_str().unwrap_or_default(),
                        "\n",
                    ] {
                        append(&mut detail, text);
                    }
                    if detail.len() >= MAX_ACTIVITY_BYTES {
                        break;
                    }
                }
            }
            (ActivityKind::FileChange, detail)
        }
        "mcpToolCall" => (
            ActivityKind::Tool,
            format!(
                "{} / {}\n{}\n{}\n{}",
                text("server"),
                text("tool"),
                object("arguments"),
                object("result"),
                object("error")
            ),
        ),
        "dynamicToolCall" => (
            ActivityKind::Tool,
            format!(
                "{}\n{}\n{}",
                text("tool"),
                object("arguments"),
                object("contentItems")
            ),
        ),
        "webSearch" => (
            ActivityKind::Search,
            format!("{}\n{}", text("query"), object("action")),
        ),
        "collabAgentToolCall" | "subAgentActivity" => (
            ActivityKind::Subagent,
            format!(
                "{}\n{}\n{}",
                text("tool"),
                text("agentThreadId"),
                object("agentsStates")
            ),
        ),
        "reasoning" if complete => (
            ActivityKind::Reasoning,
            item["summary"]
                .as_array()?
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("\n\n"),
        ),
        "enteredReviewMode" | "exitedReviewMode" => {
            if text("type") == "enteredReviewMode" {
                state = ActivityState::Running;
            }
            (ActivityKind::Review, text("review").to_owned())
        }
        _ => return None,
    };
    let mut text = String::new();
    append(&mut text, detail.trim());
    Some(Message {
        role: Role::Activity(kind, state),
        text,
    })
}

pub(crate) fn append(text: &mut String, incoming: &str) {
    const MARKER: &str = "\n… output preview limit reached";
    let remaining = (MAX_ACTIVITY_BYTES - MARKER.len()).saturating_sub(text.len());
    if text.ends_with(MARKER) {
        return;
    }
    if incoming.len() > remaining {
        text.push_str(&incoming[..incoming.floor_char_boundary(remaining)]);
        text.push_str(MARKER);
    } else {
        text.push_str(incoming);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activity_output_is_bounded_at_a_utf8_boundary() {
        let mut output = String::new();
        append(&mut output, &"日本語".repeat(MAX_ACTIVITY_BYTES));
        assert!(output.len() <= MAX_ACTIVITY_BYTES);
        assert!(output.ends_with("… output preview limit reached"));
        let length = output.len();
        append(&mut output, "later");
        assert_eq!(output.len(), length);
    }

    #[test]
    fn review_targets_use_the_versioned_fields() {
        assert_eq!(
            ReviewTarget::Uncommitted.wire(),
            json!({"type":"uncommittedChanges"})
        );
        assert_eq!(
            ReviewTarget::Branch("main".into()).wire(),
            json!({"type":"baseBranch","branch":"main"})
        );
        assert_eq!(
            ReviewTarget::Commit("123abcd".into()).wire(),
            json!({"type":"commit","sha":"123abcd"})
        );
        assert_eq!(
            ReviewTarget::Custom("Review fixture".into()).wire(),
            json!({"type":"custom","instructions":"Review fixture"})
        );
    }

    #[test]
    fn file_change_cards_preserve_the_reported_path_diff_and_status() {
        let item = json!({"type":"fileChange","id":"file-item","status":"declined","changes":[
            {"path":"C:/fixture/review.txt","kind":{"type":"update"},"diff":"-old\n+new"}
        ]});
        let message = parse_item(&item, true).unwrap();
        assert_eq!(
            message.role,
            Role::Activity(ActivityKind::FileChange, ActivityState::Declined)
        );
        assert_eq!(message.text, "Updated C:/fixture/review.txt\n-old\n+new");
    }
}
