//! User message bubble, assistant prose row, and system divider row.
//!
//! References (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/chat/TimelineUserMessageRow.tsx` (`max-w-[80%] rounded-2xl bg-message`)
//! - `apps/web/src/components/chat/TimelineAssistantRows.tsx` (`px-1 py-0.5`, status pill, copy)
//! - `apps/web/src/components/chat/TimelineSystemDivider.tsx`

use gpui::{Context, Div, SharedString, div, prelude::*, px, rgba};

use crate::frontend::{
    icons::{Icon, icon},
    motion::{animated_swap, step_in},
    primitives::{
        BadgeSize, BadgeVariant, ButtonSize, ButtonVariant, badge, icon_button, status_dot,
    },
    shell::AppShell,
    theme::{FONT_MONO, Palette, Radius, TypeScale, rem, with_alpha},
};

use super::{markdown::render_markdown, model::DividerTone};

/// Right-aligned user message bubble matching `TimelineUserMessageRow.tsx:550-581`.
pub(crate) fn user_message_row(
    id: &str,
    text: &str,
    timestamp: Option<&str>,
    attachments: &[String],
    shell: &AppShell,
    p: &Palette,
    cx: &mut Context<AppShell>,
) -> Div {
    let copied = shell.transcript_view.copied_id.as_deref() == Some(id);
    let copy_id = id.to_owned();
    let copy_text = text.to_owned();

    div()
        .flex()
        .flex_col()
        .items_end()
        .w_full()
        .py(rem(6.0))
        .gap(rem(4.0))
        .when(!attachments.is_empty(), |col| {
            col.child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_end()
                    .gap(rem(6.0))
                    .max_w(gpui::relative(0.8))
                    .children(attachments.iter().map(|name| {
                        badge(
                            p,
                            BadgeVariant::Outline,
                            BadgeSize::Control,
                            name.clone(),
                            Some(Icon::Image),
                        )
                    })),
            )
        })
        .child(
            div()
                .max_w(gpui::relative(0.8))
                .px(rem(14.0))
                .py(rem(10.0))
                .rounded(Radius::X2L)
                .bg(rgba(p.message_surface))
                .text_size(TypeScale::SM)
                .line_height(rem(21.0))
                .text_color(rgba(p.message_foreground))
                .child(text.to_owned()),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap(rem(6.0))
                .pr(rem(4.0))
                .when_some(timestamp, |row, ts| {
                    row.child(
                        div()
                            .text_size(TypeScale::XS2)
                            .text_color(rgba(p.muted_foreground))
                            .child(ts.to_owned()),
                    )
                })
                .child(animated_swap(
                    SharedString::from(format!("copy-user-ic:{id}:{copied}")),
                    icon_button(
                        SharedString::from(format!("copy-user:{id}")),
                        p,
                        ButtonVariant::GhostMuted,
                        ButtonSize::IconXs,
                        if copied { Icon::Check } else { Icon::Copy },
                        "Copy message",
                        false,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.copy_text_with_feedback(copy_id.clone(), copy_text.clone(), cx);
                    })),
                    shell.state.prefs.reduced_motion,
                )),
        )
}

pub(crate) struct AssistantRowProps<'a> {
    pub id: &'a str,
    pub text: &'a str,
    pub timestamp: Option<&'a str>,
    pub streaming: bool,
    pub interrupted: bool,
}

/// Full-width assistant Markdown row matching `TimelineAssistantRows.tsx:56-135`.
pub(crate) fn assistant_message_row(
    props: AssistantRowProps<'_>,
    shell: &AppShell,
    p: &Palette,
    cx: &mut Context<AppShell>,
) -> Div {
    let AssistantRowProps {
        id,
        text,
        timestamp,
        streaming,
        interrupted,
    } = props;
    let rm = shell.state.prefs.reduced_motion;
    let blocks = shell.markdown_cache.parse_cached(id, text, streaming);
    let copied = shell.transcript_view.copied_id.as_deref() == Some(id);
    let copy_id = id.to_owned();
    let copy_text = text.to_owned();

    let empty = !streaming && text.trim().is_empty();

    div()
        .flex()
        .flex_col()
        .w_full()
        .min_w_0()
        .px(rem(4.0))
        .py(rem(6.0))
        .gap(rem(6.0))
        .child(if empty {
            div()
                .text_size(TypeScale::SM)
                .text_color(rgba(p.muted_foreground))
                .child("(empty response)")
        } else {
            render_markdown(id, &blocks, p, shell, cx)
        })
        .when(streaming, |col| {
            col.child(step_in(
                SharedString::from(format!("asst-stream-in:{id}")),
                div()
                    .flex()
                    .items_center()
                    .gap(rem(6.0))
                    .text_size(TypeScale::XS)
                    .text_color(rgba(p.muted_foreground))
                    .child(status_dot(
                        SharedString::from(format!("stream-dot:{id}")),
                        p.primary,
                        7.0,
                        true,
                        shell.effective_reduced_motion(),
                    ))
                    .child("Streaming response…"),
                3.0,
                rm,
            ))
        })
        .when(!streaming, |col| {
            col.child(step_in(
                SharedString::from(format!("asst-done-in:{id}")),
                div()
                    .flex()
                    .items_center()
                    .gap(rem(8.0))
                    .child(animated_swap(
                        SharedString::from(format!("copy-asst-ic:{id}:{copied}")),
                        icon_button(
                            SharedString::from(format!("copy-asst:{id}")),
                            p,
                            ButtonVariant::GhostMuted,
                            ButtonSize::IconXs,
                            if copied { Icon::Check } else { Icon::Copy },
                            "Copy response",
                            false,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.copy_text_with_feedback(copy_id.clone(), copy_text.clone(), cx);
                        })),
                        rm,
                    ))
                    .when(interrupted, |row| {
                        row.child(
                            div()
                                .px(rem(6.0))
                                .py(px(1.0))
                                .rounded(Radius::FULL)
                                .border_1()
                                .border_color(rgba(with_alpha(p.border, 0xB3)))
                                .font_family(FONT_MONO)
                                .text_size(TypeScale::XS3)
                                .text_color(rgba(p.muted_foreground))
                                .child("interrupted"),
                        )
                    })
                    .when_some(timestamp, |row, ts| {
                        row.child(
                            div()
                                .text_size(TypeScale::XS2)
                                .text_color(rgba(p.muted_foreground))
                                .child(ts.to_owned()),
                        )
                    }),
                3.0,
                rm,
            ))
        })
}

/// Quiet timeline divider aligned with WorkLog rows (`TimelineSystemDivider.tsx`).
pub(crate) fn system_divider_row(
    label: &str,
    detail: Option<&str>,
    tone: DividerTone,
    p: &Palette,
) -> Div {
    let danger = tone == DividerTone::Danger;
    let icon_color = if danger { p.error } else { p.muted_foreground };
    let text_color = if danger {
        p.error_foreground
    } else {
        p.muted_foreground
    };

    div()
        .flex()
        .items_center()
        .gap(rem(6.0))
        .min_h(rem(26.0))
        .px(rem(4.0))
        .py(rem(4.0))
        .text_size(TypeScale::SM)
        .text_color(rgba(text_color))
        .child(
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .size(rem(20.0))
                .child(icon(
                    if danger {
                        Icon::CircleAlert
                    } else {
                        Icon::Info
                    },
                    rem(14.0),
                    icon_color,
                )),
        )
        .child(div().flex_shrink_0().child(label.to_owned()))
        .when_some(detail, |row, text| {
            row.child(
                div()
                    .min_w_0()
                    .truncate()
                    .opacity(0.75)
                    .child(text.to_owned()),
            )
        })
}
