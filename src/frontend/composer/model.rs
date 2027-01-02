//! Pure, GPUI-independent M4 Composer state model, effort bar geometry,
//! attachments, approvals, user-input/MCP forms, inline review setup, and plans.
//!
//! Shared identically by both `--preview` fixtures and `--new-app`.
//!
//! References (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/chat/EffortGlyph.tsx`
//! - `apps/web/src/components/chat/ComposerModelEffort.tsx`
//! - `apps/web/src/components/chat/runtimeModeConfig.ts`
//! - `apps/web/src/components/chat/ComposerPendingApprovalActions.tsx`
//! - `apps/web/src/components/chat/ComposerPendingUserInputPanel.tsx`
//! - `apps/web/src/components/chat/ProposedPlanCard.tsx`

use std::{collections::HashMap, path::PathBuf};

use crate::codex::{Access, MAX_IMAGE_BYTES};

/// Maximum prompt length enforced by Open Codex (`src/codex/mod.rs:21`).
pub(crate) const MAX_PROMPT_BYTES: usize = 16 * 1024;
/// Maximum attachments per turn (Codex / Open Codex policy).
pub(crate) const MAX_ATTACHMENTS: usize = 4;

/// A selectable Codex model entry (matches `codex::Model` shape).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ModelCatalogEntry {
    pub id: String,
    pub name: String,
    pub short_name: String,
    pub description: String,
    pub efforts: Vec<String>,
    pub default_effort: String,
    pub is_default: bool,
    pub badge: Option<String>,
}

/// Default Codex model catalog used in `--preview` and before live `models/list` arrives.
pub(crate) fn preview_model_catalog() -> Vec<ModelCatalogEntry> {
    vec![
        ModelCatalogEntry {
            id: "gpt-5.4".into(),
            name: "GPT-5.4".into(),
            short_name: "GPT-5.4".into(),
            description: "Flagship coding & reasoning model for everyday engineering.".into(),
            efforts: vec!["low".into(), "medium".into(), "high".into(), "xhigh".into()],
            default_effort: "high".into(),
            is_default: true,
            badge: Some("Default".into()),
        },
        ModelCatalogEntry {
            id: "gpt-5.4-codex".into(),
            name: "GPT-5.4 Codex".into(),
            short_name: "GPT-5.4 Codex".into(),
            description: "Agentic software engineering model tuned for tool use & diffs.".into(),
            efforts: vec!["low".into(), "medium".into(), "high".into(), "xhigh".into()],
            default_effort: "high".into(),
            is_default: false,
            badge: Some("New".into()),
        },
        ModelCatalogEntry {
            id: "gpt-5.4-mini".into(),
            name: "GPT-5.4 Mini".into(),
            short_name: "GPT-5.4 Mini".into(),
            description: "Fast, lightweight model for quick iterations and triage.".into(),
            efforts: vec!["low".into(), "medium".into(), "high".into()],
            default_effort: "medium".into(),
            is_default: false,
            badge: None,
        },
        ModelCatalogEntry {
            id: "o3".into(),
            name: "o3".into(),
            short_name: "o3".into(),
            description: "Deep analytical reasoning model for complex debugging.".into(),
            efforts: vec!["low".into(), "medium".into(), "high".into()],
            default_effort: "medium".into(),
            is_default: false,
            badge: None,
        },
    ]
}

/// Human-readable label for a Codex reasoning effort slug.
pub(crate) fn effort_label(effort: &str) -> &'static str {
    match effort {
        "none" => "Off",
        "minimal" => "Minimal",
        "low" => "Low",
        "medium" => "Medium",
        "high" => "High",
        "xhigh" => "Extra high",
        "max" => "Max",
        _ => "Medium",
    }
}

/// Exact rising-bar layout matching T3 Code `EffortGlyph.tsx:16-80`.
///
/// Each bar has a whole-pixel height growing linearly from `min_bar` to `12.0`
/// and a boolean indicating whether it is filled for the active effort level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct EffortBar {
    pub height_px: f32,
    pub filled: bool,
}

pub(crate) fn effort_bars(efforts: &[String], active: &str) -> Vec<EffortBar> {
    let total = efforts.len().clamp(3, 5);
    let filled_count = efforts
        .iter()
        .position(|e| e == active)
        .map_or(2, |idx| (idx + 1).min(total));

    let min_bar: f32 = if total <= 4 { 4.0 } else { 3.0 };
    let max_bar: f32 = 12.0;

    (0..total)
        .map(|i| {
            let ratio = if total > 1 {
                i as f32 / (total - 1) as f32
            } else {
                1.0
            };
            let height_px = (min_bar + ratio * (max_bar - min_bar)).round();
            EffortBar {
                height_px,
                filled: i < filled_count,
            }
        })
        .collect()
}

/// Description metadata for Codex `Access` modes, mirroring `runtimeModeConfig.ts`.
pub(crate) struct AccessDescriptor {
    pub mode: Access,
    pub label: &'static str,
    pub short_label: &'static str,
    pub description: &'static str,
}

pub(crate) const ACCESS_DESCRIPTORS: [AccessDescriptor; 3] = [
    AccessDescriptor {
        mode: Access::ReadOnly,
        label: "Read only",
        short_label: "Read only",
        description: "Inspect files and answer questions without running commands or editing.",
    },
    AccessDescriptor {
        mode: Access::Ask,
        label: "Read only · Ask",
        short_label: "Ask",
        description: "Ask for approval before running commands or requesting extra permissions.",
    },
    AccessDescriptor {
        mode: Access::Workspace,
        label: "Workspace write · Ask",
        short_label: "Workspace",
        description: "Edit workspace files and run commands after your approval.",
    },
];

pub(crate) fn access_descriptor(mode: Access) -> &'static AccessDescriptor {
    ACCESS_DESCRIPTORS
        .iter()
        .find(|d| d.mode == mode)
        .unwrap_or(&ACCESS_DESCRIPTORS[0])
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AttachmentKind {
    Image,
    File,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct DraftAttachment {
    pub id: String,
    pub name: String,
    pub mime: String,
    pub size_bytes: usize,
    pub kind: AttachmentKind,
    pub path: Option<PathBuf>,
    pub preview_caption: Option<String>,
}

impl DraftAttachment {
    pub(crate) fn formatted_size(&self) -> String {
        if self.size_bytes >= 1024 * 1024 {
            format!("{:.1} MB", self.size_bytes as f64 / (1024.0 * 1024.0))
        } else if self.size_bytes >= 1024 {
            format!("{} KB", (self.size_bytes + 511) / 1024)
        } else {
            format!("{} B", self.size_bytes)
        }
    }
}

/// Inline review target mirroring Codex `review/start` (`src/codex/activity.rs`).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum ReviewTargetKind {
    #[default]
    Uncommitted,
    BaseBranch,
    Commit,
    Custom,
}

impl ReviewTargetKind {
    pub(crate) const ALL: [Self; 4] = [
        Self::Uncommitted,
        Self::BaseBranch,
        Self::Commit,
        Self::Custom,
    ];

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Uncommitted => "Uncommitted",
            Self::BaseBranch => "Base branch",
            Self::Commit => "Commit",
            Self::Custom => "Custom",
        }
    }

    pub(crate) const fn placeholder(self) -> &'static str {
        match self {
            Self::Uncommitted => "",
            Self::BaseBranch => "main",
            Self::Commit => "Commit SHA (e.g. 8314118)",
            Self::Custom => "Focus review on error handling and focus management…",
        }
    }

    pub(crate) const fn needs_argument(self) -> bool {
        !matches!(self, Self::Uncommitted)
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ReviewSetupState {
    pub open: bool,
    pub target: ReviewTargetKind,
    pub argument: String,
}

impl ReviewSetupState {
    pub(crate) fn can_start(&self) -> bool {
        !self.target.needs_argument() || !self.argument.trim().is_empty()
    }

    pub(crate) fn summary_label(&self) -> String {
        match self.target {
            ReviewTargetKind::Uncommitted => "uncommittedChanges".into(),
            ReviewTargetKind::BaseBranch => format!("baseBranch: {}", self.argument.trim()),
            ReviewTargetKind::Commit => format!("commit: {}", self.argument.trim()),
            ReviewTargetKind::Custom => format!("custom: {}", self.argument.trim()),
        }
    }
}

/// Typed validation rules matching `codex::approval::AnswerKind`.
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
pub(crate) enum QuestionValidation {
    Text {
        min_chars: usize,
        max_chars: usize,
    },
    Boolean,
    Number {
        integer: bool,
        min: Option<f64>,
        max: Option<f64>,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct QuestionOption {
    pub value: String,
    pub label: String,
    pub description: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct PendingQuestion {
    pub id: String,
    pub header: String,
    pub prompt: String,
    pub options: Vec<QuestionOption>,
    pub multi_select: bool,
    pub free_text: bool,
    pub optional: bool,
    pub validation: QuestionValidation,
}

impl PendingQuestion {
    /// Validates a single answer string against the question's typed contract.
    pub(crate) fn validate_answer(&self, answer: &str) -> Result<(), String> {
        let trimmed = answer.trim();
        if trimmed.is_empty() {
            return if self.optional {
                Ok(())
            } else {
                Err("An answer is required.".into())
            };
        }
        if trimmed.len() > 4096 {
            return Err("Answer exceeds 4096-byte limit.".into());
        }
        if !self.free_text
            && !self
                .options
                .iter()
                .any(|o| o.value == trimmed || o.label == trimmed)
        {
            return Err("Choose one of the available options.".into());
        }
        match &self.validation {
            QuestionValidation::Text {
                min_chars,
                max_chars,
            } => {
                let count = trimmed.chars().count();
                if count < *min_chars {
                    Err(format!("Enter at least {min_chars} characters."))
                } else if count > *max_chars {
                    Err(format!("Must be at most {max_chars} characters."))
                } else {
                    Ok(())
                }
            }
            QuestionValidation::Boolean => match trimmed {
                "true" | "false" => Ok(()),
                _ => Err("Enter `true` or `false`.".into()),
            },
            QuestionValidation::Number { integer, min, max } => {
                let parsed = if *integer {
                    trimmed
                        .parse::<i64>()
                        .map(|n| n as f64)
                        .map_err(|_| "Enter a valid whole number.".to_owned())?
                } else {
                    trimmed
                        .parse::<f64>()
                        .ok()
                        .filter(|n| n.is_finite())
                        .ok_or_else(|| "Enter a valid number.".to_owned())?
                };
                if let Some(lo) = min
                    && parsed < *lo
                {
                    return Err(format!("Must be at least {lo}."));
                }
                if let Some(hi) = max
                    && parsed > *hi
                {
                    return Err(format!("Must be at most {hi}."));
                }
                Ok(())
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct QuestionAnswerDraft {
    pub selected: Vec<String>,
    pub custom_text: String,
}

impl QuestionAnswerDraft {
    pub(crate) fn resolved_answer(&self) -> String {
        let custom = self.custom_text.trim();
        if !custom.is_empty() {
            custom.to_owned()
        } else {
            self.selected.join(", ")
        }
    }

    pub(crate) fn is_answered(&self, question: &PendingQuestion) -> bool {
        let resolved = self.resolved_answer();
        if resolved.is_empty() {
            question.optional
        } else {
            question.validate_answer(&resolved).is_ok()
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(dead_code)]
pub(crate) enum ApprovalKind {
    Command,
    FileChange,
    Permissions,
    ToolQuestion,
    McpForm,
}

#[derive(Clone, Debug)]
pub(crate) struct PendingApprovalRequest {
    pub key: u64,
    pub thread_id: String,
    pub kind: ApprovalKind,
    pub title: String,
    pub summary: String,
    pub detail: String,
    pub allow_session_option: bool,
    pub questions: Vec<PendingQuestion>,
    pub answers: HashMap<String, QuestionAnswerDraft>,
    pub question_index: usize,
    pub expanded: bool,
    pub responding: bool,
    pub validation_error: Option<String>,
}

impl PendingApprovalRequest {
    pub(crate) fn is_question_flow(&self) -> bool {
        !self.questions.is_empty()
    }

    pub(crate) fn active_question(&self) -> Option<&PendingQuestion> {
        self.questions.get(self.question_index)
    }

    pub(crate) fn active_draft(&self) -> Option<&QuestionAnswerDraft> {
        let q = self.active_question()?;
        self.answers.get(&q.id)
    }

    pub(crate) fn toggle_option(&mut self, question_id: &str, value: &str) {
        let Some(q) = self.questions.iter().find(|q| q.id == question_id) else {
            return;
        };
        let multi = q.multi_select;
        let draft = self.answers.entry(question_id.to_owned()).or_default();
        draft.custom_text.clear();
        if multi {
            if let Some(pos) = draft.selected.iter().position(|v| v == value) {
                draft.selected.remove(pos);
            } else {
                draft.selected.push(value.to_owned());
            }
        } else {
            draft.selected.clear();
            draft.selected.push(value.to_owned());
        }
        self.validation_error = None;
    }

    pub(crate) fn set_custom_answer(&mut self, question_id: &str, text: String) {
        let draft = self.answers.entry(question_id.to_owned()).or_default();
        if !text.trim().is_empty() {
            draft.selected.clear();
        }
        draft.custom_text = text;
        self.validation_error = None;
    }

    pub(crate) fn is_last_question(&self) -> bool {
        self.questions.is_empty() || self.question_index + 1 >= self.questions.len()
    }

    pub(crate) fn can_advance_current(&self) -> bool {
        let Some(q) = self.active_question() else {
            return false;
        };
        let draft = self.answers.get(&q.id).cloned().unwrap_or_default();
        draft.is_answered(q)
    }

    pub(crate) fn collect_validated_answers(&mut self) -> Result<Vec<(String, String)>, String> {
        let mut out = Vec::with_capacity(self.questions.len());
        for (idx, q) in self.questions.iter().enumerate() {
            let draft = self.answers.get(&q.id).cloned().unwrap_or_default();
            let answer = draft.resolved_answer();
            if let Err(err) = q.validate_answer(&answer) {
                self.question_index = idx;
                self.validation_error = Some(err.clone());
                return Err(err);
            }
            out.push((q.header.clone(), answer));
        }
        self.validation_error = None;
        Ok(out)
    }
}

/// Active multi-step plan banner (`turn/plan/updated` shape).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PlanStepStatus {
    Completed,
    InProgress,
    Pending,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PlanStep {
    pub label: String,
    pub status: PlanStepStatus,
}

#[derive(Clone, Debug)]
pub(crate) struct ActivePlanProgress {
    pub explanation: Option<String>,
    pub steps: Vec<PlanStep>,
    pub expanded: bool,
}

impl ActivePlanProgress {
    pub(crate) fn completed_count(&self) -> usize {
        self.steps
            .iter()
            .filter(|s| s.status == PlanStepStatus::Completed)
            .count()
    }
}

/// Thread-scoped error/warning banner shown above the composer (`ThreadErrorBanner.tsx`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(dead_code)]
pub(crate) enum BannerTone {
    Error,
    Warning,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ThreadErrorAlert {
    pub tone: BannerTone,
    pub title: String,
    pub message: String,
}

/// Per-thread unsent composer draft.
#[derive(Clone, Debug, Default)]
pub(crate) struct ThreadDraft {
    pub text: String,
    pub attachments: Vec<DraftAttachment>,
}

impl ThreadDraft {
    pub(crate) fn has_content(&self) -> bool {
        !self.text.trim().is_empty() || !self.attachments.is_empty()
    }

    pub(crate) fn prompt_bytes(&self) -> usize {
        self.text.len()
    }

    pub(crate) fn exceeds_prompt_limit(&self) -> bool {
        self.prompt_bytes() > MAX_PROMPT_BYTES
    }

    pub(crate) fn try_add_attachment(&mut self, att: DraftAttachment) -> Result<(), String> {
        if self.attachments.len() >= MAX_ATTACHMENTS {
            return Err(format!("Up to {MAX_ATTACHMENTS} attachments per message."));
        }
        if att.size_bytes > MAX_IMAGE_BYTES {
            return Err("Attachment exceeds the 16 MiB limit.".into());
        }
        self.attachments.push(att);
        Ok(())
    }

    pub(crate) fn remove_attachment(&mut self, id: &str) {
        self.attachments.retain(|a| a.id != id);
    }
}

/// Active popover owned by the composer (only one open at a time).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ComposerPopover {
    ModelEffort,
    Permissions,
    ApprovalMore,
}

/// Resolved primary button mode matching `ComposerPrimaryActions.tsx`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PrimaryActionMode {
    Send,
    SendDisabled,
    Stop,
    Steer,
    NextQuestion,
    SubmitAnswers,
}

/// Complete composer state owned by `AppShell`.
pub(crate) struct ComposerState {
    pub catalog: Vec<ModelCatalogEntry>,
    pub selected_model: String,
    pub selected_effort: String,
    pub access: Access,
    pub enter_sends: bool,
    pub drafts: HashMap<String, ThreadDraft>,
    pub review: ReviewSetupState,
    pub approvals: HashMap<String, PendingApprovalRequest>,
    pub active_plans: HashMap<String, ActivePlanProgress>,
    pub thread_errors: HashMap<String, ThreadErrorAlert>,
    pub active_popover: Option<ComposerPopover>,
    pub preview_access_hover: Option<Access>,
    pub sample_attachment_seq: usize,
    pub inline_notice: Option<String>,
}

impl Default for ComposerState {
    fn default() -> Self {
        let catalog = preview_model_catalog();
        let default_model = catalog
            .iter()
            .find(|m| m.is_default)
            .or_else(|| catalog.first());
        let selected_model = default_model.map_or_else(|| "gpt-5.4".into(), |m| m.id.clone());
        let selected_effort =
            default_model.map_or_else(|| "high".into(), |m| m.default_effort.clone());
        Self {
            catalog,
            selected_model,
            selected_effort,
            access: Access::ReadOnly,
            enter_sends: true,
            drafts: HashMap::new(),
            review: ReviewSetupState::default(),
            approvals: HashMap::new(),
            active_plans: HashMap::new(),
            thread_errors: HashMap::new(),
            active_popover: None,
            preview_access_hover: None,
            sample_attachment_seq: 0,
            inline_notice: None,
        }
    }
}

impl ComposerState {
    pub(crate) fn draft_key(selected_thread: Option<&str>) -> String {
        selected_thread.unwrap_or("__draft__").to_owned()
    }

    pub(crate) fn active_model(&self) -> Option<&ModelCatalogEntry> {
        self.catalog
            .iter()
            .find(|m| m.id == self.selected_model)
            .or_else(|| self.catalog.first())
    }

    pub(crate) fn select_model(&mut self, model_id: &str) {
        if let Some(entry) = self.catalog.iter().find(|m| m.id == model_id) {
            self.selected_model = entry.id.clone();
            if !entry.efforts.iter().any(|e| e == &self.selected_effort) {
                self.selected_effort = entry.default_effort.clone();
            }
        }
    }

    pub(crate) fn select_effort(&mut self, effort: &str) {
        if let Some(entry) = self.active_model()
            && entry.efforts.iter().any(|e| e == effort)
        {
            self.selected_effort = effort.to_owned();
        }
    }

    pub(crate) fn draft(&self, key: &str) -> ThreadDraft {
        self.drafts.get(key).cloned().unwrap_or_default()
    }

    pub(crate) fn draft_mut(&mut self, key: &str) -> &mut ThreadDraft {
        self.drafts.entry(key.to_owned()).or_default()
    }

    pub(crate) fn primary_action_mode(
        &self,
        thread_key: &str,
        connected: bool,
        turn_running: bool,
    ) -> PrimaryActionMode {
        if !connected {
            return PrimaryActionMode::SendDisabled;
        }
        if let Some(approval) = self.approvals.get(thread_key)
            && approval.is_question_flow()
        {
            return if approval.is_last_question() {
                PrimaryActionMode::SubmitAnswers
            } else {
                PrimaryActionMode::NextQuestion
            };
        }
        let draft = self.draft(thread_key);
        let sendable = draft.has_content() && !draft.exceeds_prompt_limit();
        if turn_running {
            if sendable {
                PrimaryActionMode::Steer
            } else {
                PrimaryActionMode::Stop
            }
        } else if sendable {
            PrimaryActionMode::Send
        } else {
            PrimaryActionMode::SendDisabled
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effort_bars_scale_linearly_to_12px_and_fill_active_level() {
        let efforts = vec!["low".into(), "medium".into(), "high".into(), "xhigh".into()];
        let bars = effort_bars(&efforts, "high");
        assert_eq!(bars.len(), 4);
        assert_eq!(bars[0].height_px, 4.0);
        assert_eq!(bars[3].height_px, 12.0);
        assert!(bars[0].filled && bars[1].filled && bars[2].filled && !bars[3].filled);
    }

    #[test]
    fn model_selection_normalizes_unsupported_effort_to_model_default() {
        let mut composer = ComposerState::default();
        composer.select_effort("xhigh");
        assert_eq!(composer.selected_effort, "xhigh");
        // gpt-5.4-mini does not support xhigh -> falls back to medium.
        composer.select_model("gpt-5.4-mini");
        assert_eq!(composer.selected_model, "gpt-5.4-mini");
        assert_eq!(composer.selected_effort, "medium");
    }

    #[test]
    fn draft_attachment_limits_enforce_max_count_and_size() {
        let mut draft = ThreadDraft::default();
        for i in 0..MAX_ATTACHMENTS {
            draft
                .try_add_attachment(DraftAttachment {
                    id: format!("a{i}"),
                    name: format!("shot-{i}.png"),
                    mime: "image/png".into(),
                    size_bytes: 1024,
                    kind: AttachmentKind::Image,
                    path: None,
                    preview_caption: None,
                })
                .expect("within limit");
        }
        assert!(
            draft
                .try_add_attachment(DraftAttachment {
                    id: "overflow".into(),
                    name: "extra.png".into(),
                    mime: "image/png".into(),
                    size_bytes: 512,
                    kind: AttachmentKind::Image,
                    path: None,
                    preview_caption: None,
                })
                .is_err()
        );
        draft.remove_attachment("a0");
        assert_eq!(draft.attachments.len(), MAX_ATTACHMENTS - 1);
        assert!(
            draft
                .try_add_attachment(DraftAttachment {
                    id: "huge".into(),
                    name: "huge.png".into(),
                    mime: "image/png".into(),
                    size_bytes: MAX_IMAGE_BYTES + 1,
                    kind: AttachmentKind::Image,
                    path: None,
                    preview_caption: None,
                })
                .is_err()
        );
    }

    #[test]
    fn question_validation_checks_choices_booleans_and_numbers() {
        let choice_only = PendingQuestion {
            id: "q1".into(),
            header: "Target".into(),
            prompt: "Choose target".into(),
            options: vec![QuestionOption {
                value: "debug".into(),
                label: "Debug".into(),
                description: None,
            }],
            multi_select: false,
            free_text: false,
            optional: false,
            validation: QuestionValidation::Text {
                min_chars: 1,
                max_chars: 64,
            },
        };
        assert!(choice_only.validate_answer("debug").is_ok());
        assert!(choice_only.validate_answer("release").is_err());

        let numeric = PendingQuestion {
            id: "q2".into(),
            header: "Port".into(),
            prompt: "Server port".into(),
            options: Vec::new(),
            multi_select: false,
            free_text: true,
            optional: false,
            validation: QuestionValidation::Number {
                integer: true,
                min: Some(1024.0),
                max: Some(65535.0),
            },
        };
        assert!(numeric.validate_answer("8080").is_ok());
        assert!(numeric.validate_answer("80").is_err());
        assert!(numeric.validate_answer("8080.5").is_err());

        let boolean = PendingQuestion {
            id: "q3".into(),
            header: "Dry run".into(),
            prompt: "Enable dry run?".into(),
            options: Vec::new(),
            multi_select: false,
            free_text: true,
            optional: true,
            validation: QuestionValidation::Boolean,
        };
        assert!(boolean.validate_answer("").is_ok());
        assert!(boolean.validate_answer("true").is_ok());
        assert!(boolean.validate_answer("maybe").is_err());
    }

    #[test]
    fn primary_action_mode_distinguishes_send_stop_steer_and_questions() {
        let mut composer = ComposerState::default();
        assert_eq!(
            composer.primary_action_mode("t1", false, false),
            PrimaryActionMode::SendDisabled
        );
        assert_eq!(
            composer.primary_action_mode("t1", true, false),
            PrimaryActionMode::SendDisabled
        );
        assert_eq!(
            composer.primary_action_mode("t1", true, true),
            PrimaryActionMode::Stop
        );
        composer.draft_mut("t1").text = "Steer towards native GPUI".into();
        assert_eq!(
            composer.primary_action_mode("t1", true, true),
            PrimaryActionMode::Steer
        );
        assert_eq!(
            composer.primary_action_mode("t1", true, false),
            PrimaryActionMode::Send
        );
    }

    #[test]
    fn composer_state_defaults_to_read_only() {
        assert!(matches!(ComposerState::default().access, Access::ReadOnly));
    }
}
