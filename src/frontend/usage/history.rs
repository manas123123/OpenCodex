//! Persistent, bounded, deduplicated local token-usage history ledger.
//!
//! Records positive monotonic deltas from `Event::ThreadTokens` snapshots so
//! cumulative snapshots, duplicate events, history reloads, and reconnects are
//! never double-counted. Stored separately from `preferences.json` and NEVER
//! read or written in `--preview` mode.

use std::{
    collections::HashMap,
    io::Write,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use super::model::ThreadTokenSnapshot;

const MAX_HISTORY_RECORDS: usize = 4_000;
const RETENTION_SECONDS: i64 = 90 * 86_400; // 90 days

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum UsageTimeRange {
    Today,
    #[default]
    Last7Days,
    Last30Days,
}

impl UsageTimeRange {
    pub(crate) const ALL: [Self; 3] = [Self::Today, Self::Last7Days, Self::Last30Days];

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Today => "Today",
            Self::Last7Days => "7d",
            Self::Last30Days => "30d",
        }
    }

    pub(crate) const fn window_seconds(self) -> i64 {
        match self {
            Self::Today => 86_400,
            Self::Last7Days => 7 * 86_400,
            Self::Last30Days => 30 * 86_400,
        }
    }

    pub(crate) const fn bucket_count(self) -> usize {
        match self {
            Self::Today => 12,      // 2-hour buckets across 24h
            Self::Last7Days => 7,   // 1-day buckets
            Self::Last30Days => 15, // 2-day buckets
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct TokenWatermark {
    pub input: u64,
    pub cached_input: u64,
    pub output: u64,
    pub reasoning_output: u64,
    pub total: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct UsageRecord {
    pub timestamp_epoch_s: i64,
    pub thread_id: String,
    pub thread_title: String,
    pub project_key: String,
    pub project_name: String,
    pub model_id: String,
    pub input: u64,
    pub cached_input: u64,
    pub output: u64,
    pub reasoning_output: u64,
    pub total: u64,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct TokenTotals {
    pub input: u64,
    pub cached_input: u64,
    pub output: u64,
    pub reasoning_output: u64,
    pub total: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct UsageBucket {
    pub label: String,
    pub total: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct BreakdownRow {
    pub key: String,
    pub label: String,
    pub total: u64,
    pub input: u64,
    pub output: u64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct UsageAggregate {
    pub totals: TokenTotals,
    pub buckets: Vec<UsageBucket>,
    pub by_model: Vec<BreakdownRow>,
    pub by_project: Vec<BreakdownRow>,
    pub by_thread: Vec<BreakdownRow>,
    pub record_count: usize,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub(crate) struct UsageHistory {
    pub records: Vec<UsageRecord>,
    pub watermarks: HashMap<String, TokenWatermark>,
    #[serde(skip)]
    revision: u64,
    #[serde(skip)]
    cached_agg: std::cell::RefCell<Option<(UsageTimeRange, u64, i64, UsageAggregate)>>,
}

impl PartialEq for UsageHistory {
    fn eq(&self, other: &Self) -> bool {
        self.records == other.records && self.watermarks == other.watermarks
    }
}

impl Eq for UsageHistory {}

impl UsageHistory {
    pub(crate) fn load() -> Self {
        let Some(data) = history_path().and_then(|path| std::fs::read(path).ok()) else {
            return Self::default();
        };
        let mut history: Self = serde_json::from_slice(&data).unwrap_or_default();
        history.prune(super::model::now_epoch_s());
        history
    }

    pub(crate) fn save(&self) -> std::io::Result<()> {
        let Some(path) = history_path() else {
            return Ok(());
        };
        let dir = path
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        std::fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer(file.as_file_mut(), self)?;
        file.flush()?;
        file.persist(path)?;
        Ok(())
    }

    pub(crate) fn prune(&mut self, now_epoch_s: i64) {
        let cutoff = now_epoch_s.saturating_sub(RETENTION_SECONDS);
        self.records.retain(|r| r.timestamp_epoch_s >= cutoff);
        if self.records.len() > MAX_HISTORY_RECORDS {
            let overflow = self.records.len() - MAX_HISTORY_RECORDS;
            self.records.drain(0..overflow);
        }
        if self.watermarks.len() > 256 {
            let mut keep: Vec<String> = self
                .records
                .iter()
                .rev()
                .map(|r| r.thread_id.clone())
                .collect();
            keep.sort();
            keep.dedup();
            self.watermarks.retain(|k, _| keep.binary_search(k).is_ok());
        }
    }

    /// Records only the positive monotonic delta above the last observed cumulative
    /// snapshot for `thread_id`. Duplicate events, reconnects, and history reloads
    /// with equal or smaller counters produce zero delta and return `false`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record_snapshot(
        &mut self,
        timestamp_epoch_s: i64,
        thread_id: &str,
        thread_title: &str,
        project_key: &str,
        project_name: &str,
        model_id: &str,
        snap: &ThreadTokenSnapshot,
    ) -> bool {
        let input = snap.input.unwrap_or(0);
        let cached_input = snap.cached_input.unwrap_or(0);
        let output = snap.output.unwrap_or(0);
        let reasoning_output = snap.reasoning_output.unwrap_or(0);
        let derived_total = input.saturating_add(output);
        let total = snap.total.unwrap_or(derived_total).max(derived_total);

        let prev = self.watermarks.get(thread_id).copied().unwrap_or_default();
        let d_in = input.saturating_sub(prev.input);
        let d_cached = cached_input.saturating_sub(prev.cached_input);
        let d_out = output.saturating_sub(prev.output);
        let d_reason = reasoning_output.saturating_sub(prev.reasoning_output);
        let d_total = total.saturating_sub(prev.total);

        let next = TokenWatermark {
            input: prev.input.max(input),
            cached_input: prev.cached_input.max(cached_input),
            output: prev.output.max(output),
            reasoning_output: prev.reasoning_output.max(reasoning_output),
            total: prev.total.max(total),
        };
        self.watermarks.insert(thread_id.to_owned(), next);

        if d_in == 0 && d_cached == 0 && d_out == 0 && d_reason == 0 && d_total == 0 {
            return false;
        }

        let clean_model = if model_id.trim().is_empty() {
            "Unknown model"
        } else {
            model_id
        };
        let clean_project_key = if project_key.trim().is_empty() {
            "__unassigned__"
        } else {
            project_key
        };
        let clean_project_name = if project_name.trim().is_empty() {
            "Other chats"
        } else {
            project_name
        };

        self.records.push(UsageRecord {
            timestamp_epoch_s,
            thread_id: thread_id.to_owned(),
            thread_title: if thread_title.trim().is_empty() {
                "Untitled thread".into()
            } else {
                thread_title.to_owned()
            },
            project_key: clean_project_key.to_owned(),
            project_name: clean_project_name.to_owned(),
            model_id: clean_model.to_owned(),
            input: d_in,
            cached_input: d_cached,
            output: d_out,
            reasoning_output: d_reason,
            total: d_total.max(d_in.saturating_add(d_out)),
        });
        self.prune(timestamp_epoch_s);
        self.revision = self.revision.wrapping_add(1);
        true
    }

    pub(crate) fn aggregate(&self, range: UsageTimeRange, now_epoch_s: i64) -> UsageAggregate {
        // Return memoized result when range, ledger revision, and minute bucket match.
        let now_bucket = now_epoch_s / 60;
        if let Some((r, rev, ts_bucket, ref agg)) = *self.cached_agg.borrow()
            && r == range
            && rev == self.revision
            && ts_bucket == now_bucket
        {
            return agg.clone();
        }
        let agg = self.compute_aggregate(range, now_epoch_s);
        *self.cached_agg.borrow_mut() = Some((range, self.revision, now_bucket, agg.clone()));
        agg
    }

    fn compute_aggregate(&self, range: UsageTimeRange, now_epoch_s: i64) -> UsageAggregate {
        let window_s = range.window_seconds();
        let start = now_epoch_s.saturating_sub(window_s);
        let bucket_n = range.bucket_count();
        let bucket_w = (window_s / bucket_n as i64).max(1);

        let mut bucket_totals = vec![0u64; bucket_n];
        let mut totals = TokenTotals::default();
        let mut models: HashMap<String, BreakdownRow> = HashMap::new();
        let mut projects: HashMap<String, BreakdownRow> = HashMap::new();
        let mut threads: HashMap<String, BreakdownRow> = HashMap::new();
        let mut record_count = 0usize;

        for rec in &self.records {
            if rec.timestamp_epoch_s < start
                || rec.timestamp_epoch_s > now_epoch_s.saturating_add(60)
            {
                continue;
            }
            record_count += 1;
            totals.input = totals.input.saturating_add(rec.input);
            totals.cached_input = totals.cached_input.saturating_add(rec.cached_input);
            totals.output = totals.output.saturating_add(rec.output);
            totals.reasoning_output = totals.reasoning_output.saturating_add(rec.reasoning_output);
            totals.total = totals.total.saturating_add(rec.total);

            let offset = rec.timestamp_epoch_s.saturating_sub(start);
            let idx = ((offset / bucket_w) as usize).min(bucket_n - 1);
            bucket_totals[idx] = bucket_totals[idx].saturating_add(rec.total);

            let add_row = |map: &mut HashMap<String, BreakdownRow>, key: &str, label: &str| {
                let entry = map.entry(key.to_owned()).or_insert_with(|| BreakdownRow {
                    key: key.to_owned(),
                    label: label.to_owned(),
                    total: 0,
                    input: 0,
                    output: 0,
                });
                entry.label = label.to_owned();
                entry.total = entry.total.saturating_add(rec.total);
                entry.input = entry.input.saturating_add(rec.input);
                entry.output = entry.output.saturating_add(rec.output);
            };

            add_row(&mut models, &rec.model_id, &rec.model_id);
            add_row(&mut projects, &rec.project_key, &rec.project_name);
            add_row(&mut threads, &rec.thread_id, &rec.thread_title);
        }

        let buckets = bucket_totals
            .into_iter()
            .enumerate()
            .map(|(i, total)| {
                let label = match range {
                    UsageTimeRange::Today => {
                        let hours_ago = (bucket_n - 1 - i) * 2;
                        if hours_ago == 0 {
                            "now".into()
                        } else {
                            format!("-{hours_ago}h")
                        }
                    }
                    UsageTimeRange::Last7Days => {
                        let days_ago = bucket_n - 1 - i;
                        if days_ago == 0 {
                            "today".into()
                        } else {
                            format!("-{days_ago}d")
                        }
                    }
                    UsageTimeRange::Last30Days => {
                        let days_ago = (bucket_n - 1 - i) * 2;
                        if days_ago == 0 {
                            "now".into()
                        } else {
                            format!("-{days_ago}d")
                        }
                    }
                };
                UsageBucket { label, total }
            })
            .collect();

        let sort_rows = |map: HashMap<String, BreakdownRow>, cap: usize| {
            let mut rows: Vec<_> = map.into_values().collect();
            rows.sort_by(|a, b| b.total.cmp(&a.total).then_with(|| a.label.cmp(&b.label)));
            rows.truncate(cap);
            rows
        };

        UsageAggregate {
            totals,
            buckets,
            by_model: sort_rows(models, 8),
            by_project: sort_rows(projects, 8),
            by_thread: sort_rows(threads, 10),
            record_count,
        }
    }
}

fn history_path() -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("CODEX_HOME") {
        return Some(PathBuf::from(home).join("opencodex-usage-history.json"));
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .or_else(|| {
            std::env::var_os("HOME")
                .map(|home| PathBuf::from(home).join(".config").into_os_string())
        })?;
    Some(
        PathBuf::from(base)
            .join("OpenCodex")
            .join("usage-history.json"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(
        input: u64,
        cached: u64,
        output: u64,
        reasoning: u64,
        total: u64,
    ) -> ThreadTokenSnapshot {
        ThreadTokenSnapshot {
            context_window: Some(200_000),
            latest_request: Some(input + output),
            input: Some(input),
            cached_input: Some(cached),
            output: Some(output),
            reasoning_output: Some(reasoning),
            total: Some(total),
        }
    }

    #[test]
    fn record_snapshot_deduplicates_cumulative_reloads_and_reconnects() {
        let mut h = UsageHistory::default();
        let t0 = 1_700_000_000;

        assert!(h.record_snapshot(
            t0,
            "t1",
            "Thread 1",
            "c:/work/a",
            "alpha",
            "gpt-5.4",
            &snap(100, 20, 40, 10, 140),
        ));
        assert_eq!(h.records.len(), 1);
        assert_eq!(h.records[0].total, 140);

        // Exact replay (reconnect / history reload) produces no record.
        assert!(!h.record_snapshot(
            t0 + 5,
            "t1",
            "Thread 1",
            "c:/work/a",
            "alpha",
            "gpt-5.4",
            &snap(100, 20, 40, 10, 140),
        ));
        // Smaller stale snapshot also produces no record.
        assert!(!h.record_snapshot(
            t0 + 10,
            "t1",
            "Thread 1",
            "c:/work/a",
            "alpha",
            "gpt-5.4",
            &snap(80, 10, 30, 5, 110),
        ));
        assert_eq!(h.records.len(), 1);

        // Subsequent cumulative update records ONLY the positive delta.
        assert!(h.record_snapshot(
            t0 + 60,
            "t1",
            "Thread 1",
            "c:/work/a",
            "alpha",
            "gpt-5.4",
            &snap(160, 50, 70, 25, 230),
        ));
        assert_eq!(h.records.len(), 2);
        assert_eq!(h.records[1].input, 60);
        assert_eq!(h.records[1].cached_input, 30);
        assert_eq!(h.records[1].output, 30);
        assert_eq!(h.records[1].reasoning_output, 15);
        assert_eq!(h.records[1].total, 90);
    }

    #[test]
    fn aggregate_filters_time_ranges_and_breaks_down_by_model_project_thread() {
        let mut h = UsageHistory::default();
        let now = 1_700_000_000;

        // 1 hour ago
        h.record_snapshot(
            now - 3_600,
            "t1",
            "UI polish",
            "p1",
            "OpenCodex",
            "gpt-5.4",
            &snap(200, 50, 100, 20, 300),
        );
        // 3 days ago
        h.record_snapshot(
            now - 3 * 86_400,
            "t2",
            "Terminal fix",
            "p2",
            "Runtime",
            "o3",
            &snap(500, 100, 200, 50, 700),
        );
        // 20 days ago
        h.record_snapshot(
            now - 20 * 86_400,
            "t3",
            "Old audit",
            "p1",
            "OpenCodex",
            "gpt-5.4",
            &snap(1_000, 0, 400, 0, 1_400),
        );

        let today = h.aggregate(UsageTimeRange::Today, now);
        assert_eq!(today.record_count, 1);
        assert_eq!(today.totals.total, 300);

        let d7 = h.aggregate(UsageTimeRange::Last7Days, now);
        assert_eq!(d7.record_count, 2);
        assert_eq!(d7.totals.total, 1_000);
        assert_eq!(d7.by_model[0].label, "o3");
        assert_eq!(d7.by_project[0].label, "Runtime");

        let d30 = h.aggregate(UsageTimeRange::Last30Days, now);
        assert_eq!(d30.record_count, 3);
        assert_eq!(d30.totals.total, 2_400);
        assert_eq!(d30.by_project[0].label, "OpenCodex");
        assert_eq!(d30.by_project[0].total, 1_700);
        assert_eq!(d30.by_model[0].label, "gpt-5.4");
        assert_eq!(d30.by_model[0].total, 1_700);
    }

    #[test]
    fn usage_history_json_round_trip_and_prune() {
        let mut h = UsageHistory::default();
        let now = 1_700_000_000;
        h.record_snapshot(
            now - 100 * 86_400,
            "old",
            "Ancient",
            "p",
            "P",
            "m",
            &snap(10, 0, 5, 0, 15),
        );
        h.record_snapshot(
            now - 60,
            "new",
            "Recent",
            "p",
            "P",
            "m",
            &snap(10, 0, 5, 0, 15),
        );
        assert_eq!(h.records.len(), 1);
        assert_eq!(h.records[0].thread_id, "new");

        let encoded = serde_json::to_vec(&h).unwrap();
        let decoded: UsageHistory = serde_json::from_slice(&encoded).unwrap();
        assert_eq!(decoded, h);
    }
}
