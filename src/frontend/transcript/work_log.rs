//! Quiet T3 Code `WorkLog` groups, `ShellCommandBlock`, `FileChangeCard` diffs,
//! reasoning traces, tool calls, searches, and review cards.
//!
//! References (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/chat/WorkLog.tsx` (`min-h-6 gap-1.5 text-sm text-secondary-label`)
//! - `apps/web/src/components/chat/TimelineWorkGroupRows.tsx`
//! - `apps/web/src/components/chat/ShellCommandBlock.tsx` (`$`, 4-line clamp + Show more/less)
//! - `apps/web/src/components/chat/DiffStatLabel.tsx`

use gpui::{AnyElement, Context, Div, SharedString, div, prelude::*, rgba};

use crate::frontend::{
    icons::{Icon, icon},
    motion::animated_chevron,
    primitives::{
        BadgeSize, BadgeVariant, InlineButtonTone, SpinnerSize, badge, collapsible_content,
        inline_button, spinner,
    },
    shell::AppShell,
    theme::{FONT_MONO, Palette, Radius, TypeScale, rem, with_alpha},
};

use super::model::{
    DiffLineKind, EntryStatus, WorkEntry, WorkEntryKind, format_duration, parse_unified_diff,
};

/// Renders a collapsible `"Worked for Xs · N steps"` work group (`WorkLog.tsx` +
/// `TimelineWorkGroupRows.tsx`).
pub(crate) fn work_group_row(
    group_id: &str,
    duration_ms: Option<u64>,
    running: bool,
    entries: &[WorkEntry],
    shell: &AppShell,
    p: &Palette,
    cx: &mut Context<AppShell>,
) -> Div {
    let rm = shell.state.prefs.reduced_motion;
    let expanded = shell.transcript_view.is_expanded(group_id) || running;
    let id_toggle = group_id.to_owned();
    let step_count = entries.len();
    let steps_word = if step_count == 1 { "step" } else { "steps" };
    let summary = if running {
        format!("Working · {step_count} {steps_word}")
    } else if let Some(ms) = duration_ms {
        format!(
            "Worked for {} · {step_count} {steps_word}",
            format_duration(ms)
        )
    } else {
        format!("Worked · {step_count} {steps_word}")
    };

    let lead_icon = if running {
        spinner(
            SharedString::from(format!("wg-spin:{group_id}")),
            SpinnerSize::Xs,
            p.info,
            rm,
        )
        .into_any_element()
    } else {
        icon(Icon::Sparkles, rem(14.0), p.muted_foreground).into_any_element()
    };

    let focus_ring = p.focus_ring_inset();
    let header = div()
        .id(SharedString::from(format!("wg-hdr:{group_id}")))
        .role(gpui::Role::Button)
        .flex()
        .items_center()
        .gap(rem(6.0))
        .min_h(rem(26.0))
        .px(rem(4.0))
        .py(rem(2.0))
        .rounded(Radius::MD)
        .text_size(TypeScale::SM)
        .text_color(rgba(p.muted_foreground))
        .cursor_pointer()
        .hover(|s| s.text_color(rgba(p.foreground)))
        .focus_visible(move |s| s.shadow(focus_ring.clone()))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.transcript_view.toggle_expanded(&id_toggle);
            cx.notify();
        }))
        .child(
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .size(rem(20.0))
                .child(lead_icon),
        )
        .child(div().min_w_0().truncate().child(summary))
        .child(animated_chevron(
            SharedString::from(format!(
                "wg-chev:{group_id}:{}",
                if expanded { "open" } else { "closed" }
            )),
            icon(Icon::ChevronDown, rem(12.0), p.muted_foreground),
            expanded,
            rm,
        ));

    div()
        .flex()
        .flex_col()
        .w_full()
        .min_w_0()
        .pb(rem(4.0))
        .child(header)
        .when(expanded, |col| {
            // `WorkLogList` indentation (`ps-4` = 16px, subtle left guide rule).
            col.child(collapsible_content(
                SharedString::from(format!("wg-body:{group_id}")),
                div()
                    .ml(rem(13.0))
                    .pl(rem(12.0))
                    .mt(rem(2.0))
                    .border_l_1()
                    .border_color(rgba(with_alpha(p.border, 0xCC)))
                    .flex()
                    .flex_col()
                    .gap(rem(4.0))
                    .children(
                        entries
                            .iter()
                            .map(|entry| work_entry_row(entry, false, shell, p, cx)),
                    ),
                rm,
            ))
        })
}

/// Renders a single work entry (either inside an expanded `WorkGroup` or as a
/// standalone visible card for failures, diffs, or reviews).
pub(crate) fn work_entry_row(
    entry: &WorkEntry,
    standalone: bool,
    shell: &AppShell,
    p: &Palette,
    cx: &mut Context<AppShell>,
) -> Div {
    let rm = shell.state.prefs.reduced_motion;
    // Failed, running, and standalone diff/review entries default to expanded so
    // actionable details are immediately readable.
    let default_open = standalone
        && matches!(
            entry.status,
            EntryStatus::Failed | EntryStatus::Declined | EntryStatus::Running
        )
        || standalone
            && matches!(
                entry.kind,
                WorkEntryKind::FileChange { .. } | WorkEntryKind::Review { .. }
            );
    let toggled = shell.transcript_view.is_expanded(&entry.id);
    let expanded = if default_open { !toggled } else { toggled };
    let id_toggle = entry.id.clone();

    let (glyph, icon_color, title, trailing_badge): (Icon, u32, String, Option<AnyElement>) =
        match &entry.kind {
            WorkEntryKind::Reasoning { .. } => (
                Icon::Sparkles,
                p.muted_foreground,
                match entry.duration_ms {
                    Some(ms) => format!("Thought for {}", format_duration(ms)),
                    None => "Reasoning summary".into(),
                },
                None,
            ),
            WorkEntryKind::Command {
                command, exit_code, ..
            } => {
                let first_line = command.lines().next().unwrap_or(command);
                let badge_el = exit_code.map(|code| {
                    badge(
                        p,
                        if code == 0 {
                            BadgeVariant::Secondary
                        } else {
                            BadgeVariant::Error
                        },
                        BadgeSize::Sm,
                        format!("exit {code}"),
                        None,
                    )
                    .into_any_element()
                });
                let ic_color = if entry.status == EntryStatus::Failed {
                    p.error
                } else {
                    p.muted_foreground
                };
                (
                    Icon::Terminal,
                    ic_color,
                    format!("Ran `{first_line}`"),
                    badge_el,
                )
            }
            WorkEntryKind::FileChange { path, op, diff } => {
                let (_, stats) = parse_unified_diff(diff);
                let stat_el = Some(diff_stat_label(stats.additions, stats.deletions, p));
                (
                    Icon::FileDiff,
                    if entry.status == EntryStatus::Declined {
                        p.warning
                    } else {
                        p.muted_foreground
                    },
                    format!("{} {path}", op.label()),
                    stat_el,
                )
            }
            WorkEntryKind::ToolCall {
                server,
                tool,
                summary,
                ..
            } => {
                let prefix = server
                    .as_deref()
                    .map(|s| format!("{s} / "))
                    .unwrap_or_default();
                let label = if summary.is_empty() {
                    format!("{prefix}{tool}")
                } else {
                    format!("{prefix}{tool} · {summary}")
                };
                (Icon::Wrench, p.muted_foreground, label, None)
            }
            WorkEntryKind::WebSearch { query, .. } => (
                Icon::Globe,
                p.muted_foreground,
                format!("Searched \"{query}\""),
                None,
            ),
            WorkEntryKind::Review { target, .. } => (
                Icon::GitCompare,
                p.info,
                format!("Code review · {target}"),
                Some(
                    badge(
                        p,
                        if entry.status == EntryStatus::Completed {
                            BadgeVariant::Success
                        } else {
                            BadgeVariant::Info
                        },
                        BadgeSize::Sm,
                        match entry.status {
                            EntryStatus::Running => "In progress",
                            EntryStatus::Completed => "Completed",
                            EntryStatus::Failed => "Failed",
                            EntryStatus::Declined => "Declined",
                            EntryStatus::Interrupted => "Interrupted",
                        },
                        None,
                    )
                    .into_any_element(),
                ),
            ),
        };

    let lead = if entry.status == EntryStatus::Running {
        spinner(
            SharedString::from(format!("we-spin:{}", entry.id)),
            SpinnerSize::Xs,
            p.info,
            rm,
        )
        .into_any_element()
    } else {
        icon(glyph, rem(14.0), icon_color).into_any_element()
    };

    let focus_ring = p.focus_ring_inset();
    let header_line = div()
        .id(SharedString::from(format!("we-hdr:{}", entry.id)))
        .role(gpui::Role::Button)
        .flex()
        .items_center()
        .gap(rem(6.0))
        .min_h(rem(24.0))
        .px(rem(4.0))
        .py(rem(2.0))
        .rounded(Radius::MD)
        .text_size(TypeScale::SM)
        .text_color(rgba(if entry.status == EntryStatus::Failed {
            p.error_foreground
        } else {
            p.muted_foreground
        }))
        .cursor_pointer()
        .hover(|s| s.text_color(rgba(p.foreground)))
        .focus_visible(move |s| s.shadow(focus_ring.clone()))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.transcript_view.toggle_expanded(&id_toggle);
            cx.notify();
        }))
        .child(
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .size(rem(20.0))
                .child(lead),
        )
        .child(div().flex_1().min_w_0().truncate().child(title))
        .when_some(trailing_badge, |row, b| row.child(b))
        .when_some(entry.duration_ms, |row, ms| {
            row.child(
                div()
                    .flex_shrink_0()
                    .font_family(FONT_MONO)
                    .text_size(TypeScale::XS2)
                    .text_color(rgba(p.muted_foreground))
                    .child(format_duration(ms)),
            )
        })
        .child(animated_chevron(
            SharedString::from(format!(
                "we-chev:{}:{}",
                entry.id,
                if expanded { "open" } else { "closed" }
            )),
            icon(Icon::ChevronDown, rem(12.0), p.muted_foreground),
            expanded,
            rm,
        ));

    let detail = if expanded {
        Some(work_entry_detail(entry, shell, p, cx))
    } else {
        None
    };

    div()
        .flex()
        .flex_col()
        .w_full()
        .min_w_0()
        .when(standalone, |d| d.pb(rem(6.0)))
        .child(header_line)
        .when_some(detail, |col, body| {
            col.child(collapsible_content(
                SharedString::from(format!("we-body:{}", entry.id)),
                body,
                rm,
            ))
        })
}

fn diff_stat_label(additions: usize, deletions: usize, p: &Palette) -> AnyElement {
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(rem(4.0))
        .font_family(FONT_MONO)
        .text_size(TypeScale::XS2)
        .when(additions > 0, |row| {
            row.child(
                div()
                    .text_color(rgba(p.success_foreground))
                    .child(format!("+{additions}")),
            )
        })
        .when(deletions > 0, |row| {
            row.child(
                div()
                    .text_color(rgba(p.error_foreground))
                    .child(format!("-{deletions}")),
            )
        })
        .into_any_element()
}

fn work_entry_detail(
    entry: &WorkEntry,
    shell: &AppShell,
    p: &Palette,
    cx: &mut Context<AppShell>,
) -> Div {
    match &entry.kind {
        WorkEntryKind::Reasoning { summary } => div()
            .ml(rem(26.0))
            .mt(rem(2.0))
            .mb(rem(4.0))
            .text_size(TypeScale::XS)
            .line_height(rem(18.0))
            .text_color(rgba(p.muted_foreground))
            .child(summary.clone()),
        WorkEntryKind::Command {
            command,
            cwd,
            exit_code,
            output,
        } => {
            // T3 Code `ShellCommandBlock.tsx`: rounded-lg border bg-code, header with `$` +
            // collapsible 4-line command + Show more/less, border-t output region.
            let lines: Vec<&str> = command.lines().collect();
            let is_long = lines.len() > 4;
            let cmd_expanded = shell.transcript_view.expanded_commands.contains(&entry.id);
            let shown_command = if is_long && !cmd_expanded {
                lines[..4].join("\n")
            } else {
                command.clone()
            };
            let id_cmd = entry.id.clone();

            div()
                .ml(rem(4.0))
                .mt(rem(4.0))
                .mb(rem(4.0))
                .overflow_hidden()
                .rounded(Radius::LG)
                .border_1()
                .border_color(rgba(p.border))
                .bg(rgba(p.code_background))
                .font_family(FONT_MONO)
                .text_size(TypeScale::XS)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(rem(4.0))
                        .px(rem(12.0))
                        .py(rem(6.0))
                        .bg(rgba(with_alpha(p.foreground, 0x0D))) // bg-foreground/5
                        .child(
                            div()
                                .flex()
                                .items_start()
                                .gap(rem(8.0))
                                .child(div().text_color(rgba(p.muted_foreground)).child("$"))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_color(rgba(with_alpha(p.foreground, 0xD9)))
                                        .child(shown_command),
                                )
                                .when_some(*exit_code, |row, code| {
                                    row.child(
                                        div()
                                            .flex_shrink_0()
                                            .text_size(TypeScale::XS2)
                                            .text_color(rgba(if code == 0 {
                                                p.muted_foreground
                                            } else {
                                                p.error_foreground
                                            }))
                                            .child(format!("exit {code}")),
                                    )
                                }),
                        )
                        .when(is_long, |col| {
                            col.child(
                                inline_button(
                                    SharedString::from(format!("cmd-more:{}", entry.id)),
                                    p,
                                    InlineButtonTone::Muted,
                                    if cmd_expanded {
                                        "Show less"
                                    } else {
                                        "Show more"
                                    },
                                    false,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        if !this.transcript_view.expanded_commands.remove(&id_cmd) {
                                            this.transcript_view
                                                .expanded_commands
                                                .insert(id_cmd.clone());
                                        }
                                        cx.notify();
                                    },
                                )),
                            )
                        })
                        .when_some(cwd.clone(), |col, dir| {
                            col.child(
                                div()
                                    .text_size(TypeScale::XS3)
                                    .text_color(rgba(p.muted_foreground))
                                    .child(dir),
                            )
                        }),
                )
                .when(!output.is_empty(), |card| {
                    card.child(
                        div()
                            .id(SharedString::from(format!("cmd-out:{}", entry.id)))
                            .max_h(rem(260.0))
                            .overflow_y_scroll()
                            .border_t_1()
                            .border_color(rgba(p.border))
                            .px(rem(12.0))
                            .py(rem(8.0))
                            .line_height(rem(17.0))
                            .text_color(rgba(p.code_foreground))
                            .child(output.clone()),
                    )
                })
        }
        WorkEntryKind::FileChange { diff, .. } => {
            let (lines, _) = parse_unified_diff(diff);
            div()
                .ml(rem(4.0))
                .mt(rem(4.0))
                .mb(rem(4.0))
                .overflow_hidden()
                .rounded(Radius::LG)
                .border_1()
                .border_color(rgba(p.border))
                .bg(rgba(p.code_background))
                .font_family(FONT_MONO)
                .text_size(TypeScale::XS)
                .line_height(rem(18.0))
                .child(
                    div()
                        .id(SharedString::from(format!("diff-scroll:{}", entry.id)))
                        .max_h(rem(300.0))
                        .overflow_y_scroll()
                        .py(rem(4.0))
                        .flex()
                        .flex_col()
                        .children(lines.into_iter().map(|line| {
                            let (bg, fg) = match line.kind {
                                DiffLineKind::Added => (p.success_surface, p.success_foreground),
                                DiffLineKind::Removed => (p.error_surface, p.error_foreground),
                                DiffLineKind::Hunk => (p.info_surface, p.info_foreground),
                                DiffLineKind::Meta => (0x0000_0000, p.muted_foreground),
                                DiffLineKind::Context => (0x0000_0000, p.code_foreground),
                            };
                            div()
                                .w_full()
                                .px(rem(10.0))
                                .bg(rgba(bg))
                                .text_color(rgba(fg))
                                .child(line.text)
                        })),
                )
        }
        WorkEntryKind::ToolCall { detail, .. } | WorkEntryKind::WebSearch { detail, .. } => div()
            .ml(rem(26.0))
            .mt(rem(2.0))
            .mb(rem(4.0))
            .px(rem(10.0))
            .py(rem(6.0))
            .rounded(Radius::MD)
            .border_1()
            .border_color(rgba(p.border))
            .bg(rgba(p.code_background))
            .font_family(FONT_MONO)
            .text_size(TypeScale::XS)
            .text_color(rgba(p.muted_foreground))
            .child(detail.clone()),
        WorkEntryKind::Review { findings, .. } => div()
            .ml(rem(4.0))
            .mt(rem(4.0))
            .mb(rem(4.0))
            .p(rem(12.0))
            .rounded(Radius::LG)
            .border_1()
            .border_color(rgba(p.info_border))
            .bg(rgba(p.info_surface))
            .text_size(TypeScale::XS)
            .line_height(rem(18.0))
            .text_color(rgba(p.foreground))
            .child(findings.clone()),
    }
}
