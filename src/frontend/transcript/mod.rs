//! Virtualized conversation timeline (`MessagesTimeline`), `ThreadFindBar`,
//! `ScrollToEndButton`, and Mermaid fullscreen viewer.
//!
//! References (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/chat/MessagesTimeline.tsx` (`max-w-[46rem]` lane, virtualization)
//! - `apps/web/src/components/chat/TimelineOverlays.tsx` (`ScrollToEndButton`)
//! - `apps/web/src/components/chat/ThreadFindBar.tsx` (`Ctrl+F`, `top-3 right-3`, prev/next/count)

pub(crate) mod markdown;
pub(crate) mod mermaid;
pub(crate) mod model;
pub(crate) mod navigation;
pub(crate) mod rows;
pub(crate) mod work_log;

use gpui::{
    AnyElement, Context, Div, SharedString, Window, div, linear_color_stop, linear_gradient, list,
    prelude::*, px, rgba,
};

use crate::frontend::{
    icons::Icon,
    motion::step_in_block,
    primitives::{
        ButtonSize, ButtonVariant, EmptySize, SkeletonShape, animated_overlay, button, empty_state,
        icon_button, popover_surface, skeleton,
    },
    shell::AppShell,
    theme::{Layout, Palette, Radius, TypeScale, rem, with_alpha},
};

use model::TranscriptItem;

/// Renders the virtualized conversation timeline, top-right `ThreadFindBar`,
/// floating `ScrollToEndButton`, and subtle top/bottom edge scroll fades.
pub(crate) fn timeline_view(
    shell: &AppShell,
    _window: &Window,
    cx: &mut Context<AppShell>,
    p: &Palette,
) -> Div {
    let Some(transcript) = shell.active_transcript() else {
        return div().flex_1().min_h_0().flex().child(step_in_block(
            "timeline-empty-none",
            empty_state(
                p,
                EmptySize::Default,
                Some(Icon::MessageSquare),
                "No messages yet",
                "Start a conversation or switch to a preview thread in the sidebar.",
                None,
            ),
            6.0,
            shell.state.prefs.reduced_motion,
        ));
    };

    if transcript.items.is_empty() && !transcript.has_older {
        return div().flex_1().min_h_0().flex().child(step_in_block(
            "timeline-empty-thread",
            empty_state(
                p,
                EmptySize::Default,
                Some(Icon::MessageSquare),
                "Empty conversation",
                "Messages, tool runs, diffs, and diagrams will appear here.",
                None,
            ),
            6.0,
            shell.state.prefs.reduced_motion,
        ));
    }

    let palette_copy = *p;
    let entity = cx.entity().clone();
    let list_view = list(shell.transcript_list.clone(), move |ix, _window, cx| {
        entity.update(cx, |this, cx| render_list_slot(this, ix, &palette_copy, cx))
    })
    .size_full();

    // Show floating ScrollToEndButton only when user is meaningfully scrolled up from tail.
    let total_rows = shell.transcript_list.item_count();
    let max_off = shell.transcript_list.max_offset_for_scrollbar().y;
    let cur_off = -shell.transcript_list.scroll_px_offset_for_scrollbar().y;
    let scrollable = max_off > px(1.0);
    let scrolled_up = scrollable
        && !shell.transcript_list.is_following_tail()
        && total_rows > 1
        && (max_off - cur_off) > px(24.0);
    let has_streaming = transcript.items.iter().any(|item| {
        matches!(
            item,
            TranscriptItem::AssistantMessage {
                streaming: true,
                ..
            } | TranscriptItem::WorkGroup { running: true, .. }
        )
    });

    let fade_clear = with_alpha(p.background, 0x00);

    div()
        .relative()
        .flex_1()
        .min_h_0()
        .w_full()
        .flex()
        .flex_col()
        .bg(rgba(p.background))
        .on_scroll(cx.listener(|this, _, _, _| {
            this.transcript_nav.cancel_jump();
        }))
        .child(list_view)
        // Subtle 24px top titlebar scroll fade (`--workspace-titlebar-scroll-fade-height: 1.5rem`).
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(rem(24.0))
                .bg(linear_gradient(
                    180.0,
                    linear_color_stop(rgba(p.background), 0.0),
                    linear_color_stop(rgba(fade_clear), 1.0),
                )),
        )
        .child(navigation::turn_rail(shell, p, cx))
        .child(navigation::transcript_scrollbar(shell, p, cx))
        .when(scrolled_up, |stage| {
            stage.child(scroll_to_end_button(
                if has_streaming {
                    Some("Streaming")
                } else {
                    None
                },
                p,
                shell.state.prefs.reduced_motion,
                cx,
            ))
        })
        .children(thread_find_bar(shell, p, cx))
}

/// Slot 0 (when `has_older`) is the "Load older turns" header; remaining slots
/// map 1:1 to `transcript.items`.
fn render_list_slot(
    shell: &AppShell,
    slot_ix: usize,
    p: &Palette,
    cx: &mut Context<AppShell>,
) -> AnyElement {
    let Some(transcript) = shell.active_transcript() else {
        return div().into_any_element();
    };
    let has_older_slot = transcript.has_older || transcript.loading_older;
    if has_older_slot && slot_ix == 0 {
        let live_rm = shell.effective_reduced_motion();
        let inner = if transcript.loading_older {
            div()
                .flex()
                .flex_col()
                .gap(rem(8.0))
                .py(rem(12.0))
                .child(skeleton(
                    "older-sk-1",
                    p,
                    SkeletonShape::Block,
                    rem(220.0),
                    rem(14.0),
                    live_rm,
                ))
                .child(skeleton(
                    "older-sk-2",
                    p,
                    SkeletonShape::Block,
                    rem(320.0),
                    rem(14.0),
                    live_rm,
                ))
                .into_any_element()
        } else {
            div()
                .flex()
                .justify_center()
                .py(rem(12.0))
                .child(
                    button(
                        "load-older-turns",
                        p,
                        ButtonVariant::Outline,
                        ButtonSize::Xs,
                        Some("Load older turns"),
                        Some(Icon::ChevronUp),
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.load_older_turns(cx))),
                )
                .into_any_element()
        };
        return centered_lane(inner, false, false, p).into_any_element();
    }

    let item_ix = if has_older_slot { slot_ix - 1 } else { slot_ix };
    let Some(item) = transcript.items.get(item_ix) else {
        return div().into_any_element();
    };

    let is_find_match = shell.transcript_view.find.open
        && shell
            .transcript_view
            .find
            .matched_indices
            .contains(&item_ix);
    let is_active_match = shell.transcript_view.find.open
        && shell.transcript_view.find.active_item_index() == Some(item_ix);

    let row_el = match item {
        TranscriptItem::UserMessage {
            id,
            text,
            timestamp,
            attachments,
        } => rows::user_message_row(id, text, timestamp.as_deref(), attachments, shell, p, cx),
        TranscriptItem::AssistantMessage {
            id,
            text,
            timestamp,
            streaming,
            interrupted,
        } => rows::assistant_message_row(
            rows::AssistantRowProps {
                id,
                text,
                timestamp: timestamp.as_deref(),
                streaming: *streaming,
                interrupted: *interrupted,
            },
            shell,
            p,
            cx,
        ),
        TranscriptItem::WorkGroup {
            id,
            duration_ms,
            running,
            entries,
        } => work_log::work_group_row(id, *duration_ms, *running, entries, shell, p, cx),
        TranscriptItem::ActivityCard { entry } => {
            work_log::work_entry_row(entry, true, shell, p, cx)
        }
        TranscriptItem::ProposedPlan {
            id,
            title,
            markdown,
            decision,
        } => crate::frontend::composer::plan_card::proposed_plan_card(
            id, title, markdown, *decision, shell, p, cx,
        ),
        TranscriptItem::SystemDivider {
            label,
            detail,
            tone,
            ..
        } => rows::system_divider_row(label, detail.as_deref(), *tone, p),
    };

    let item_id = item.id();
    let rm = shell.state.prefs.reduced_motion;
    let is_recent = shell.transcript_view.is_recent(item_id);
    let is_last = item_ix + 1 == transcript.items.len();
    let is_selected = shell.transcript_view.is_item_selected(item_ix);
    let sel_bg = with_alpha(p.primary, 0x18);
    let content = div()
        .id(("tx-slot-sel", item_ix))
        .rounded(Radius::LG)
        .when(is_selected, |d| d.bg(rgba(sel_bg)))
        .on_mouse_down(
            gpui::MouseButton::Left,
            cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                if ev.modifiers.shift {
                    this.transcript_view
                        .select_item_with_modifier(item_ix, true);
                    cx.notify();
                } else if ev.modifiers.control {
                    this.transcript_view
                        .select_item_with_modifier(item_ix, false);
                    cx.notify();
                } else if this.transcript_view.selected_range.is_some() {
                    this.transcript_view.clear_selection();
                    cx.notify();
                }
            }),
        )
        .child(if is_recent {
            step_in_block(
                SharedString::from(format!("row-in:{item_id}")),
                row_el,
                6.0,
                rm,
            )
        } else {
            row_el.into_any_element()
        });
    centered_lane(
        div().when(is_last, |d| d.pb(rem(32.0))).child(content),
        is_find_match,
        is_active_match,
        p,
    )
    .into_any_element()
}

/// Centers content in T3 Code's `--chat-content-max-width: 46rem` (`736px`) lane.
fn centered_lane(
    child: impl IntoElement,
    is_find_match: bool,
    is_active_match: bool,
    p: &Palette,
) -> Div {
    div()
        .w_full()
        .px(Layout::WORKSPACE_GUTTER)
        .py(px(2.0))
        .child(
            div()
                .mx_auto()
                .w_full()
                .max_w(Layout::CHAT_CONTENT_MAX_WIDTH)
                .rounded(Radius::LG)
                .when(is_active_match, |lane| {
                    lane.bg(rgba(with_alpha(
                        p.primary,
                        if p.is_dark { 0x1F } else { 0x14 },
                    )))
                    .shadow(p.focus_ring_inset())
                })
                .when(is_find_match && !is_active_match, |lane| {
                    lane.bg(rgba(with_alpha(
                        p.warning,
                        if p.is_dark { 0x14 } else { 0x10 },
                    )))
                })
                .child(child),
        )
}

/// Floating centered pill matching `TimelineOverlays.tsx:31-58`.
fn scroll_to_end_button(
    summary: Option<&'static str>,
    p: &Palette,
    reduced_motion: bool,
    cx: &mut Context<AppShell>,
) -> AnyElement {
    let pill = button(
        "scroll-to-end-btn",
        p,
        ButtonVariant::Outline,
        ButtonSize::XsPill,
        Some("Scroll to end"),
        Some(Icon::ChevronDown),
        false,
    )
    .bg(rgba(p.popover))
    .shadow(p.popover_shadows())
    .when_some(summary, |b, text| {
        b.child(
            div()
                .text_color(rgba(p.muted_foreground))
                .child(format!("· {text}")),
        )
    })
    .on_click(cx.listener(|this, _, window, cx| {
        this.jump_transcript_to(None, window, cx);
    }));

    div()
        .absolute()
        .bottom(rem(16.0))
        .left_0()
        .right_0()
        .flex()
        .justify_center()
        .child(animated_overlay("anim-scroll-end", pill, reduced_motion))
        .into_any_element()
}

/// Floating top-right `Find in thread` bar matching `ThreadFindBar.tsx` (`Ctrl+F`).
fn thread_find_bar(
    shell: &AppShell,
    p: &Palette,
    cx: &mut Context<AppShell>,
) -> Option<AnyElement> {
    if !shell.transcript_view.find.open {
        return None;
    }
    let rm = shell.state.prefs.reduced_motion;
    let count_label = shell.transcript_view.find.count_label();
    let no_results = !shell.transcript_view.find.query.trim().is_empty()
        && shell.transcript_view.find.matched_indices.is_empty();
    let nav_disabled = shell.transcript_view.find.matched_indices.is_empty();

    let bar = popover_surface(p)
        .id("thread-find-bar")
        .occlude()
        .absolute()
        .top(rem(12.0))
        .right(rem(12.0))
        .w(Layout::DETAILS_PANEL_WIDTH)
        .px(rem(8.0))
        .py(rem(4.0))
        .flex_row()
        .items_center()
        .gap(rem(4.0))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h(rem(26.0))
                .flex()
                .items_center()
                .text_size(TypeScale::XS)
                .child(shell.find_input.clone()),
        )
        .when(!count_label.is_empty(), |row| {
            row.child(
                div()
                    .flex_shrink_0()
                    .min_w(rem(32.0))
                    .font_family(crate::frontend::theme::FONT_MONO)
                    .text_size(TypeScale::XS2)
                    .text_color(rgba(if no_results {
                        p.error_foreground
                    } else {
                        p.muted_foreground
                    }))
                    .child(count_label),
            )
        })
        .child(
            icon_button(
                "find-prev",
                p,
                ButtonVariant::GhostMuted,
                ButtonSize::IconXs,
                Icon::ChevronUp,
                "Previous match",
                nav_disabled,
            )
            .on_click(cx.listener(|this, _, _, cx| this.step_thread_find(-1, cx))),
        )
        .child(
            icon_button(
                "find-next",
                p,
                ButtonVariant::GhostMuted,
                ButtonSize::IconXs,
                Icon::ChevronDown,
                "Next match",
                nav_disabled,
            )
            .on_click(cx.listener(|this, _, _, cx| this.step_thread_find(1, cx))),
        )
        .child(
            icon_button(
                "find-close",
                p,
                ButtonVariant::GhostMuted,
                ButtonSize::IconXs,
                Icon::X,
                "Close find bar",
                false,
            )
            .on_click(cx.listener(|this, _, _, cx| this.close_thread_find(cx))),
        );

    Some(animated_overlay("anim-thread-find", bar, rm))
}
