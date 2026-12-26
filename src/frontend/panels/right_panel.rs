//! Resizable T3 Code-style Right Panel (`Details`, `Usage`, `Changes`).
//!
//! References (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/chat/ChatRightPanel.tsx`
//! - `apps/web/src/components/RightPanelTabs.tsx`
//! - `apps/web/src/components/chat/ThreadDetailsPanel.tsx`

use gpui::{AnyElement, Context, Div, SharedString, div, prelude::*, px, rgba};

use crate::frontend::{
    composer::{
        model::{access_descriptor, effort_label},
        pickers::{access_icon, effort_glyph},
    },
    icons::{Icon, icon},
    motion::{animated_chevron, spring_bg_layer, step_in_block},
    primitives::{
        BadgeSize, BadgeVariant, ButtonSize, ButtonVariant, badge, button, collapsible_content,
        icon_button,
    },
    shell::AppShell,
    state::project_display_name,
    theme::{FONT_MONO, Palette, Radius, TypeScale, rem, with_alpha},
    transcript::model::{
        DiffLineKind, FileOp, ThreadTranscript, TranscriptItem, WorkEntryKind, parse_unified_diff,
    },
};

pub(crate) const RIGHT_PANEL_DEFAULT_WIDTH: u16 = 308;
pub(crate) const RIGHT_PANEL_MIN_WIDTH: u16 = 260;
pub(crate) const RIGHT_PANEL_MAX_WIDTH: u16 = 460;

pub(crate) fn clamp_right_panel_width(width: f32) -> u16 {
    width
        .round()
        .clamp(RIGHT_PANEL_MIN_WIDTH as f32, RIGHT_PANEL_MAX_WIDTH as f32) as u16
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum RightPanelTab {
    #[default]
    Details,
    Usage,
    Changes,
}

impl RightPanelTab {
    pub(crate) const ALL: [Self; 3] = [Self::Details, Self::Usage, Self::Changes];

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Details => "Details",
            Self::Usage => "Usage",
            Self::Changes => "Changes",
        }
    }

    pub(crate) const fn icon(self) -> Icon {
        match self {
            Self::Details => Icon::Info,
            Self::Usage => Icon::ChartNoAxesColumn,
            Self::Changes => Icon::FileDiff,
        }
    }
}

pub(crate) struct RightPanelState {
    pub open: bool,
    pub width: u16,
    pub active_tab: RightPanelTab,
    pub expanded_diff_id: Option<String>,
}

impl Default for RightPanelState {
    fn default() -> Self {
        Self {
            open: false,
            width: RIGHT_PANEL_DEFAULT_WIDTH,
            active_tab: RightPanelTab::Details,
            expanded_diff_id: None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ThreadChangeSummary {
    pub id: String,
    pub path: String,
    pub op: FileOp,
    pub diff: String,
    pub additions: usize,
    pub deletions: usize,
}

/// Aggregates all `WorkEntryKind::FileChange` entries in a transcript into summary rows.
pub(crate) fn collect_thread_changes(transcript: &ThreadTranscript) -> Vec<ThreadChangeSummary> {
    let mut out = Vec::new();
    let mut push_entry = |id: &str, kind: &WorkEntryKind| {
        if let WorkEntryKind::FileChange { path, op, diff } = kind {
            let (_, stats) = parse_unified_diff(diff);
            out.push(ThreadChangeSummary {
                id: id.to_owned(),
                path: path.clone(),
                op: *op,
                diff: diff.clone(),
                additions: stats.additions,
                deletions: stats.deletions,
            });
        }
    };

    for item in &transcript.items {
        match item {
            TranscriptItem::ActivityCard { entry } => push_entry(&entry.id, &entry.kind),
            TranscriptItem::WorkGroup { entries, .. } => {
                for entry in entries {
                    push_entry(&entry.id, &entry.kind);
                }
            }
            _ => {}
        }
    }
    out
}

/// Counts completed/active tool & work steps across a transcript for the Details summary.
pub(crate) fn count_transcript_steps(transcript: &ThreadTranscript) -> (usize, usize) {
    let mut messages = 0usize;
    let mut work_steps = 0usize;
    for item in &transcript.items {
        match item {
            TranscriptItem::UserMessage { .. } | TranscriptItem::AssistantMessage { .. } => {
                messages += 1;
            }
            TranscriptItem::WorkGroup { entries, .. } => {
                work_steps += entries.len();
            }
            TranscriptItem::ActivityCard { .. } => {
                work_steps += 1;
            }
            _ => {}
        }
    }
    (messages, work_steps)
}

/// Renders the docked right panel (`border-l`, `36px` tab bar, scrollable body).
pub(crate) fn right_panel(shell: &AppShell, cx: &mut Context<AppShell>, p: &Palette) -> Div {
    let change_count = shell
        .active_transcript()
        .map_or(0, |t| collect_thread_changes(t).len());

    let rm = shell.state.prefs.reduced_motion;
    let mut tabs_row = div().flex().flex_1().min_w_0().items_center().gap(px(2.0));
    for (idx, tab) in RightPanelTab::ALL.into_iter().enumerate() {
        let active = shell.right_panel.active_tab == tab;
        let hover_bg = p.sidebar_row_hover;
        let fg = if active {
            p.foreground
        } else {
            p.muted_foreground
        };
        let focus_ring = p.focus_ring_inset();
        tabs_row = tabs_row.child(
            div()
                .id(("right-panel-tab", idx))
                .role(gpui::Role::Button)
                .aria_label(tab.label())
                .relative()
                .h(rem(26.0))
                .px(rem(8.0))
                .rounded(Radius::MD)
                .cursor_pointer()
                .focus_visible(move |s| s.shadow(focus_ring.clone()))
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(rem(5.0))
                .text_size(TypeScale::XS)
                .font_weight(if active {
                    TypeScale::WEIGHT_MEDIUM
                } else {
                    TypeScale::WEIGHT_NORMAL
                })
                .text_color(rgba(fg))
                .child(spring_bg_layer(
                    ("rp-tab-bg", idx),
                    Radius::MD,
                    active,
                    0x0000_0000,
                    p.sidebar_row_selected,
                    rm,
                ))
                .when(!active, |el| el.hover(move |s| s.bg(rgba(hover_bg))))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.right_panel.active_tab = tab;
                    cx.notify();
                }))
                .child(icon(tab.icon(), rem(13.0), fg))
                .child(tab.label())
                .when(tab == RightPanelTab::Changes && change_count > 0, |el| {
                    el.child(
                        div()
                            .font_family(FONT_MONO)
                            .text_size(TypeScale::XS3)
                            .text_color(rgba(p.muted_foreground))
                            .child(format!("{change_count}")),
                    )
                }),
        );
    }

    let tab_tag: usize = match shell.right_panel.active_tab {
        RightPanelTab::Details => 0,
        RightPanelTab::Usage => 1,
        RightPanelTab::Changes => 2,
    };
    let body: AnyElement = match shell.right_panel.active_tab {
        RightPanelTab::Details => details_tab(shell, cx, p).into_any_element(),
        RightPanelTab::Usage => {
            crate::frontend::usage::usage_compact_panel(shell, cx, p).into_any_element()
        }
        RightPanelTab::Changes => changes_tab(shell, cx, p).into_any_element(),
    };
    let animated_body = step_in_block(("rp-tab-body", tab_tag), body, 4.0, rm);

    div()
        .w(rem(f32::from(shell.right_panel.width)))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(rgba(p.sidebar))
        .border_l_1()
        .border_t_1()
        .border_color(rgba(p.sidebar_border))
        // Compact tab strip directly beneath ChatHeader (keeps Win32 caption buttons pinned top-right)
        .child(
            div()
                .h(rem(38.0))
                .w_full()
                .flex_shrink_0()
                .px(rem(8.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(rem(4.0))
                .border_b_1()
                .border_color(rgba(p.sidebar_border))
                .child(tabs_row)
                .child(
                    icon_button(
                        "right-panel-close",
                        p,
                        ButtonVariant::GhostMuted,
                        ButtonSize::IconXs,
                        Icon::X,
                        "Close panel",
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.right_panel.open = false;
                        cx.notify();
                    })),
                ),
        )
        // Scrollable tab content
        .child(
            div()
                .id("right-panel-scroll")
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_y_scroll()
                .p(rem(12.0))
                .flex()
                .flex_col()
                .gap(rem(12.0))
                .child(animated_body),
        )
}

fn section_card(p: &Palette, title: &'static str, content: Div) -> Div {
    div()
        .w_full()
        .rounded(Radius::XL)
        .border_1()
        .border_color(rgba(p.border))
        .bg(rgba(if p.is_dark {
            with_alpha(p.background, 0x66)
        } else {
            p.card
        }))
        .p(rem(12.0))
        .flex()
        .flex_col()
        .gap(rem(8.0))
        .child(
            div()
                .text_size(TypeScale::XS2)
                .font_weight(TypeScale::WEIGHT_MEDIUM)
                .text_color(rgba(p.muted_foreground))
                .child(title),
        )
        .child(content)
}

fn meta_row(p: &Palette, label: &'static str, value: impl IntoElement) -> Div {
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(rem(8.0))
        .text_size(TypeScale::XS)
        .child(
            div()
                .flex_shrink_0()
                .text_color(rgba(p.muted_foreground))
                .child(label),
        )
        .child(
            div()
                .min_w_0()
                .flex()
                .items_center()
                .justify_end()
                .gap(rem(5.0))
                .text_color(rgba(p.foreground))
                .child(value),
        )
}

fn details_tab(shell: &AppShell, cx: &mut Context<AppShell>, p: &Palette) -> Div {
    let selected = shell.state.selected();
    let project_name = shell
        .state
        .active_project_path()
        .map(project_display_name)
        .unwrap_or_else(|| "None".into());
    let branch = selected
        .and_then(|t| shell.state.meta(&t.id).branch)
        .unwrap_or_else(|| "detached".into());
    let model = shell.composer.active_model();
    let model_name = model
        .map_or("GPT-5.4", |m| m.short_name.as_str())
        .to_owned();
    let efforts: Vec<String> = model.map(|m| m.efforts.clone()).unwrap_or_default();
    let active_effort = shell.composer.selected_effort.clone();
    let access = shell.composer.access;
    let access_desc = access_descriptor(access);

    let (messages, work_steps) = shell
        .active_transcript()
        .map_or((0, 0), count_transcript_steps);
    let changes_count = shell
        .active_transcript()
        .map_or(0, |t| collect_thread_changes(t).len());

    let context_rows = div()
        .flex()
        .flex_col()
        .gap(rem(7.0))
        .child(meta_row(
            p,
            "Project",
            div()
                .flex()
                .items_center()
                .gap(rem(5.0))
                .min_w_0()
                .child(icon(Icon::Folder, rem(12.0), p.muted_foreground))
                .child(div().min_w_0().truncate().child(project_name)),
        ))
        .child(meta_row(
            p,
            "Branch",
            div()
                .flex()
                .items_center()
                .gap(rem(5.0))
                .min_w_0()
                .font_family(FONT_MONO)
                .text_size(TypeScale::XS2)
                .child(icon(Icon::GitBranch, rem(12.0), p.muted_foreground))
                .child(div().min_w_0().truncate().child(branch)),
        ))
        .child(meta_row(
            p,
            "Model",
            div()
                .flex()
                .items_center()
                .gap(rem(6.0))
                .child(model_name)
                .when(!efforts.is_empty(), |r| {
                    r.child(effort_glyph(
                        "rp-eff",
                        &efforts,
                        &active_effort,
                        p,
                        shell.state.prefs.reduced_motion,
                    ))
                }),
        ))
        .child(meta_row(
            p,
            "Effort",
            div().child(effort_label(&active_effort)),
        ))
        .child(meta_row(
            p,
            "Permissions",
            div()
                .flex()
                .items_center()
                .gap(rem(5.0))
                .child(icon(access_icon(access), rem(12.0), p.muted_foreground))
                .child(access_desc.short_label),
        ));

    let activity_rows = div()
        .flex()
        .flex_col()
        .gap(rem(7.0))
        .child(meta_row(
            p,
            "Messages",
            div().font_family(FONT_MONO).child(format!("{messages}")),
        ))
        .child(meta_row(
            p,
            "Tool steps",
            div().font_family(FONT_MONO).child(format!("{work_steps}")),
        ))
        .child(meta_row(
            p,
            "Files changed",
            div()
                .font_family(FONT_MONO)
                .child(format!("{changes_count}")),
        ));

    let quick_actions = div()
        .flex()
        .flex_col()
        .gap(rem(6.0))
        .child(
            button(
                "rp-action-terminal",
                p,
                ButtonVariant::Outline,
                ButtonSize::Xs,
                Some("Open terminal"),
                Some(Icon::Terminal),
                false,
            )
            .w_full()
            .justify_start()
            .on_click(cx.listener(|this, _, window, cx| {
                this.toggle_terminal(window, cx);
            })),
        )
        .child(
            button(
                "rp-action-review",
                p,
                ButtonVariant::Outline,
                ButtonSize::Xs,
                Some("Start inline review"),
                Some(Icon::GitCompare),
                !shell.state.connection.is_connected(),
            )
            .w_full()
            .justify_start()
            .on_click(cx.listener(|this, _, window, cx| {
                this.toggle_review_setup(window, cx);
            })),
        )
        .child(
            button(
                "rp-action-usage",
                p,
                ButtonVariant::Outline,
                ButtonSize::Xs,
                Some("Open Usage view"),
                Some(Icon::ChartNoAxesColumn),
                false,
            )
            .w_full()
            .justify_start()
            .on_click(cx.listener(|this, _, _, cx| {
                this.state.route = crate::frontend::state::ShellRoute::Usage;
                cx.notify();
            })),
        )
        .child(
            button(
                "rp-action-changes",
                p,
                ButtonVariant::Outline,
                ButtonSize::Xs,
                Some("Inspect changed files"),
                Some(Icon::FileDiff),
                changes_count == 0,
            )
            .w_full()
            .justify_start()
            .on_click(cx.listener(|this, _, _, cx| {
                this.right_panel.active_tab = RightPanelTab::Changes;
                cx.notify();
            })),
        );

    div()
        .flex()
        .flex_col()
        .gap(rem(12.0))
        .child(section_card(p, "Session context", context_rows))
        .child(section_card(p, "Thread activity", activity_rows))
        .child(section_card(p, "Quick actions", quick_actions))
}

fn changes_tab(shell: &AppShell, cx: &mut Context<AppShell>, p: &Palette) -> Div {
    let changes = shell
        .active_transcript()
        .map(collect_thread_changes)
        .unwrap_or_default();

    if changes.is_empty() {
        return section_card(
            p,
            "File changes",
            div()
                .py(rem(12.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(rem(6.0))
                .child(icon(Icon::FileDiff, rem(20.0), p.muted_foreground))
                .child(
                    div()
                        .text_size(TypeScale::XS)
                        .text_color(rgba(p.muted_foreground))
                        .child("No file edits recorded in this thread yet."),
                ),
        );
    }

    let rm = shell.state.prefs.reduced_motion;
    let mut list = div().flex().flex_col().gap(rem(8.0));
    for (idx, change) in changes.into_iter().enumerate() {
        let is_open = shell.right_panel.expanded_diff_id.as_deref() == Some(change.id.as_str());
        let id_toggle = change.id.clone();
        let (op_variant, op_label) = match change.op {
            FileOp::Added => (BadgeVariant::Success, "A"),
            FileOp::Updated => (BadgeVariant::Info, "M"),
            FileOp::Deleted => (BadgeVariant::Error, "D"),
        };

        let focus_ring = p.focus_ring_inset();
        let row_label = format!("Toggle diff for {}", change.path);
        let mut card = div()
            .w_full()
            .rounded(Radius::XL)
            .border_1()
            .border_color(rgba(p.border))
            .bg(rgba(if p.is_dark {
                with_alpha(p.background, 0x66)
            } else {
                p.card
            }))
            .overflow_hidden()
            .child(
                div()
                    .id(("rp-change-row", idx))
                    .role(gpui::Role::Button)
                    .aria_label(row_label)
                    .cursor_pointer()
                    .focus_visible(move |s| s.shadow(focus_ring.clone()))
                    .px(rem(10.0))
                    .py(rem(8.0))
                    .flex()
                    .items_center()
                    .gap(rem(8.0))
                    .hover(|s| s.bg(rgba(p.sidebar_row_hover)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.right_panel.expanded_diff_id.as_deref() == Some(id_toggle.as_str())
                        {
                            this.right_panel.expanded_diff_id = None;
                        } else {
                            this.right_panel.expanded_diff_id = Some(id_toggle.clone());
                        }
                        cx.notify();
                    }))
                    .child(badge(p, op_variant, BadgeSize::Sm, op_label, None))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family(FONT_MONO)
                            .text_size(TypeScale::XS2)
                            .text_color(rgba(p.foreground))
                            .child(change.path),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap(rem(4.0))
                            .font_family(FONT_MONO)
                            .text_size(TypeScale::XS3)
                            .child(
                                div()
                                    .text_color(rgba(p.success_foreground))
                                    .child(format!("+{}", change.additions)),
                            )
                            .child(
                                div()
                                    .text_color(rgba(p.error_foreground))
                                    .child(format!("-{}", change.deletions)),
                            ),
                    )
                    .child(animated_chevron(
                        SharedString::from(format!("rp-diff-chev:{idx}")),
                        icon(Icon::ChevronDown, rem(12.0), p.muted_foreground),
                        is_open,
                        rm,
                    )),
            );

        if is_open {
            let (lines, _) = parse_unified_diff(&change.diff);
            let mut diff_box = div()
                .w_full()
                .border_t_1()
                .border_color(rgba(p.border))
                .bg(rgba(p.code_background))
                .py(rem(4.0))
                .flex()
                .flex_col()
                .font_family(FONT_MONO)
                .text_size(TypeScale::XS3)
                .line_height(rem(15.0));

            for line in lines {
                let (bg, fg) = match line.kind {
                    DiffLineKind::Added => (p.success_surface, p.success_foreground),
                    DiffLineKind::Removed => (p.error_surface, p.error_foreground),
                    DiffLineKind::Hunk => (p.info_surface, p.info_foreground),
                    DiffLineKind::Meta | DiffLineKind::Context => (0x0000_0000, p.code_foreground),
                };
                diff_box = diff_box.child(
                    div()
                        .w_full()
                        .px(rem(8.0))
                        .bg(rgba(bg))
                        .text_color(rgba(fg))
                        .child(line.text),
                );
            }
            card = card.child(collapsible_content(
                SharedString::from(format!("rp-diff-body:{idx}")),
                diff_box,
                rm,
            ));
        }

        list = list.child(card);
    }

    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::transcript::model::{EntryStatus, WorkEntry};

    #[test]
    fn right_panel_width_clamps_to_bounds() {
        assert_eq!(clamp_right_panel_width(120.0), RIGHT_PANEL_MIN_WIDTH);
        assert_eq!(clamp_right_panel_width(900.0), RIGHT_PANEL_MAX_WIDTH);
        assert_eq!(clamp_right_panel_width(342.4), 342);
    }

    #[test]
    fn collect_thread_changes_aggregates_standalone_and_grouped_edits() {
        let transcript = ThreadTranscript {
            has_older: false,
            loading_older: false,
            items: vec![
                TranscriptItem::ActivityCard {
                    entry: WorkEntry {
                        id: "c1".into(),
                        status: EntryStatus::Completed,
                        duration_ms: None,
                        kind: WorkEntryKind::FileChange {
                            path: "src/a.rs".into(),
                            op: FileOp::Updated,
                            diff: "--- a/src/a.rs\n+++ b/src/a.rs\n@@ -1 +1 @@\n-old\n+new\n+more"
                                .into(),
                        },
                    },
                },
                TranscriptItem::WorkGroup {
                    id: "wg1".into(),
                    duration_ms: None,
                    running: false,
                    entries: vec![WorkEntry {
                        id: "c2".into(),
                        status: EntryStatus::Completed,
                        duration_ms: None,
                        kind: WorkEntryKind::FileChange {
                            path: "src/b.rs".into(),
                            op: FileOp::Added,
                            diff: "+fn hi() {}".into(),
                        },
                    }],
                },
            ],
        };

        let changes = collect_thread_changes(&transcript);
        assert_eq!(changes.len(), 2);
        assert_eq!(changes[0].path, "src/a.rs");
        assert_eq!(changes[0].additions, 2);
        assert_eq!(changes[0].deletions, 1);
        assert_eq!(changes[1].path, "src/b.rs");
        assert_eq!(changes[1].additions, 1);
        assert_eq!(changes[1].deletions, 0);

        let (msgs, steps) = count_transcript_steps(&transcript);
        assert_eq!(msgs, 0);
        assert_eq!(steps, 2);
    }
}
