use std::{
    collections::VecDeque,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use gpui::{Context, Div, FontWeight, SharedString, div, prelude::*, rgb};

use crate::{
    codex::{RateLimit, TokenUsage},
    ui::{
        components::{button, on_activate},
        design::{Colors, ui_size},
    },
};

use super::AppPreview;

mod chart;
use chart::ChartColors;

#[derive(Default)]
pub(super) struct Usage {
    pub rates: Option<(Vec<RateLimit>, Instant)>,
    pub account_tokens: Option<u64>,
    pub rates_unavailable: bool,
    pub totals_unavailable: bool,
    thread: VecDeque<(String, TokenUsage)>,
    stale_redraw: Option<gpui::Task<()>>,
}

impl AppPreview {
    pub(super) fn record_rate_limits(&mut self, limits: Vec<RateLimit>, cx: &mut Context<Self>) {
        self.usage.rates_unavailable = limits.is_empty();
        if !limits.is_empty() {
            self.usage.rates = Some((limits, Instant::now()));
            let timer = cx.background_executor().timer(Duration::from_secs(300));
            self.usage.stale_redraw = Some(cx.spawn(async move |this, cx| {
                timer.await;
                let _ = this.update(cx, |_, cx| cx.notify());
            }));
        }
    }

    pub(super) fn record_thread_usage(&mut self, thread: String, usage: TokenUsage) {
        self.usage
            .thread
            .retain(|(existing, _)| existing != &thread);
        if self.usage.thread.len() == 50 {
            self.usage.thread.pop_front();
        }
        self.usage.thread.push_back((thread, usage));
    }

    fn rate_windows(&self, colors: Colors, chart: &ChartColors) -> Div {
        let list = section("Rate limits", colors);
        let Some((limits, updated)) = &self.usage.rates else {
            return list.child(card(colors).child("Rate limits unavailable"));
        };
        let stale = !self.connected
            || self.usage.rates_unavailable
            || updated.elapsed() > Duration::from_secs(300);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .map(|time| time.as_secs());

        list.when(stale, |list| {
            list.child("Last reported limits · may be stale")
        })
        .children(limits.iter().enumerate().map(|(limit_index, limit)| {
            let group = card(colors);
            group
                .when_some(limit.name.clone(), |group, name| {
                    group.child(div().truncate().text_size(ui_size(11.)).child(name))
                })
                .children(
                    limit
                        .windows
                        .iter()
                        .enumerate()
                        .map(move |(index, window)| {
                            let label = match window.duration_minutes {
                                Some(300) => "5-hour window".into(),
                                Some(10080) => "Weekly window".into(),
                                Some(minutes) => format!("{minutes}-minute window"),
                                None => "Rate window".into(),
                            };
                            let used = window.used_percent;
                            let ink = if used >= 85. {
                                chart.warning
                            } else {
                                chart.input
                            };
                            let value = percent(used);
                            let remaining = now
                                .zip(window.resets_at.and_then(|time| u64::try_from(time).ok()))
                                .map(|(now, reset)| reset.saturating_sub(now));
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_size(ui_size(12.))
                                                .text_color(rgb(colors.text))
                                                .child(label.clone()),
                                        )
                                        .child(
                                            div()
                                                .font_family("Geist Mono")
                                                .text_size(ui_size(12.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(ink))
                                                .child(value.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .id(("rate-window", limit_index * 2 + index))
                                        .role(gpui::Role::ProgressIndicator)
                                        .aria_label(label)
                                        .aria_value(format!("{value} used"))
                                        .aria_numeric_value(used.clamp(0., 100.))
                                        .child(chart::bar(
                                            [(used.clamp(0., 100.) / 100., ink)],
                                            5.,
                                            colors,
                                        )),
                                )
                                .when_some(remaining, |row, remaining| {
                                    row.child(reset_label(remaining))
                                })
                        }),
                )
        }))
    }

    fn active_usage(&self) -> Option<&TokenUsage> {
        self.usage
            .thread
            .iter()
            .find(|(id, _)| self.selected_thread.as_ref() == Some(id))
            .map(|(_, usage)| usage)
    }

    fn context_view(&self, usage: Option<&TokenUsage>, colors: Colors, chart: &ChartColors) -> Div {
        let latest = usage.and_then(|usage| usage.latest_request);
        let capacity = usage.and_then(|usage| usage.context_window);
        let context = card(colors);
        let context = match latest.zip(capacity.filter(|capacity| *capacity > 0)) {
            Some((used, capacity)) => {
                let share = used as f64 / capacity as f64;
                let label = percent(share * 100.);
                let ink = if share >= 0.85 {
                    chart.warning
                } else {
                    chart.input
                };
                context
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(chart::ring(
                        share.min(1.),
                        label.clone(),
                        format!("{label}. {used} of {capacity} tokens"),
                        ink,
                        colors,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(number(compact_tokens(used), 20., colors))
                            .child(format!("of {} tokens", compact_tokens(capacity)))
                            .child("Latest reported context"),
                    )
            }
            None => context
                .when_some(latest, |context, latest| {
                    context
                        .child(number(compact_tokens(latest), 20., colors))
                        .child("Latest reported context")
                })
                .when_some(capacity, |context, capacity| {
                    context.child(format!(
                        "Model capacity · {} tokens",
                        compact_tokens(capacity)
                    ))
                })
                .when(latest.is_none() && capacity.is_none(), |context| {
                    context.child("Context usage unavailable")
                }),
        };
        section("Context window", colors).child(context)
    }

    fn thread_token_view(
        &self,
        usage: Option<&TokenUsage>,
        colors: Colors,
        chart: &ChartColors,
    ) -> Div {
        let view = section("Thread tokens", colors);
        let Some(usage) = usage else {
            return view
                .child(card(colors).child("Token counts appear after Codex reports usage."));
        };
        let mix = token_mix(usage);
        let (input_label, input) = mix.map_or(("Input", usage.input), |(_, counts)| {
            ("Uncached input", Some(counts[0]))
        });
        view.when(!self.connected, |view| {
            view.child("Last reported thread counts · may be stale")
        })
        .child(
            card(colors)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(div().text_color(rgb(colors.text)).child("Total"))
                        .child(number(
                            usage.total.map_or_else(|| "—".into(), compact_tokens),
                            19.,
                            colors,
                        )),
                )
                .when_some(mix, |card, (total, counts)| {
                    let [uncached, cached, output] = counts;
                    let segments = counts
                        .into_iter()
                        .zip([chart.input, chart.cached, chart.output])
                        .map(|(count, ink)| (count as f64 / total as f64, ink));
                    card.child(
                        div()
                            .id("thread-token-mix")
                            .role(gpui::Role::Group)
                            .aria_label("Thread token mix")
                            .aria_value(format!(
                                "{uncached} uncached input, {cached} cached input, {output} output"
                            ))
                            .child(chart::bar(segments, 8., colors)),
                    )
                })
                .children(
                    [
                        (input_label, input, chart.input),
                        ("Cached input", usage.cached_input, chart.cached),
                        ("Output", usage.output, chart.output),
                    ]
                    .into_iter()
                    .filter_map(|(name, value, ink)| {
                        value.map(|value| metric(name, value, ink, colors))
                    }),
                )
                .when_some(usage.reasoning_output, |card, reasoning| {
                    card.child(
                        div()
                            .pt_2()
                            .border_t_1()
                            .border_color(rgb(colors.border))
                            .child(metric(
                                "Reasoning output",
                                reasoning,
                                colors.secondary_text,
                                colors,
                            )),
                    )
                }),
        )
    }

    fn account_usage_view(&self, colors: Colors) -> Div {
        let stale = !self.connected || self.usage.totals_unavailable;
        section("Account usage", colors).child(match self.usage.account_tokens {
            Some(tokens) => card(colors)
                .child(number(compact_tokens(tokens), 20., colors))
                .child("Lifetime tokens")
                .when(stale, |card| {
                    card.child("Last reported count · may be stale")
                }),
            None => card(colors).child("Lifetime total unavailable"),
        })
    }

    pub(super) fn usage_panel(&self, cx: &mut Context<Self>, colors: Colors) -> Div {
        let chart = ChartColors::theme(self.dark);
        let usage = self.active_usage();
        div()
            .w(ui_size(f32::from(self.preferences.right_width)))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .bg(rgb(colors.chrome))
            .border_l_1()
            .border_color(rgb(colors.border))
            .child(
                div()
                    .h(ui_size(65.))
                    .flex_none()
                    .px(ui_size(15.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(rgb(colors.border))
                    .child(
                        div()
                            .text_size(ui_size(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Usage"),
                    )
                    .when(self.connected, |header| {
                        header.child(on_activate(
                            button("refresh-usage", "Refresh", colors, false)
                                .aria_label("Refresh usage")
                                .h(ui_size(27.)),
                            cx.listener(|this, _, _, cx| {
                                if let Err(error) = this.client.usage() {
                                    this.status = error;
                                    cx.notify();
                                }
                            }),
                        ))
                    }),
            )
            .child(
                div()
                    .id("usage-rows")
                    .flex_1()
                    .min_h(ui_size(0.))
                    .overflow_y_scroll()
                    .px(ui_size(14.))
                    .py_3()
                    .text_size(ui_size(11.))
                    .text_color(rgb(colors.secondary_text))
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(self.rate_windows(colors, &chart))
                    .child(self.context_view(usage, colors, &chart))
                    .child(self.thread_token_view(usage, colors, &chart))
                    .child(self.account_usage_view(colors)),
            )
            .child(
                div()
                    .h(ui_size(30.))
                    .flex_none()
                    .border_t_1()
                    .border_color(rgb(colors.border))
                    .px_3()
                    .flex()
                    .items_center()
                    .text_size(ui_size(10.))
                    .text_color(rgb(colors.secondary_text))
                    .child("Codex App Server"),
            )
    }
}

fn section(title: &'static str, colors: Colors) -> Div {
    div().flex().flex_col().flex_none().gap_2().child(
        div()
            .text_size(ui_size(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(colors.text))
            .child(title),
    )
}

fn card(colors: Colors) -> Div {
    div()
        .min_w_0()
        .rounded(ui_size(9.))
        .border_1()
        .border_color(rgb(colors.border))
        .bg(rgb(colors.raised))
        .p(ui_size(10.))
        .flex()
        .flex_col()
        .gap_2()
}

fn number(value: impl Into<SharedString>, size: f32, colors: Colors) -> Div {
    div()
        .min_w_0()
        .truncate()
        .font_family("Geist Mono")
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(ui_size(size))
        .text_color(rgb(colors.text))
        .child(value.into())
}

fn metric(label: &'static str, value: u64, ink: u32, colors: Colors) -> impl IntoElement {
    div()
        .id(label)
        .role(gpui::Role::Label)
        .aria_label(label)
        .aria_value(value.to_string())
        .flex()
        .items_center()
        .gap_2()
        .child(div().size(ui_size(7.)).rounded(ui_size(2.)).bg(rgb(ink)))
        .child(div().flex_1().child(label))
        .child(number(compact_tokens(value), 11., colors))
}

fn token_mix(usage: &TokenUsage) -> Option<(u64, [u64; 3])> {
    let (input, cached, output, total) = (
        usage.input?,
        usage.cached_input?,
        usage.output?,
        usage.total?,
    );
    if total == 0 || input.checked_add(output)? != total {
        return None;
    }
    Some((total, [input.checked_sub(cached)?, cached, output]))
}

fn compact_tokens(value: u64) -> String {
    for (threshold, suffix) in [(1_000_000_000, "B"), (1_000_000, "M"), (1_000, "k")] {
        if value >= threshold {
            let scaled = value as f64 / threshold as f64;
            return if scaled >= 100. || scaled.fract() == 0. {
                format!("{scaled:.0}{suffix}")
            } else {
                format!("{scaled:.1}{suffix}")
            };
        }
    }
    value.to_string()
}

fn percent(value: f64) -> String {
    if value == 0. || value >= 10. {
        format!("{value:.0}%")
    } else if value < 0.1 {
        "<0.1%".into()
    } else {
        format!("{value:.1}%")
    }
}

fn reset_label(seconds: u64) -> String {
    if seconds == 0 {
        return "Reset due".into();
    }
    let minutes = seconds.div_ceil(60);
    match minutes {
        1440.. => format!("Resets in {}d {}h", minutes / 1440, minutes % 1440 / 60),
        60.. => format!("Resets in {}h {}m", minutes / 60, minutes % 60),
        _ => format!("Resets in {minutes}m"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_mix_partitions_the_total_without_double_counting_cached_or_reasoning_tokens() {
        let mut usage = TokenUsage {
            total: Some(100),
            input: Some(80),
            cached_input: Some(30),
            output: Some(20),
            reasoning_output: Some(12),
            ..TokenUsage::default()
        };
        assert_eq!(token_mix(&usage), Some((100, [50, 30, 20])));
        usage.cached_input = Some(90);
        assert_eq!(token_mix(&usage), None);
        usage.cached_input = None;
        assert_eq!(token_mix(&usage), None);
    }

    #[test]
    fn display_distinguishes_small_nonzero_usage_and_an_elapsed_reset() {
        assert_eq!(percent(0.), "0%");
        assert_eq!(percent(0.02), "<0.1%");
        assert_eq!(reset_label(0), "Reset due");
        assert_eq!(reset_label(125), "Resets in 3m");
        assert_eq!(compact_tokens(26_100), "26.1k");
    }
}
