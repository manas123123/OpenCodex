//! Pure Usage & Context data model matching `crate::codex::usage` contracts.
//!
//! Missing values stay `None` and remain distinct from reported `Some(0)`.
//! Token mix partitions input/cached and output/reasoning without double-counting.
//!
//! References (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/chat/ThreadDetailsUsage.tsx`
//! - `apps/web/src/components/chat/ThreadDetailsUsage.logic.ts`

use std::{
    collections::HashMap,
    time::{SystemTime, UNIX_EPOCH},
};

use super::history::{UsageHistory, UsageTimeRange};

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
    pub resets_at: Option<i64>,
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
    pub history: UsageHistory,
    pub time_range: UsageTimeRange,
}

impl Default for UsageState {
    fn default() -> Self {
        Self {
            account_label: None,
            plan_label: None,
            account_tokens: None,
            show_used_percent: false,
            last_refreshed: "Not loaded".into(),
            per_thread_tokens: HashMap::new(),
            rate_limits: Vec::new(),
            history: UsageHistory::default(),
            time_range: UsageTimeRange::Last7Days,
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

/// Formats compact token counts (`842`, `42.8k`, `1.24M`, `4.01B`).
pub(crate) fn format_tokens(count: u64) -> String {
    if count >= 1_000_000_000 {
        format!("{:.2}B", count as f64 / 1_000_000_000.0)
    } else if count >= 1_000_000 {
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

/// Current Unix epoch seconds.
pub(crate) fn now_epoch_s() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Formats relative countdown (e.g. `"Resets in 2h 14m"`) and exact local date/time
/// (e.g. `"2026-12-27 14:30"`). Uses Win32 `SystemTimeToTzSpecificLocalTime` on
/// Windows so DST rules at the target timestamp are applied without extra crates.
pub(crate) fn format_reset_details(resets_at: Option<i64>, now_s: i64) -> String {
    let Some(ts) = resets_at else {
        return "Reset time unavailable".into();
    };
    let delta = ts.saturating_sub(now_s);
    let countdown = if delta <= 0 {
        "Reset due".to_owned()
    } else if delta < 60 {
        "Resets in <1m".to_owned()
    } else if delta < 3_600 {
        format!("Resets in {}m", delta / 60)
    } else if delta < 86_400 {
        let h = delta / 3_600;
        let m = (delta % 3_600) / 60;
        if m == 0 {
            format!("Resets in {h}h")
        } else {
            format!("Resets in {h}h {m}m")
        }
    } else {
        let d = delta / 86_400;
        let h = (delta % 86_400) / 3_600;
        if h == 0 {
            format!("Resets in {d}d")
        } else {
            format!("Resets in {d}d {h}h")
        }
    };
    format!("{countdown} · {}", format_local_timestamp(ts))
}

fn format_local_timestamp(epoch_s: i64) -> String {
    #[cfg(windows)]
    {
        #[repr(C)]
        #[derive(Clone, Copy, Default)]
        struct SystemTimeWin {
            year: u16,
            month: u16,
            day_of_week: u16,
            day: u16,
            hour: u16,
            minute: u16,
            second: u16,
            milliseconds: u16,
        }

        unsafe extern "system" {
            fn SystemTimeToTzSpecificLocalTime(
                lp_time_zone_information: *const core::ffi::c_void,
                lp_universal_time: *const SystemTimeWin,
                lp_local_time: *mut SystemTimeWin,
            ) -> i32;
        }

        let (y, m, d, hh, mm, ss) = civil_from_epoch_utc(epoch_s);
        let utc = SystemTimeWin {
            year: y as u16,
            month: m as u16,
            day_of_week: 0,
            day: d as u16,
            hour: hh as u16,
            minute: mm as u16,
            second: ss as u16,
            milliseconds: 0,
        };
        let mut local = SystemTimeWin::default();
        // SAFETY: `utc` and `local` are valid stack structs and null timezone selects system local TZ.
        let ok = unsafe { SystemTimeToTzSpecificLocalTime(core::ptr::null(), &utc, &mut local) };
        if ok != 0 {
            return format!(
                "{:04}-{:02}-{:02} {:02}:{:02} local",
                local.year, local.month, local.day, local.hour, local.minute
            );
        }
    }
    let (y, m, d, hh, mm, _) = civil_from_epoch_utc(epoch_s);
    format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02} UTC")
}

/// Howard Hinnant civil-from-days conversion for Unix epoch seconds (UTC).
fn civil_from_epoch_utc(epoch_s: i64) -> (i32, u32, u32, u32, u32, u32) {
    let days = epoch_s.div_euclid(86_400);
    let secs_of_day = epoch_s.rem_euclid(86_400) as u32;
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;
    let second = secs_of_day % 60;

    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = (y + i64::from(m <= 2)) as i32;
    (year, m as u32, d as u32, hour, minute, second)
}

/// Estimates how many shorter-window resets (e.g. 5h) occur before the longer
/// window (e.g. weekly) resets. Returns `None` when either window lacks a reset
/// timestamp or duration, so the UI never fabricates an unsupported schedule.
pub(crate) fn estimate_shorter_resets_before_longer(
    group: &RateLimitGroup,
    now_s: i64,
) -> Option<String> {
    let mut windows: Vec<&RateWindowDisplay> = group
        .windows
        .iter()
        .filter(|w| w.duration_minutes.is_some_and(|m| m > 0) && w.resets_at.is_some())
        .collect();
    if windows.len() < 2 {
        return None;
    }
    windows.sort_by_key(|w| w.duration_minutes.unwrap_or(0));
    let shorter = windows[0];
    let longer = windows[windows.len() - 1];
    let short_mins = shorter.duration_minutes?;
    let long_mins = longer.duration_minutes?;
    if long_mins <= short_mins {
        return None;
    }
    let short_reset = shorter.resets_at?;
    let long_reset = longer.resets_at?;
    let short_secs = (short_mins as i64).saturating_mul(60);

    let count = if long_reset <= now_s || short_reset >= long_reset {
        0
    } else {
        let remaining_after = long_reset.saturating_sub(short_reset.max(now_s));
        let upcoming = i64::from(short_reset > now_s);
        upcoming + (remaining_after / short_secs)
    };
    let short_unit = if short_mins % 60 == 0 {
        format!("{}h", short_mins / 60)
    } else {
        format!("{short_mins}m")
    };
    let long_name = if long_mins == 10_080 {
        "weekly".to_owned()
    } else if long_mins == 1_440 {
        "daily".to_owned()
    } else {
        format_window_duration(Some(long_mins)).to_ascii_lowercase()
    };
    Some(format!(
        "~{count} {short_unit} resets before {long_name} reset (est. — assumes current cadence)"
    ))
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
            resets_at: None,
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
                    resets_at: None,
                    reset_label: "Resets Thu".into(),
                },
                RateWindowDisplay {
                    label: "5-hour window".into(),
                    used_percent: 40.0,
                    duration_minutes: Some(300),
                    resets_at: None,
                    reset_label: "Resets in 2h".into(),
                },
            ],
        });
        let (h5, wk) = usage.compact_limit_ratios();
        assert_eq!(h5, Some((0.6, UsageTone::Normal)));
        assert_eq!(wk, Some((0.18, UsageTone::Warning)));
    }

    #[test]
    fn reset_details_and_estimated_shorter_resets_behave_accurately() {
        let now = 1_700_000_000;
        let label = format_reset_details(Some(now + 2 * 3_600 + 14 * 60), now);
        assert!(label.starts_with("Resets in 2h 14m · "), "got {label}");
        assert_eq!(format_reset_details(None, now), "Reset time unavailable");

        let group = RateLimitGroup {
            name: "Codex".into(),
            windows: vec![
                RateWindowDisplay {
                    label: "5-hour window".into(),
                    used_percent: 40.0,
                    duration_minutes: Some(300),
                    resets_at: Some(now + 2 * 3_600),
                    reset_label: String::new(),
                },
                RateWindowDisplay {
                    label: "Weekly window".into(),
                    used_percent: 70.0,
                    duration_minutes: Some(10_080),
                    resets_at: Some(now + 2 * 3_600 + 5 * 5 * 3_600),
                    reset_label: String::new(),
                },
            ],
        };
        let est = estimate_shorter_resets_before_longer(&group, now).unwrap();
        assert!(
            est.contains("~6 5h resets before weekly reset"),
            "got {est}"
        );

        // Missing reset timestamp returns None rather than fabricating a number.
        let incomplete = RateLimitGroup {
            name: "Codex".into(),
            windows: vec![
                RateWindowDisplay {
                    label: "5-hour window".into(),
                    used_percent: 40.0,
                    duration_minutes: Some(300),
                    resets_at: None,
                    reset_label: String::new(),
                },
                RateWindowDisplay {
                    label: "Weekly window".into(),
                    used_percent: 70.0,
                    duration_minutes: Some(10_080),
                    resets_at: Some(now + 86_400),
                    reset_label: String::new(),
                },
            ],
        };
        assert_eq!(
            estimate_shorter_resets_before_longer(&incomplete, now),
            None
        );
    }

    #[test]
    fn format_tokens_formats_billions_and_cadence_handles_equal_resets() {
        assert_eq!(format_tokens(4_014_270_000), "4.01B");
        assert_eq!(format_tokens(1_240_000), "1.24M");
        let now = 1_700_000_000;
        let equal = RateLimitGroup {
            name: "Codex".into(),
            windows: vec![
                RateWindowDisplay {
                    label: "5-hour window".into(),
                    used_percent: 10.0,
                    duration_minutes: Some(300),
                    resets_at: Some(now + 3600),
                    reset_label: String::new(),
                },
                RateWindowDisplay {
                    label: "Weekly window".into(),
                    used_percent: 20.0,
                    duration_minutes: Some(10_080),
                    resets_at: Some(now + 3600),
                    reset_label: String::new(),
                },
            ],
        };
        let label = estimate_shorter_resets_before_longer(&equal, now).unwrap();
        assert!(label.contains("~0 5h"), "unexpected label: {label}");
    }
}
