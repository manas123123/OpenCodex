//! Bounded Markdown parsing and T3 Code-faithful GPUI rendering.
//!
//! Uses `pulldown-cmark = "=0.13.6"` (already in `Cargo.toml`) with a 64 KiB
//! formatted preview bound and a 32-entry LRU parse cache.
//!
//! References (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/chat/MarkdownCodeBlock.tsx` (`MarkdownCodeBlockFrame`)
//! - `apps/web/src/components/chat/MarkdownTable.tsx`
//! - `apps/web/src/index.css` (markdown typography, inline code, tables)

mod highlight;
mod parser;

pub(crate) use parser::MarkdownCache;

use gpui::{Context, Div, SharedString, div, prelude::*, px, rgba};

use crate::frontend::{
    icons::Icon,
    motion::animated_swap,
    primitives::{ButtonSize, ButtonVariant, button, icon_button},
    shell::AppShell,
    theme::{FONT_MONO, Palette, Radius, TypeScale, rem, with_alpha},
};

use super::mermaid::inline_mermaid_card;
use highlight::{highlight_code_text, render_spans};
use parser::{Block, serialize_table_markdown};

/// Renders parsed Markdown blocks using T3 Code's prose, code block, table, and
/// Mermaid styling.
pub(crate) fn render_markdown(
    message_id: &str,
    blocks: &[Block],
    p: &Palette,
    shell: &AppShell,
    cx: &mut Context<AppShell>,
) -> Div {
    let mut root = div()
        .flex()
        .flex_col()
        .gap(rem(8.0))
        .w_full()
        .min_w_0()
        .text_size(TypeScale::SM)
        .line_height(rem(22.0))
        .text_color(rgba(p.foreground));

    for (idx, block) in blocks.iter().enumerate() {
        let block_id = format!("{message_id}:b{idx}");
        match block {
            Block::Paragraph(spans) => {
                root = root.child(div().min_w_0().child(render_spans(spans, p)));
            }
            Block::Heading { level, spans } => {
                let size = match level {
                    1 => TypeScale::XL,
                    2 => TypeScale::LG,
                    3 => TypeScale::BASE,
                    _ => TypeScale::SM,
                };
                root = root.child(
                    div()
                        .mt(rem(4.0))
                        .text_size(size)
                        .font_weight(TypeScale::WEIGHT_SEMIBOLD)
                        .text_color(rgba(p.foreground))
                        .child(render_spans(spans, p)),
                );
            }
            Block::ListItem { marker, spans } => {
                root = root.child(
                    div()
                        .flex()
                        .items_start()
                        .gap(rem(8.0))
                        .pl(rem(4.0))
                        .min_w_0()
                        .child(
                            div()
                                .flex_shrink_0()
                                .min_w(rem(14.0))
                                .text_color(rgba(p.muted_foreground))
                                .child(marker.clone()),
                        )
                        .child(div().flex_1().min_w_0().child(render_spans(spans, p))),
                );
            }
            Block::Quote(spans) => {
                root = root.child(
                    div()
                        .pl(rem(12.0))
                        .py(rem(2.0))
                        .border_l_2()
                        .border_color(rgba(p.border))
                        .text_color(rgba(p.muted_foreground))
                        .child(render_spans(spans, p)),
                );
            }
            Block::Rule => {
                root = root.child(div().my(rem(4.0)).h(px(1.0)).w_full().bg(rgba(p.border)));
            }
            Block::Mermaid { source } => {
                let show_source = shell.transcript_view.is_mermaid_source(&block_id);
                let copied = shell.transcript_view.copied_id.as_deref() == Some(block_id.as_str());
                root = root.child(inline_mermaid_card(
                    block_id,
                    source,
                    show_source,
                    copied,
                    p,
                    shell.state.prefs.reduced_motion,
                    cx,
                ));
            }
            Block::Code { language, code } => {
                let wrapped = shell.transcript_view.is_code_wrapped(&block_id);
                let copied = shell.transcript_view.copied_id.as_deref() == Some(block_id.as_str());
                let id_wrap = block_id.clone();
                let id_copy = block_id.clone();
                let code_copy = code.clone();

                let frame_bg = if p.is_dark {
                    p.input_surface
                } else {
                    p.secondary
                };
                let frame_border = if p.is_dark {
                    0x0000_0000
                } else {
                    with_alpha(p.border, 0xB3)
                };

                // T3 Code `MarkdownCodeBlockFrame`: rounded-lg border bg-secondary dark:border-transparent dark:bg-input/32.
                root = root.child(
                    div()
                        .my(rem(4.0))
                        .w_full()
                        .overflow_hidden()
                        .rounded(Radius::LG)
                        .border_1()
                        .border_color(rgba(frame_border))
                        .bg(rgba(frame_bg))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(rem(8.0))
                                .pt(rem(6.0))
                                .pr(rem(6.0))
                                .pb(rem(2.0))
                                .pl(rem(12.0))
                                .child(
                                    div()
                                        .font_family(FONT_MONO)
                                        .text_size(TypeScale::XS2)
                                        .text_color(rgba(p.muted_foreground))
                                        .child(language.clone()),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(2.0))
                                        .child(animated_swap(
                                            SharedString::from(format!(
                                                "code-wrap-sw:{block_id}:{wrapped}"
                                            )),
                                            button(
                                                SharedString::from(format!("code-wrap:{block_id}")),
                                                p,
                                                ButtonVariant::GhostMuted,
                                                ButtonSize::Micro,
                                                Some(if wrapped { "Wrap" } else { "No wrap" }),
                                                None,
                                                false,
                                            )
                                            .on_click(
                                                cx.listener(move |this, _, _, cx| {
                                                    this.transcript_view.toggle_code_wrap(&id_wrap);
                                                    cx.notify();
                                                }),
                                            ),
                                            shell.state.prefs.reduced_motion,
                                        ))
                                        .child(animated_swap(
                                            SharedString::from(format!(
                                                "code-copy-sw:{block_id}:{copied}"
                                            )),
                                            icon_button(
                                                SharedString::from(format!("code-copy:{block_id}")),
                                                p,
                                                ButtonVariant::GhostMuted,
                                                ButtonSize::IconXs,
                                                if copied { Icon::Check } else { Icon::Copy },
                                                "Copy code",
                                                false,
                                            )
                                            .on_click(
                                                cx.listener(move |this, _, _, cx| {
                                                    this.copy_text_with_feedback(
                                                        id_copy.clone(),
                                                        code_copy.clone(),
                                                        cx,
                                                    );
                                                }),
                                            ),
                                            shell.state.prefs.reduced_motion,
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("code-scroll:{block_id}")))
                                .when(!wrapped, |d| d.overflow_x_scroll().whitespace_nowrap())
                                .px(rem(12.0))
                                .pt(rem(6.0))
                                .pb(rem(10.0))
                                .font_family(FONT_MONO)
                                .text_size(TypeScale::XS)
                                .line_height(rem(18.0))
                                .text_color(rgba(p.code_foreground))
                                .child(highlight_code_text(code, language, p)),
                        ),
                );
            }
            Block::Table(rows) => {
                let copied = shell.transcript_view.copied_id.as_deref() == Some(block_id.as_str());
                let id_copy = block_id.clone();
                let md_copy = serialize_table_markdown(rows);

                let table_card = div()
                    .w_full()
                    .overflow_hidden()
                    .rounded(Radius::LG)
                    .border_1()
                    .border_color(rgba(p.border))
                    .flex()
                    .flex_col()
                    .children(rows.iter().enumerate().map(|(r_idx, row)| {
                        div()
                            .flex()
                            .w_full()
                            .when(r_idx > 0, |r| r.border_t_1().border_color(rgba(p.border)))
                            .when(row.header, |r| {
                                r.bg(rgba(p.muted)).font_weight(TypeScale::WEIGHT_MEDIUM)
                            })
                            .children(row.cells.iter().enumerate().map(|(c_idx, cell)| {
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .px(rem(10.0))
                                    .py(rem(6.0))
                                    .text_size(TypeScale::XS)
                                    .when(c_idx > 0, |c| {
                                        c.border_l_1().border_color(rgba(p.border))
                                    })
                                    .child(render_spans(cell, p))
                            }))
                    }));

                // T3 Code `MarkdownTable.tsx`: table + right-aligned compact copy trigger underneath.
                root = root.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(rem(4.0))
                        .child(table_card)
                        .child(
                            div().flex().justify_end().child(
                                icon_button(
                                    SharedString::from(format!("table-copy:{block_id}")),
                                    p,
                                    ButtonVariant::GhostMuted,
                                    ButtonSize::IconXs,
                                    if copied { Icon::Check } else { Icon::Copy },
                                    "Copy table as Markdown",
                                    false,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.copy_text_with_feedback(
                                            id_copy.clone(),
                                            md_copy.clone(),
                                            cx,
                                        );
                                    },
                                )),
                            ),
                        ),
                );
            }
        }
    }

    root
}
