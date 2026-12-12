//! Authoritative counters exposed by the App Server. Missing data stays absent.

use serde_json::Value;

#[derive(Debug, Default)]
pub(crate) struct RateWindow {
    pub used_percent: f64,
    pub duration_minutes: Option<u64>,
    pub resets_at: Option<i64>,
}

#[derive(Debug, Default)]
pub(crate) struct RateLimit {
    pub name: Option<String>,
    pub windows: Vec<RateWindow>,
}

#[derive(Debug, Default)]
pub(crate) struct TokenUsage {
    pub context_window: Option<u64>,
    pub latest_request: Option<u64>,
    pub input: Option<u64>,
    pub cached_input: Option<u64>,
    pub output: Option<u64>,
    pub reasoning_output: Option<u64>,
    pub total: Option<u64>,
}

pub(super) fn rate_limits(value: &Value) -> Vec<RateLimit> {
    fn snapshot(value: &Value) -> Option<RateLimit> {
        let windows: Vec<_> = ["primary", "secondary"]
            .into_iter()
            .filter_map(|name| {
                let window = &value[name];
                let used_percent = window["usedPercent"].as_f64()?;
                (used_percent.is_finite() && used_percent >= 0.).then(|| RateWindow {
                    used_percent,
                    duration_minutes: window["windowDurationMins"].as_u64(),
                    resets_at: window["resetsAt"].as_i64(),
                })
            })
            .collect();
        (!windows.is_empty()).then(|| RateLimit {
            name: value["limitName"]
                .as_str()
                .or_else(|| value["limitId"].as_str())
                .map(|name| name.chars().take(100).collect()),
            windows,
        })
    }

    let limits: Vec<_> = value["rateLimitsByLimitId"]
        .as_object()
        .into_iter()
        .flat_map(|entries| entries.values())
        .filter_map(snapshot)
        .take(16)
        .collect();
    if limits.is_empty() {
        snapshot(&value["rateLimits"]).into_iter().collect()
    } else {
        limits
    }
}

pub(super) fn tokens(value: &Value) -> TokenUsage {
    let total = &value["total"];
    TokenUsage {
        context_window: value["modelContextWindow"]
            .as_u64()
            .filter(|&size| size > 0),
        latest_request: value["last"]["totalTokens"].as_u64(),
        input: total["inputTokens"].as_u64(),
        cached_input: total["cachedInputTokens"].as_u64(),
        output: total["outputTokens"].as_u64(),
        reasoning_output: total["reasoningOutputTokens"].as_u64(),
        total: total["totalTokens"].as_u64(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn usage_keeps_missing_values_separate_from_reported_zero() {
        let sample = tokens(&json!({"last":{"totalTokens":21}, "total":{"cachedInputTokens":0}}));
        assert_eq!(sample.latest_request, Some(21));
        assert_eq!(sample.cached_input, Some(0));
        assert_eq!(sample.context_window, None);
        assert_eq!(sample.total, None);
        assert!(rate_limits(&json!({"rateLimits":{"primary":null}})).is_empty());
        let windows = rate_limits(&json!({"rateLimits":{"primary":{"usedPercent":0}}}));
        assert_eq!(windows[0].windows[0].used_percent, 0.);
        assert_eq!(windows[0].windows[0].duration_minutes, None);
    }

    #[test]
    fn named_rate_windows_keep_independent_percentages_and_reset_times() {
        let limits = rate_limits(&json!({"rateLimitsByLimitId":{"codex":{
            "limitName":"Codex",
            "primary":{"usedPercent":10.5,"windowDurationMins":300,"resetsAt":1000},
            "secondary":{"usedPercent":20,"windowDurationMins":10080,"resetsAt":2000}
        }}}));
        assert_eq!(limits[0].name.as_deref(), Some("Codex"));
        let windows = &limits[0].windows;
        assert_eq!(windows[0].used_percent, 10.5);
        assert_eq!(windows[0].resets_at, Some(1000));
        assert_eq!(windows[1].used_percent, 20.);
        assert_eq!(windows[1].duration_minutes, Some(10080));
    }
}
