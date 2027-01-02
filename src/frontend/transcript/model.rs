//! Pure, GPUI-independent transcript data model, diff parser, and in-thread search.
//!
//! Shared by both `--preview` fixtures and future Phase 2 live Codex history/streaming.
//!
//! References (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/chat/WorkLog.tsx`
//! - `apps/web/src/components/chat/TimelineWorkGroupRows.tsx`
//! - `apps/web/src/components/chat/DiffStatLabel.tsx`
//! - `apps/web/src/components/chat/ThreadFindBar.tsx`

use std::collections::HashSet;

use crate::frontend::composer::plan_card::PlanDecision;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(dead_code)]
pub(crate) enum EntryStatus {
    Running,
    Completed,
    Failed,
    Declined,
    Interrupted,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(dead_code)]
pub(crate) enum FileOp {
    Added,
    Updated,
    Deleted,
}

impl FileOp {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Added => "Added",
            Self::Updated => "Updated",
            Self::Deleted => "Deleted",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DiffLineKind {
    Context,
    Added,
    Removed,
    Hunk,
    Meta,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct DiffLine {
    pub kind: DiffLineKind,
    pub text: String,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct DiffStats {
    pub additions: usize,
    pub deletions: usize,
}

/// Parses a unified diff snippet into classified lines and exact `+N / -M` totals.
pub(crate) fn parse_unified_diff(diff: &str) -> (Vec<DiffLine>, DiffStats) {
    let mut lines = Vec::new();
    let mut stats = DiffStats::default();
    for raw in diff.lines() {
        let kind = if raw.starts_with("@@") {
            DiffLineKind::Hunk
        } else if raw.starts_with("+++") || raw.starts_with("---") || raw.starts_with("diff ") {
            DiffLineKind::Meta
        } else if raw.starts_with('+') {
            stats.additions += 1;
            DiffLineKind::Added
        } else if raw.starts_with('-') {
            stats.deletions += 1;
            DiffLineKind::Removed
        } else {
            DiffLineKind::Context
        };
        lines.push(DiffLine {
            kind,
            text: raw.to_owned(),
        });
    }
    (lines, stats)
}

#[derive(Clone, Debug)]
pub(crate) enum WorkEntryKind {
    Reasoning {
        summary: String,
    },
    Command {
        command: String,
        cwd: Option<String>,
        exit_code: Option<i32>,
        output: String,
    },
    FileChange {
        path: String,
        op: FileOp,
        diff: String,
    },
    ToolCall {
        server: Option<String>,
        tool: String,
        summary: String,
        detail: String,
    },
    WebSearch {
        query: String,
        detail: String,
    },
    Review {
        target: String,
        findings: String,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct WorkEntry {
    pub id: String,
    pub status: EntryStatus,
    pub duration_ms: Option<u64>,
    pub kind: WorkEntryKind,
}

impl WorkEntry {
    pub(crate) fn searchable_text(&self) -> String {
        match &self.kind {
            WorkEntryKind::Reasoning { summary } => summary.clone(),
            WorkEntryKind::Command {
                command, output, ..
            } => format!("{command}\n{output}"),
            WorkEntryKind::FileChange { path, diff, .. } => format!("{path}\n{diff}"),
            WorkEntryKind::ToolCall {
                server,
                tool,
                summary,
                detail,
            } => format!(
                "{} {tool} {summary}\n{detail}",
                server.as_deref().unwrap_or_default()
            ),
            WorkEntryKind::WebSearch { query, detail } => format!("{query}\n{detail}"),
            WorkEntryKind::Review { target, findings } => format!("{target}\n{findings}"),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DividerTone {
    Neutral,
    Danger,
}

#[derive(Clone, Debug)]
pub(crate) enum TranscriptItem {
    UserMessage {
        id: String,
        text: String,
        timestamp: Option<String>,
        attachments: Vec<String>,
    },
    AssistantMessage {
        id: String,
        text: String,
        timestamp: Option<String>,
        streaming: bool,
        interrupted: bool,
    },
    /// Collapsible folded run group ("Worked for 6.4s · 4 steps").
    WorkGroup {
        id: String,
        duration_ms: Option<u64>,
        running: bool,
        entries: Vec<WorkEntry>,
    },
    /// Standalone activity card kept directly visible (failed command, file diff, review).
    ActivityCard { entry: WorkEntry },
    /// Collapsible Proposed Plan card (`ProposedPlanCard.tsx`) with Implement/Dismiss actions.
    ProposedPlan {
        id: String,
        title: String,
        markdown: String,
        decision: PlanDecision,
    },
    SystemDivider {
        id: String,
        label: String,
        detail: Option<String>,
        tone: DividerTone,
    },
}

impl TranscriptItem {
    pub(crate) fn id(&self) -> &str {
        match self {
            Self::UserMessage { id, .. }
            | Self::AssistantMessage { id, .. }
            | Self::WorkGroup { id, .. }
            | Self::ProposedPlan { id, .. }
            | Self::SystemDivider { id, .. } => id.as_str(),
            Self::ActivityCard { entry } => entry.id.as_str(),
        }
    }

    pub(crate) fn matches_query(&self, query_lower: &str) -> bool {
        if query_lower.is_empty() {
            return false;
        }
        match self {
            Self::UserMessage { text, .. } | Self::AssistantMessage { text, .. } => {
                text.to_ascii_lowercase().contains(query_lower)
            }
            Self::WorkGroup { entries, .. } => entries.iter().any(|e| {
                e.searchable_text()
                    .to_ascii_lowercase()
                    .contains(query_lower)
            }),
            Self::ActivityCard { entry } => entry
                .searchable_text()
                .to_ascii_lowercase()
                .contains(query_lower),
            Self::ProposedPlan {
                title, markdown, ..
            } => {
                title.to_ascii_lowercase().contains(query_lower)
                    || markdown.to_ascii_lowercase().contains(query_lower)
            }
            Self::SystemDivider { label, detail, .. } => {
                label.to_ascii_lowercase().contains(query_lower)
                    || detail
                        .as_deref()
                        .is_some_and(|d| d.to_ascii_lowercase().contains(query_lower))
            }
        }
    }
}

/// Complete transcript state for one thread.
#[derive(Clone, Debug, Default)]
pub(crate) struct ThreadTranscript {
    pub items: Vec<TranscriptItem>,
    pub has_older: bool,
    pub loading_older: bool,
}

/// Formats compact duration label matching T3 Code ("Worked for 4.2s", "1m 12s").
pub(crate) fn format_duration(duration_ms: u64) -> String {
    if duration_ms < 1000 {
        format!("{duration_ms}ms")
    } else if duration_ms < 60_000 {
        let secs = duration_ms as f64 / 1000.0;
        format!("{secs:.1}s")
    } else {
        let total_secs = duration_ms / 1000;
        let mins = total_secs / 60;
        let rem = total_secs % 60;
        format!("{mins}m {rem}s")
    }
}

/// Pure in-thread Find state matching `ThreadFindBar.tsx` stepping semantics.
#[derive(Clone, Debug, Default)]
pub(crate) struct ThreadFindState {
    pub open: bool,
    pub query: String,
    pub matched_indices: Vec<usize>,
    pub active_match: usize,
}

impl ThreadFindState {
    pub(crate) fn recompute(&mut self, items: &[TranscriptItem]) {
        let needle = self.query.trim().to_ascii_lowercase();
        self.matched_indices.clear();
        if needle.is_empty() {
            self.active_match = 0;
            return;
        }
        for (idx, item) in items.iter().enumerate() {
            if item.matches_query(&needle) {
                self.matched_indices.push(idx);
            }
        }
        if self.matched_indices.is_empty() || self.active_match >= self.matched_indices.len() {
            self.active_match = 0;
        }
    }

    pub(crate) fn step(&mut self, delta: isize) -> Option<usize> {
        let len = self.matched_indices.len();
        if len == 0 {
            return None;
        }
        let next = (self.active_match as isize + delta).rem_euclid(len as isize) as usize;
        self.active_match = next;
        Some(self.matched_indices[next])
    }

    pub(crate) fn active_item_index(&self) -> Option<usize> {
        self.matched_indices.get(self.active_match).copied()
    }

    /// Formats T3 Code's `formatThreadFindCount` (`"1/5"`, `"0/0"`, or `""`).
    pub(crate) fn count_label(&self) -> String {
        if self.query.trim().is_empty() {
            String::new()
        } else if self.matched_indices.is_empty() {
            "0/0".into()
        } else {
            format!("{}/{}", self.active_match + 1, self.matched_indices.len())
        }
    }
}

/// Maximum number of newly inserted transcript item IDs retained for entrance motion.
pub(crate) const MAX_RECENT_ITEMS: usize = 32;

/// Tracks per-item UI disclosures (work groups, individual entries, code wrap,
/// Mermaid source view, copied confirmations) without mutating underlying items.
#[derive(Clone, Debug, Default)]
pub(crate) struct TranscriptViewState {
    pub expanded_ids: HashSet<String>,
    pub expanded_commands: HashSet<String>,
    pub unwrapped_code_blocks: HashSet<String>,
    pub mermaid_source_ids: HashSet<String>,
    pub recent_item_ids: Vec<String>,
    pub copied_id: Option<String>,
    pub selected_range: Option<(usize, usize)>,
    pub find: ThreadFindState,
    pub modal_mermaid: Option<String>,
    pub modal_zoom_percent: u16,
}

impl TranscriptViewState {
    pub(crate) fn select_item_with_modifier(&mut self, item_ix: usize, extend: bool) {
        if extend && let Some((anchor, _)) = self.selected_range {
            self.selected_range = Some((anchor, item_ix));
        } else if self.selected_range == Some((item_ix, item_ix)) {
            self.selected_range = None;
        } else {
            self.selected_range = Some((item_ix, item_ix));
        }
    }

    pub(crate) fn is_item_selected(&self, item_ix: usize) -> bool {
        let Some((a, b)) = self.selected_range else {
            return false;
        };
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        item_ix >= lo && item_ix <= hi
    }

    pub(crate) fn clear_selection(&mut self) {
        self.selected_range = None;
    }
    /// Marks a newly appended transcript item for one-shot entrance motion.
    /// Deduplicated and FIFO-bounded to `MAX_RECENT_ITEMS`.
    pub(crate) fn mark_recent(&mut self, id: impl Into<String>) {
        let id = id.into();
        if let Some(pos) = self
            .recent_item_ids
            .iter()
            .position(|existing| existing == &id)
        {
            self.recent_item_ids.remove(pos);
        }
        if self.recent_item_ids.len() >= MAX_RECENT_ITEMS {
            self.recent_item_ids.remove(0);
        }
        self.recent_item_ids.push(id);
    }

    pub(crate) fn is_recent(&self, id: &str) -> bool {
        self.recent_item_ids.iter().any(|existing| existing == id)
    }

    pub(crate) fn toggle_expanded(&mut self, id: &str) {
        if !self.expanded_ids.remove(id) {
            self.expanded_ids.insert(id.to_owned());
        }
    }

    pub(crate) fn is_expanded(&self, id: &str) -> bool {
        self.expanded_ids.contains(id)
    }

    pub(crate) fn toggle_code_wrap(&mut self, id: &str) {
        if !self.unwrapped_code_blocks.remove(id) {
            self.unwrapped_code_blocks.insert(id.to_owned());
        }
    }

    pub(crate) fn is_code_wrapped(&self, id: &str) -> bool {
        !self.unwrapped_code_blocks.contains(id)
    }

    pub(crate) fn toggle_mermaid_source(&mut self, id: &str) {
        if !self.mermaid_source_ids.remove(id) {
            self.mermaid_source_ids.insert(id.to_owned());
        }
    }

    pub(crate) fn is_mermaid_source(&self, id: &str) -> bool {
        self.mermaid_source_ids.contains(id)
    }

    pub(crate) fn open_mermaid_modal(&mut self, source: String) {
        self.modal_mermaid = Some(source);
        self.modal_zoom_percent = 100;
    }

    pub(crate) fn adjust_modal_zoom(&mut self, delta: i16) {
        let next = (self.modal_zoom_percent as i16 + delta).clamp(50, 250) as u16;
        self.modal_zoom_percent = next;
    }
}

/// Counts unified diff additions and deletions without allocating line vectors.
pub(crate) fn count_diff_stats(raw: &str) -> (usize, usize) {
    let mut additions = 0usize;
    let mut deletions = 0usize;
    for line in raw.lines().take(500) {
        if line.starts_with("+++") || line.starts_with("---") || line.starts_with("@@") {
            continue;
        }
        if line.starts_with('+') {
            additions += 1;
        } else if line.starts_with('-') {
            deletions += 1;
        }
    }
    (additions, deletions)
}

/// Extracts plain text across an inclusive range of transcript items (safe for
/// virtualized lists because it operates directly on the backing slice).
pub(crate) fn extract_selected_items_text(
    items: &[TranscriptItem],
    range: (usize, usize),
) -> String {
    let (lo, hi) = if range.0 <= range.1 {
        (range.0, range.1)
    } else {
        (range.1, range.0)
    };
    let end = hi.min(items.len().saturating_sub(1));
    if lo >= items.len() {
        return String::new();
    }
    let mut parts = Vec::new();
    for item in &items[lo..=end] {
        match item {
            TranscriptItem::UserMessage { text, .. }
            | TranscriptItem::AssistantMessage { text, .. } => {
                if !text.trim().is_empty() {
                    parts.push(text.clone());
                }
            }
            TranscriptItem::WorkGroup { entries, .. } => {
                for entry in entries {
                    parts.push(entry.searchable_text());
                }
            }
            TranscriptItem::ActivityCard { entry } => {
                parts.push(entry.searchable_text());
            }
            TranscriptItem::ProposedPlan {
                title, markdown, ..
            } => {
                parts.push(format!("{title}\n{markdown}"));
            }
            TranscriptItem::SystemDivider { label, detail, .. } => {
                if let Some(d) = detail {
                    parts.push(format!("{label}: {d}"));
                } else {
                    parts.push(label.clone());
                }
            }
        }
    }
    parts.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_selected_items_text_formats_range_across_blocks() {
        let items = vec![
            TranscriptItem::UserMessage {
                id: "u1".into(),
                text: "First question".into(),
                timestamp: None,
                attachments: Vec::new(),
            },
            TranscriptItem::AssistantMessage {
                id: "a1".into(),
                text: "First answer".into(),
                timestamp: None,
                streaming: false,
                interrupted: false,
            },
            TranscriptItem::SystemDivider {
                id: "s1".into(),
                label: "Note".into(),
                detail: Some("detail".into()),
                tone: DividerTone::Neutral,
            },
        ];
        // Reversed drag/shift-select range works identically.
        let text = extract_selected_items_text(&items, (2, 0));
        assert_eq!(text, "First question\n\nFirst answer\n\nNote: detail");

        let mut view = TranscriptViewState::default();
        view.select_item_with_modifier(0, false);
        assert!(view.is_item_selected(0));
        view.select_item_with_modifier(2, true);
        assert!(view.is_item_selected(1));
        view.clear_selection();
        assert!(!view.is_item_selected(0));
    }

    #[test]
    fn unified_diff_parser_counts_additions_deletions_and_classifies_lines() {
        let sample = "\
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1,3 +1,4 @@
 fn main() {
-    old();
+    new_one();
+    new_two();
 }";
        let (lines, stats) = parse_unified_diff(sample);
        assert_eq!(stats.additions, 2);
        assert_eq!(stats.deletions, 1);
        assert_eq!(lines[0].kind, DiffLineKind::Meta);
        assert_eq!(lines[2].kind, DiffLineKind::Hunk);
        assert_eq!(lines[4].kind, DiffLineKind::Removed);
        assert_eq!(lines[5].kind, DiffLineKind::Added);
    }

    #[test]
    fn thread_find_recomputes_and_wraps_around_matches() {
        let items = vec![
            TranscriptItem::UserMessage {
                id: "u1".into(),
                text: "Check Cargo.toml dependencies".into(),
                timestamp: None,
                attachments: Vec::new(),
            },
            TranscriptItem::AssistantMessage {
                id: "a1".into(),
                text: "No extra crate added.".into(),
                timestamp: None,
                streaming: false,
                interrupted: false,
            },
            TranscriptItem::AssistantMessage {
                id: "a2".into(),
                text: "Verified CARGO check passed.".into(),
                timestamp: None,
                streaming: false,
                interrupted: false,
            },
        ];
        let mut find = ThreadFindState {
            open: true,
            query: "cargo".into(),
            ..Default::default()
        };
        find.recompute(&items);
        assert_eq!(find.matched_indices, vec![0, 2]);
        assert_eq!(find.count_label(), "1/2");
        assert_eq!(find.step(1), Some(2));
        assert_eq!(find.count_label(), "2/2");
        assert_eq!(find.step(1), Some(0));
        assert_eq!(find.step(-1), Some(2));

        find.query = "missing".into();
        find.recompute(&items);
        assert_eq!(find.count_label(), "0/0");
        assert_eq!(find.step(1), None);
    }

    #[test]
    fn format_duration_covers_ms_seconds_and_minutes() {
        assert_eq!(format_duration(450), "450ms");
        assert_eq!(format_duration(6400), "6.4s");
        assert_eq!(format_duration(72_000), "1m 12s");
    }

    #[test]
    fn recent_items_deduplicate_and_evict_fifo_at_bound() {
        let mut view = TranscriptViewState::default();
        for i in 0..(MAX_RECENT_ITEMS + 3) {
            view.mark_recent(format!("item-{i}"));
        }
        assert_eq!(view.recent_item_ids.len(), MAX_RECENT_ITEMS);
        assert!(!view.is_recent("item-0"));
        assert!(!view.is_recent("item-2"));
        assert!(view.is_recent("item-3"));
        assert!(view.is_recent(&format!("item-{}", MAX_RECENT_ITEMS + 2)));

        // Re-marking an existing entry moves it to the end without duplicating or evicting.
        view.mark_recent("item-3");
        assert_eq!(view.recent_item_ids.len(), MAX_RECENT_ITEMS);
        assert_eq!(
            view.recent_item_ids.last().map(String::as_str),
            Some("item-3")
        );
    }

    #[test]
    fn count_diff_stats_matches_parse_unified_diff() {
        let sample = "--- a/x.rs\n+++ b/x.rs\n@@ -1,3 +1,4 @@\n ctx\n-old\n+new1\n+new2\n";
        let (_, stats) = parse_unified_diff(sample);
        assert_eq!(count_diff_stats(sample), (stats.additions, stats.deletions));
    }
}
