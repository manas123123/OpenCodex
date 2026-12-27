//! Pure Usage & Context data model matching `crate::codex::usage` contracts.
//!
//! Missing values stay `None` and remain distinct from reported `Some(0)`.
//! Token mix partitions input/cached and output/reasoning without double-counting.
//!
//! References (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/chat/ThreadDetailsUsage.tsx`
//! - `apps/web/src/components/chat/ThreadDetailsUsage.logic.ts`

use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum UsageTone {
    Normal,
    Warning,
    Error,
}

/// Computes semantic tone matching T3 Code `limitTone(left, ahead)`:
/// `<= 10%` remaining → `Error`, `<= 20%` remaining → `Warning`, else `Normal`.
pub(crate) fn rate_window_tone(used_percent: f64) -> UsageTone {
    let remaining = (100.0 - used_percent).clamp(0.0, 100.0);
    if remaining <= 10.0 {
        UsageTone::Error
    } else if remaining <= 20.0 {
        UsageTone::Warning
    } else {
        UsageTone::Normal
    }
}

/// Authoritative per-thread token counters (mirrors `codex::usage::TokenUsage`).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct ThreadTokenSnapshot {
    pub context_window: Option<u64>,
    pub latest_request: Option<u64>,
    pub input: Option<u64>,
    pub cached_input: Option<u64>,
    pub output: Option<u64>,
    pub reasoning_output: Option<u64>,
    pub total: Option<u64>,
}

/// Non-overlapping partition of a thread's token usage so cached input and
/// reasoning output are never double-counted against raw totals.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct TokenMixBreakdown {
    pub uncached_input: u64,
    pub cached_input: u64,
    pub direct_output: u64,
    pub reasoning_output: u64,
    pub sum: u64,
}

impl ThreadTokenSnapshot {
    pub(crate) fn token_mix(&self) -> Option<TokenMixBreakdown> {
        if self.input.is_none()
            && self.cached_input.is_none()
            && self.output.is_none()
            && self.reasoning_output.is_none()
        {
            return None;
        }
        let raw_in = self.input.unwrap_or(0);
        let cached = self.cached_input.unwrap_or(0).min(raw_in);
        let uncached_input = raw_in.saturating_sub(cached);

        let raw_out = self.output.unwrap_or(0);
        let reasoning = self.reasoning_output.unwrap_or(0).min(raw_out);
        let direct_output = raw_out.saturating_sub(reasoning);

        let sum = uncached_input + cached + direct_output + reasoning;
        Some(TokenMixBreakdown {
            uncached_input,
            cached_input: cached,
            direct_output,
            reasoning_output: reasoning,
            sum,
        })
    }

    /// Context window utilization fraction in `[0.0, 1.0]`, or `None` if unavailable.
    pub(crate) fn context_ratio(&self) -> Option<f32> {
        let max = self.context_window.filter(|&w| w > 0)?;
        let used = self.latest_request?;
        Some((used as f64 / max as f64).clamp(0.0, 1.0) as f32)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RateWindowDisplay {
    pub label: String,
    pub used_percent: f64,
    pub duration_minutes: Option<u64>,
    pub reset_label: String,
}

impl RateWindowDisplay {
    pub(crate) fn displayed_percent(&self, show_used: bool) -> f64 {
        let clamped = self.used_percent.clamp(0.0, 100.0);
        if show_used { clamped } else { 100.0 - clamped }
    }

    pub(crate) fn tone(&self) -> UsageTone {
        rate_window_tone(self.used_percent)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RateLimitGroup {
    pub name: String,
    pub windows: Vec<RateWindowDisplay>,
}

/// Complete UI usage state owned by `AppShell`.
#[derive(Clone, Debug)]
pub(crate) struct UsageState {
    pub account_label: Option<String>,
    pub plan_label: Option<String>,
    pub account_tokens: Option<u64>,
    pub show_used_percent: bool,
    pub last_refreshed: String,
    pub per_thread_tokens: HashMap<String, ThreadTokenSnapshot>,
    pub rate_limits: Vec<RateLimitGroup>,
}

impl Default for UsageState {
    fn default() -> Self {
        Self {
            account_label: None,
            plan_label: None,
            account_tokens: None,
            show_used_percent: true,
            last_refreshed: "Not loaded".into(),
            per_thread_tokens: HashMap::new(),
            rate_limits: Vec::new(),
        }
    }
}

pub(crate) type LimitGauge = (f32, UsageTone);

impl UsageState {
    /// Extracts the 5-hour and weekly rate-limit windows as `(remaining_ratio_0_to_1, tone)`
    /// for compact footer visualization (`1.0` = 100% remaining, `0.0` = 0% remaining).
    pub(crate) fn compact_limit_ratios(&self) -> (Option<LimitGauge>, Option<LimitGauge>) {
        let mut five_hour = None;
        let mut weekly = None;
        let mut fallback = Vec::new();

        for group in &self.rate_limits {
            for w in &group.windows {
                let remaining = ((100.0 - w.used_percent).clamp(0.0, 100.0) / 100.0) as f32;
                let entry = (remaining, w.tone());
                match w.duration_minutes {
                    Some(300) if five_hour.is_none() => five_hour = Some(entry),
                    Some(10_080) if weekly.is_none() => weekly = Some(entry),
                    _ => fallback.push(entry),
                }
            }
        }
        let mut iter = fallback.into_iter();
        if five_hour.is_none() {
            five_hour = iter.next();
        }
        if weekly.is_none() {
            weekly = iter.next();
        }
        (five_hour, weekly)
    }
}

/// Formats compact token counts (`842`, `42.8k`, `1.24M`).
pub(crate) fn format_tokens(count: u64) -> String {
    if count >= 1_000_000 {
        format!("{:.2}M", count as f64 / 1_000_000.0)
    } else if count >= 10_000 {
        format!("{:.1}k", count as f64 / 1_000.0)
    } else if count >= 1_000 {
        format!("{:.2}k", count as f64 / 1_000.0)
    } else {
        count.to_string()
    }
}

/// Formats a rate window duration (`300` -> `5-hour window`, `10080` -> `Weekly window`).
pub(crate) fn format_window_duration(minutes: Option<u64>) -> String {
    match minutes {
        Some(10_080) => "Weekly window".into(),
        Some(1_440) => "Daily window".into(),
        Some(m) if m >= 60 && m % 60 == 0 => format!("{}-hour window", m / 60),
        Some(m) => format!("{m}-minute window"),
        None => "Active window".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_mix_partitions_without_double_counting_cached_or_reasoning() {
        let snap = ThreadTokenSnapshot {
            context_window: Some(200_000),
            latest_request: Some(50_000),
            input: Some(120_000),
            cached_input: Some(80_000),
            output: Some(20_000),
            reasoning_output: Some(7_500),
            total: Some(140_000),
        };
        let mix = snap.token_mix().expect("mix present");
        assert_eq!(mix.uncached_input, 40_000);
        assert_eq!(mix.cached_input, 80_000);
        assert_eq!(mix.direct_output, 12_500);
        assert_eq!(mix.reasoning_output, 7_500);
        assert_eq!(mix.sum, 140_000);
        assert_eq!(snap.context_ratio(), Some(0.25));
    }

    #[test]
    fn missing_usage_stays_distinct_from_reported_zero() {
        let missing = ThreadTokenSnapshot::default();
        assert_eq!(missing.token_mix(), None);
        assert_eq!(missing.context_ratio(), None);

        let zero = ThreadTokenSnapshot {
            context_window: Some(200_000),
            latest_request: Some(0),
            input: Some(0),
            cached_input: Some(0),
            output: Some(0),
            reasoning_output: Some(0),
            total: Some(0),
        };
        assert_eq!(zero.context_ratio(), Some(0.0));
        let mix = zero.token_mix().expect("zero mix present");
        assert_eq!(mix.sum, 0);
    }

    #[test]
    fn rate_window_tones_and_percent_display_match_thresholds() {
        assert_eq!(rate_window_tone(50.0), UsageTone::Normal);
        assert_eq!(rate_window_tone(80.0), UsageTone::Warning);
        assert_eq!(rate_window_tone(92.0), UsageTone::Error);

        let win = RateWindowDisplay {
            label: "5-hour window".into(),
            used_percent: 64.0,
            duration_minutes: Some(300),
            reset_label: "Resets in 2h 14m".into(),
        };
        assert_eq!(win.displayed_percent(true), 64.0);
        assert_eq!(win.displayed_percent(false), 36.0);
    }

    #[test]
    fn compact_limit_ratios_extracts_five_hour_and_weekly_windows() {
        let empty = UsageState::default();
        assert_eq!(empty.compact_limit_ratios(), (None, None));

        let mut usage = UsageState::default();
        usage.rate_limits.push(RateLimitGroup {
            name: "Codex".into(),
            windows: vec![
                RateWindowDisplay {
                    label: "Weekly window".into(),
                    used_percent: 82.0,
                    duration_minutes: Some(10_080),
                    reset_label: "Resets Thu".into(),
                },
                RateWindowDisplay {
                    label: "5-hour window".into(),
                    used_percent: 40.0,
                    duration_minutes: Some(300),
                    reset_label: "Resets in 2h".into(),
                },
            ],
        });
        let (h5, wk) = usage.compact_limit_ratios();
        assert_eq!(h5, Some((0.6, UsageTone::Normal)));
        assert_eq!(wk, Some((0.18, UsageTone::Warning)));
    }
}
