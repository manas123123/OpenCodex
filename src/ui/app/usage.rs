use std::{
    collections::VecDeque,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use gpui::{Context, Div, div, prelude::*, rgb};

use crate::{
    codex::{RateLimit, TokenUsage},
    ui::{
        components::{button, on_activate},
        design::{Colors, ui_size},
    },
};

use super::AppPreview;

#[derive(Default)]
pub(super) struct Usage {
    pub rates: Option<(Vec<RateLimit>, Instant)>,
    pub account_tokens: Option<u64>,
    pub rates_unavailable: bool,
    pub totals_unavailable: bool,
    thread: VecDeque<(String, TokenUsage)>,
    expanded: bool,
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

    fn usage_rows(&self) -> Vec<String> {
        let mut rows = Vec::new();
        if let Some((limits, received)) = &self.usage.rates {
            if !self.connected
                || self.usage.rates_unavailable
                || received.elapsed() > Duration::from_secs(300)
            {
                rows.push("Rate limits may be stale".to_owned());
            }
            for limit in limits {
                for window in &limit.windows {
                    let duration = window
                        .duration_minutes
                        .map(|minutes| format!(" · {minutes} min"))
                        .unwrap_or_default();
                    let reset = window
                        .resets_at
                        .and_then(|ts| {
                            let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
                            let remaining = u64::try_from(ts).ok()?.saturating_sub(now);
                            Some(format!(" · resets in {} min", remaining.div_ceil(60)))
                        })
                        .unwrap_or_default();
                    rows.push(format!(
                        "{}{} · {:.1}% used{}",
                        limit.name.as_deref().unwrap_or("Limit"),
                        duration,
                        window.used_percent,
                        reset
                    ));
                }
            }
        } else {
            rows.push("Rate limits unavailable".into());
        }
        if let Some(tokens) = self.usage.account_tokens {
            let status = if !self.connected || self.usage.totals_unavailable {
                " · may be stale"
            } else {
                ""
            };
            rows.push(format!("Account lifetime tokens · {tokens}{status}"));
        } else {
            rows.push("Account token totals unavailable".into());
        }
        if let Some((_, usage)) = self
            .usage
            .thread
            .iter()
            .find(|(thread, _)| self.selected_thread.as_ref() == Some(thread))
        {
            if !self.connected {
                rows.push("Chat tokens may be stale".into());
            }
            for (label, value) in [
                ("Context window", usage.context_window),
                ("Latest request tokens", usage.latest_request),
                ("Total tokens", usage.total),
                ("Input", usage.input),
                ("Cached input", usage.cached_input),
                ("Output", usage.output),
                ("Reasoning output", usage.reasoning_output),
            ] {
                rows.push(match value {
                    Some(value) => format!("{label} · {value}"),
                    None => format!("{label} unavailable"),
                });
            }
        } else {
            rows.push("Chat context and tokens unavailable".into());
        }

        rows
    }

    pub(super) fn usage_panel(&self, cx: &mut Context<Self>, colors: Colors) -> Div {
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap_1()
            .child(on_activate(
                button(
                    "usage-panel-toggle",
                    if self.usage.expanded {
                        "Hide usage details"
                    } else {
                        "Usage and context"
                    },
                    colors,
                    false,
                ),
                cx.listener(|this, _, _, cx| {
                    this.usage.expanded = !this.usage.expanded;
                    cx.notify();
                }),
            ))
            .when(self.usage.expanded, |panel| {
                panel
                    .child(
                        div()
                            .id("usage-rows")
                            .max_h(ui_size(132.))
                            .overflow_y_scroll()
                            .text_size(ui_size(11.))
                            .text_color(rgb(colors.secondary_text))
                            .children(self.usage_rows().into_iter().enumerate().map(
                                |(index, label)| {
                                    div()
                                        .id(("usage-row", index))
                                        .role(gpui::Role::Label)
                                        .aria_value(label.clone())
                                        .px_2()
                                        .py_1()
                                        .child(label)
                                },
                            )),
                    )
                    .when(self.connected, |panel| {
                        panel.child(on_activate(
                            button("refresh-usage", "Refresh usage", colors, false),
                            cx.listener(|this, _, _, cx| {
                                if let Err(error) = this.client.usage() {
                                    this.status = error;
                                    cx.notify();
                                }
                            }),
                        ))
                    })
            })
    }
}
