//! Typed responses to server-initiated requests. Grant data stays on the wire owner.

use serde_json::{Value, json};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Access {
    #[default]
    ReadOnly,
    Ask,
    Workspace,
}

impl Access {
    pub fn label(self) -> &'static str {
        match self {
            Self::ReadOnly => "Read only",
            Self::Ask => "Read only · Ask",
            Self::Workspace => "Workspace write · Ask",
        }
    }

    pub(super) fn sandbox(self) -> &'static str {
        if self == Self::Workspace {
            "workspace-write"
        } else {
            "read-only"
        }
    }

    pub(super) fn policy(self) -> Value {
        json!({
            "type": if self == Self::Workspace { "workspaceWrite" } else { "readOnly" },
            "networkAccess": false,
        })
    }

    pub(super) fn approval_policy(self) -> &'static str {
        if self == Self::ReadOnly {
            "never"
        } else {
            "on-request"
        }
    }
}

#[derive(Clone)]
pub(crate) struct Question {
    pub prompt: String,
    pub options: Vec<(String, String)>,
    pub free_text: bool,
    pub optional: bool,
    kind: AnswerKind,
}

#[derive(Clone)]
enum AnswerKind {
    Text {
        minimum: usize,
        maximum: usize,
    },
    Boolean,
    Number {
        integer: bool,
        minimum: Option<f64>,
        maximum: Option<f64>,
    },
}

impl Question {
    pub fn accepts(&self, answer: &str) -> bool {
        (self.optional && answer.is_empty()) || self.value(answer).is_some()
    }

    fn value(&self, answer: &str) -> Option<Value> {
        if answer.trim().is_empty()
            || answer.len() > 4096
            || (!self.free_text && !self.options.iter().any(|(label, _)| label == answer))
        {
            return None;
        }
        match self.kind {
            AnswerKind::Text { minimum, maximum } => (minimum..=maximum)
                .contains(&answer.chars().count())
                .then(|| json!(answer)),
            AnswerKind::Boolean => answer.parse::<bool>().ok().map(|value| json!(value)),
            AnswerKind::Number {
                integer,
                minimum,
                maximum,
            } => {
                let parsed = if integer {
                    json!(answer.parse::<i64>().ok()?)
                } else {
                    json!(answer.parse::<f64>().ok()?)
                };
                let number = parsed.as_f64().filter(|number| number.is_finite())?;
                (minimum.is_none_or(|lower| number >= lower)
                    && maximum.is_none_or(|upper| number <= upper))
                .then_some(parsed)
            }
        }
    }
}

pub(crate) struct Approval {
    pub key: u64,
    pub thread_id: String,
    pub turn_id: Option<String>,
    pub item_id: Option<String>,
    pub title: &'static str,
    pub detail: String,
    pub questions: Vec<Question>,
    pub requires_file_details: bool,
}

pub(crate) enum ApprovalAnswer {
    Allow,
    Decline,
    Cancel,
    Answers(Vec<String>),
}

pub(super) enum Reply {
    Decision,
    Permissions(Value),
    Questions(Vec<(String, Question)>),
    Form(Vec<(String, Question)>),
    UnsupportedElicitation,
}

impl Reply {
    pub(super) fn result(&self, answer: ApprovalAnswer) -> Option<Value> {
        match (self, answer) {
            (Self::Decision, ApprovalAnswer::Allow) => Some(json!({"decision":"accept"})),
            (Self::Decision, ApprovalAnswer::Decline) => Some(json!({"decision":"decline"})),
            (Self::Decision, ApprovalAnswer::Cancel) => Some(json!({"decision":"cancel"})),
            (Self::Permissions(permissions), ApprovalAnswer::Allow) => {
                Some(json!({"permissions":permissions,"scope":"turn"}))
            }
            (Self::Permissions(_), ApprovalAnswer::Decline | ApprovalAnswer::Cancel) => {
                Some(json!({"permissions":{},"scope":"turn"}))
            }
            (Self::Questions(_), ApprovalAnswer::Decline | ApprovalAnswer::Cancel) => {
                Some(json!({"answers":{}}))
            }
            (Self::Questions(questions), ApprovalAnswer::Answers(answers))
                if questions.len() == answers.len() =>
            {
                let mut mapped = serde_json::Map::new();
                for ((id, question), answer) in questions.iter().zip(answers) {
                    if !question.accepts(&answer) {
                        return None;
                    }
                    mapped.insert(id.clone(), json!({"answers":[answer]}));
                }
                Some(json!({"answers":mapped}))
            }
            (Self::Form(questions), ApprovalAnswer::Answers(answers))
                if questions.len() == answers.len() =>
            {
                let mut content = serde_json::Map::new();
                for ((id, question), answer) in questions.iter().zip(answers) {
                    if !(question.optional && answer.is_empty()) {
                        content.insert(id.clone(), question.value(&answer)?);
                    }
                }
                Some(json!({"action":"accept","content":content}))
            }
            (Self::Form(_), ApprovalAnswer::Decline | ApprovalAnswer::Cancel) => {
                Some(json!({"action":"decline"}))
            }
            (Self::UnsupportedElicitation, ApprovalAnswer::Decline | ApprovalAnswer::Cancel) => {
                Some(json!({"action":"decline"}))
            }
            _ => None,
        }
    }
}

pub(super) fn decode(method: &str, params: &Value, key: u64) -> Option<(Approval, Reply)> {
    let text = |name: &str| params[name].as_str().unwrap_or_default();
    let thread_id = params["threadId"].as_str()?.to_owned();
    let mut requires_file_details = false;
    let (title, detail, reply) = match method {
        "item/commandExecution/requestApproval"
            if params["kind"].as_str() != Some("humanCommand") =>
        {
            let command = text("command");
            let network = &params["networkApprovalContext"];
            if command.is_empty() && !network.is_object() {
                return None;
            }
            (
                "Command approval",
                format!(
                    "{}\n{}\n{}{}",
                    text("reason"),
                    command,
                    text("cwd"),
                    if network.is_object() {
                        format!("\nNetwork request: {network}")
                    } else {
                        String::new()
                    }
                ),
                Reply::Decision,
            )
        }
        "item/fileChange/requestApproval" => {
            requires_file_details = true;
            (
                "File change approval",
                format!("{}\n{}", text("reason"), text("grantRoot")),
                Reply::Decision,
            )
        }
        "item/permissions/requestApproval" if params["permissions"].is_object() => (
            "Permission request",
            format!(
                "{}\n{}\n{}",
                text("reason"),
                text("cwd"),
                serde_json::to_string_pretty(&params["permissions"]).ok()?
            ),
            Reply::Permissions(params["permissions"].clone()),
        ),
        "item/tool/requestUserInput" => {
            let incoming = params["questions"].as_array()?;
            if incoming.is_empty() || incoming.len() > 12 {
                return None;
            }
            let mut questions = Vec::with_capacity(incoming.len());
            for entry in incoming {
                let id = entry["id"].as_str()?.to_owned();
                if entry["isSecret"].as_bool() == Some(true)
                    || questions.iter().any(|(existing, _)| existing == &id)
                {
                    return None;
                }
                let mut options = Vec::new();
                if let Some(values) = entry["options"].as_array() {
                    if values.len() > 12 {
                        return None;
                    }
                    for option in values {
                        options.push((
                            option["label"].as_str()?.to_owned(),
                            option["description"].as_str()?.to_owned(),
                        ));
                    }
                }
                let prompt = entry["question"].as_str()?.to_owned();
                if prompt.len() > 4096
                    || options
                        .iter()
                        .any(|(label, desc)| label.len() + desc.len() > 4096)
                {
                    return None;
                }
                let free_text = options.is_empty() || entry["isOther"].as_bool() == Some(true);
                questions.push((
                    id,
                    Question {
                        prompt,
                        options,
                        free_text,
                        optional: false,
                        kind: AnswerKind::Text {
                            minimum: 1,
                            maximum: 4096,
                        },
                    },
                ));
            }
            (
                "Codex has a question",
                String::new(),
                Reply::Questions(questions),
            )
        }
        "mcpServer/elicitation/request"
            if text("mode") == "form"
                && let Some(questions) = decode_form(&params["requestedSchema"]) =>
        {
            (
                "MCP form",
                format!("{}\n{}", text("serverName"), text("message")),
                Reply::Form(questions),
            )
        }
        "mcpServer/elicitation/request" => (
            "MCP request",
            format!(
                "{}\n{}\nThis request type can be declined here.",
                text("serverName"),
                text("message")
            ),
            Reply::UnsupportedElicitation,
        ),
        _ => return None,
    };
    if detail.len() > 24 * 1024 {
        return None;
    }
    let questions = match &reply {
        Reply::Questions(questions) | Reply::Form(questions) => questions
            .iter()
            .map(|(_, question)| question.clone())
            .collect(),
        _ => Vec::new(),
    };
    Some((
        Approval {
            key,
            thread_id,
            turn_id: params["turnId"].as_str().map(str::to_owned),
            item_id: params["itemId"].as_str().map(str::to_owned),
            title,
            detail: detail.trim().to_owned(),
            questions,
            requires_file_details,
        },
        reply,
    ))
}

fn decode_form(schema: &Value) -> Option<Vec<(String, Question)>> {
    let properties = schema["properties"].as_object()?;
    if schema["type"] != "object" || properties.is_empty() || properties.len() > 12 {
        return None;
    }
    let required = schema["required"].as_array();
    if required.is_some_and(|ids| {
        ids.iter()
            .any(|id| id.as_str().is_none_or(|id| !properties.contains_key(id)))
    }) {
        return None;
    }
    properties
        .iter()
        .map(|(name, field)| {
            let title = field["title"].as_str().unwrap_or(name);
            let description = field["description"].as_str().unwrap_or_default();
            let prompt = format!("{title}\n{description}").trim().to_owned();
            if prompt.len() > 4096 || !field["format"].is_null() {
                return None;
            }
            let mut options = Vec::new();
            let kind = match field["type"].as_str()? {
                "string" => {
                    if let Some(values) = field["enum"].as_array() {
                        for (index, value) in values.iter().enumerate() {
                            let title = field["enumNames"][index].as_str().unwrap_or_default();
                            options.push((value.as_str()?.to_owned(), title.to_owned()));
                        }
                    } else if let Some(values) = field["oneOf"].as_array() {
                        for value in values {
                            options.push((
                                value["const"].as_str()?.to_owned(),
                                value["title"].as_str()?.to_owned(),
                            ));
                        }
                    }
                    AnswerKind::Text {
                        minimum: field["minLength"].as_u64().unwrap_or(0).min(4097) as usize,
                        maximum: field["maxLength"].as_u64().unwrap_or(4096).min(4096) as usize,
                    }
                }
                "boolean" => {
                    options.extend([
                        ("true".into(), String::new()),
                        ("false".into(), String::new()),
                    ]);
                    AnswerKind::Boolean
                }
                "integer" | "number" => AnswerKind::Number {
                    integer: field["type"] == "integer",
                    minimum: field["minimum"].as_f64(),
                    maximum: field["maximum"].as_f64(),
                },
                _ => return None,
            };
            if options.len() > 12
                || options
                    .iter()
                    .any(|(label, desc)| label.len() + desc.len() > 4096)
            {
                return None;
            }
            Some((
                name.clone(),
                Question {
                    prompt,
                    free_text: options.is_empty(),
                    options,
                    optional: required
                        .is_none_or(|ids| !ids.iter().any(|id| id.as_str() == Some(name))),
                    kind,
                },
            ))
        })
        .collect()
}

pub(super) fn refuse(method: &str) -> Option<Value> {
    match method {
        "item/commandExecution/requestApproval" | "item/fileChange/requestApproval" => {
            Some(json!({"decision":"cancel"}))
        }
        "item/permissions/requestApproval" => Some(json!({"permissions":{},"scope":"turn"})),
        "item/tool/requestUserInput" => Some(json!({"answers":{}})),
        "mcpServer/elicitation/request" => Some(json!({"action":"decline"})),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_form_sends_typed_values_and_omits_optional_questions() {
        let (_, reply) = decode(
            "mcpServer/elicitation/request",
            &json!({
                "threadId":"chat", "turnId":"turn", "serverName":"fixture", "mode":"form",
                "message":"Choose options", "requestedSchema":{
                    "type":"object", "required":["count","enabled"], "properties":{
                        "count":{"type":"integer","minimum":1,"maximum":3},
                        "enabled":{"type":"boolean"},
                        "note":{"type":"string","maxLength":20}
                    }
                }
            }),
            1,
        )
        .unwrap();
        assert!(
            reply
                .result(ApprovalAnswer::Answers(vec![
                    "4".into(),
                    "true".into(),
                    "".into()
                ]))
                .is_none()
        );
        assert_eq!(
            reply.result(ApprovalAnswer::Answers(vec![
                "2".into(),
                "true".into(),
                "".into()
            ])),
            Some(json!({"action":"accept","content":{"count":2,"enabled":true}}))
        );
    }

    #[test]
    fn secret_tool_questions_do_not_enter_the_plain_text_form() {
        let request = json!({"threadId":"chat","questions":[
            {"id":"token","question":"Token","isSecret":true}
        ]});
        assert!(decode("item/tool/requestUserInput", &request, 1).is_none());
        assert_eq!(
            refuse("item/tool/requestUserInput"),
            Some(json!({"answers":{}}))
        );
    }
}
