//! Bounded Markdown parsing and T3 Code-faithful GPUI rendering.
//!
//! Uses `pulldown-cmark = "=0.13.6"` (already in `Cargo.toml`) with a 64 KiB
//! formatted preview bound and a 32-entry LRU parse cache.
//!
//! References (`pingdotgg/t3code` commit `ac5b1a90c1f54f702863aa65dd91047645248774`):
//! - `apps/web/src/components/chat/MarkdownCodeBlock.tsx` (`MarkdownCodeBlockFrame`)
//! - `apps/web/src/components/chat/MarkdownTable.tsx`
//! - `apps/web/src/index.css` (markdown typography, inline code, tables)

use std::{cell::RefCell, collections::VecDeque, rc::Rc};

use gpui::{
    Context, Div, FontStyle, FontWeight, HighlightStyle, SharedString, StyledText, div, prelude::*,
    px, rgba,
};
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

use crate::frontend::{
    icons::Icon,
    motion::animated_swap,
    primitives::{ButtonSize, ButtonVariant, button, icon_button},
    shell::AppShell,
    theme::{FONT_MONO, Palette, Radius, TypeScale, rem, with_alpha},
};

use super::mermaid::inline_mermaid_card;

pub(crate) const MAX_MARKDOWN_BYTES: usize = 64 * 1024;
const CACHE_CAPACITY: usize = 32;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Span {
    pub text: String,
    pub strong: bool,
    pub emphasis: bool,
    pub code: bool,
    pub link: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct TableRow {
    pub header: bool,
    pub cells: Vec<Vec<Span>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Block {
    Paragraph(Vec<Span>),
    Heading { level: u8, spans: Vec<Span> },
    ListItem { marker: String, spans: Vec<Span> },
    Quote(Vec<Span>),
    Code { language: String, code: String },
    Mermaid { source: String },
    Table(Vec<TableRow>),
    Rule,
}

type CacheEntry = (String, usize, Rc<[Block]>);

#[derive(Default)]
pub(crate) struct MarkdownCache(RefCell<VecDeque<CacheEntry>>);

impl MarkdownCache {
    pub(crate) fn parse_cached(&self, key: &str, text: &str, streaming: bool) -> Rc<[Block]> {
        let len = text.len();
        if streaming {
            return Rc::from(parse_markdown(text));
        }
        let mut entries = self.0.borrow_mut();
        if let Some(pos) = entries
            .iter()
            .position(|(k, cached_len, _)| k == key && *cached_len == len)
        {
            let item = entries.remove(pos).unwrap();
            let blocks = item.2.clone();
            entries.push_back(item);
            return blocks;
        }
        let blocks: Rc<[Block]> = Rc::from(parse_markdown(text));
        if entries.len() >= CACHE_CAPACITY {
            entries.pop_front();
        }
        entries.push_back((key.to_owned(), len, blocks.clone()));
        blocks
    }
}

pub(crate) fn parse_markdown(raw: &str) -> Vec<Block> {
    let bounded = &raw[..raw.floor_char_boundary(MAX_MARKDOWN_BYTES)];
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_STRIKETHROUGH);

    let mut blocks = Vec::new();
    let mut spans: Vec<Span> = Vec::new();
    let mut strong = false;
    let mut emphasis = false;
    let mut link = false;
    let mut in_quote = false;
    let mut heading_level: Option<u8> = None;
    let mut list_stack: Vec<Option<u64>> = Vec::new();
    let mut active_list_marker: Option<String> = None;
    let mut code_lang: Option<String> = None;
    let mut code_buf = String::new();
    let mut in_table = false;
    let mut in_table_head = false;
    let mut table_rows: Vec<TableRow> = Vec::new();
    let mut current_row: Vec<Vec<Span>> = Vec::new();

    let flush_text = |blocks: &mut Vec<Block>,
                      spans: &mut Vec<Span>,
                      heading_level: &mut Option<u8>,
                      active_list_marker: &mut Option<String>,
                      in_quote: bool| {
        if spans.is_empty() {
            return;
        }
        let taken = std::mem::take(spans);
        if let Some(level) = heading_level.take() {
            blocks.push(Block::Heading {
                level,
                spans: taken,
            });
        } else if let Some(marker) = active_list_marker.take() {
            blocks.push(Block::ListItem {
                marker,
                spans: taken,
            });
        } else if in_quote {
            blocks.push(Block::Quote(taken));
        } else {
            blocks.push(Block::Paragraph(taken));
        }
    };

    for event in Parser::new_ext(bounded, opts) {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                flush_text(
                    &mut blocks,
                    &mut spans,
                    &mut heading_level,
                    &mut active_list_marker,
                    in_quote,
                );
                heading_level = Some(level as u8);
            }
            Event::End(TagEnd::Heading(_)) => {
                flush_text(
                    &mut blocks,
                    &mut spans,
                    &mut heading_level,
                    &mut active_list_marker,
                    in_quote,
                );
            }
            Event::Start(Tag::Paragraph) => {}
            Event::End(TagEnd::Paragraph) => {
                if !in_table {
                    flush_text(
                        &mut blocks,
                        &mut spans,
                        &mut heading_level,
                        &mut active_list_marker,
                        in_quote,
                    );
                }
            }
            Event::Start(Tag::BlockQuote(_)) => {
                flush_text(
                    &mut blocks,
                    &mut spans,
                    &mut heading_level,
                    &mut active_list_marker,
                    in_quote,
                );
                in_quote = true;
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                flush_text(
                    &mut blocks,
                    &mut spans,
                    &mut heading_level,
                    &mut active_list_marker,
                    in_quote,
                );
                in_quote = false;
            }
            Event::Start(Tag::List(start)) => {
                flush_text(
                    &mut blocks,
                    &mut spans,
                    &mut heading_level,
                    &mut active_list_marker,
                    in_quote,
                );
                list_stack.push(start);
            }
            Event::End(TagEnd::List(_)) => {
                list_stack.pop();
            }
            Event::Start(Tag::Item) => {
                let marker = match list_stack.last_mut() {
                    Some(Some(num)) => {
                        let m = format!("{num}.");
                        *num += 1;
                        m
                    }
                    _ => "•".into(),
                };
                active_list_marker = Some(marker);
            }
            Event::End(TagEnd::Item) => {
                flush_text(
                    &mut blocks,
                    &mut spans,
                    &mut heading_level,
                    &mut active_list_marker,
                    in_quote,
                );
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                flush_text(
                    &mut blocks,
                    &mut spans,
                    &mut heading_level,
                    &mut active_list_marker,
                    in_quote,
                );
                let lang = match kind {
                    CodeBlockKind::Fenced(info) => {
                        info.split_whitespace().next().unwrap_or("text").to_owned()
                    }
                    CodeBlockKind::Indented => "text".into(),
                };
                code_lang = Some(lang);
                code_buf.clear();
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some(lang) = code_lang.take() {
                    let trimmed = code_buf.trim_end_matches('\n').to_owned();
                    if lang.eq_ignore_ascii_case("mermaid") {
                        blocks.push(Block::Mermaid { source: trimmed });
                    } else {
                        blocks.push(Block::Code {
                            language: if lang.is_empty() { "text".into() } else { lang },
                            code: trimmed,
                        });
                    }
                }
                code_buf.clear();
            }
            Event::Start(Tag::Table(_)) => {
                flush_text(
                    &mut blocks,
                    &mut spans,
                    &mut heading_level,
                    &mut active_list_marker,
                    in_quote,
                );
                in_table = true;
                table_rows.clear();
            }
            Event::End(TagEnd::Table) => {
                in_table = false;
                if !table_rows.is_empty() {
                    blocks.push(Block::Table(std::mem::take(&mut table_rows)));
                }
            }
            Event::Start(Tag::TableHead) => {
                in_table_head = true;
                current_row.clear();
            }
            Event::End(TagEnd::TableHead) => {
                if !current_row.is_empty() {
                    table_rows.push(TableRow {
                        header: true,
                        cells: std::mem::take(&mut current_row),
                    });
                }
                in_table_head = false;
            }
            Event::Start(Tag::TableRow) => {
                current_row.clear();
            }
            Event::End(TagEnd::TableRow) => {
                if !current_row.is_empty() {
                    table_rows.push(TableRow {
                        header: in_table_head,
                        cells: std::mem::take(&mut current_row),
                    });
                }
            }
            Event::Start(Tag::TableCell) => {
                spans.clear();
            }
            Event::End(TagEnd::TableCell) => {
                current_row.push(std::mem::take(&mut spans));
            }
            Event::Start(Tag::Strong) => strong = true,
            Event::End(TagEnd::Strong) => strong = false,
            Event::Start(Tag::Emphasis) => emphasis = true,
            Event::End(TagEnd::Emphasis) => emphasis = false,
            Event::Start(Tag::Link { .. }) => link = true,
            Event::End(TagEnd::Link) => link = false,
            Event::Text(text) => {
                if code_lang.is_some() {
                    code_buf.push_str(&text);
                } else {
                    push_span(&mut spans, &text, strong, emphasis, false, link);
                }
            }
            Event::Code(code) => {
                push_span(&mut spans, &code, strong, emphasis, true, link);
            }
            Event::SoftBreak => {
                if code_lang.is_some() {
                    code_buf.push('\n');
                } else {
                    push_span(&mut spans, " ", strong, emphasis, false, link);
                }
            }
            Event::HardBreak => {
                if code_lang.is_some() {
                    code_buf.push('\n');
                } else {
                    push_span(&mut spans, "\n", strong, emphasis, false, link);
                }
            }
            Event::Rule => {
                flush_text(
                    &mut blocks,
                    &mut spans,
                    &mut heading_level,
                    &mut active_list_marker,
                    in_quote,
                );
                blocks.push(Block::Rule);
            }
            _ => {}
        }
    }

    flush_text(
        &mut blocks,
        &mut spans,
        &mut heading_level,
        &mut active_list_marker,
        in_quote,
    );
    blocks
}

fn push_span(
    spans: &mut Vec<Span>,
    text: &str,
    strong: bool,
    emphasis: bool,
    code: bool,
    link: bool,
) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = spans.last_mut().filter(|s| {
        s.strong == strong && s.emphasis == emphasis && s.code == code && s.link == link
    }) {
        last.text.push_str(text);
    } else {
        spans.push(Span {
            text: text.to_owned(),
            strong,
            emphasis,
            code,
            link,
        });
    }
}

fn render_spans(spans: &[Span], p: &Palette) -> StyledText {
    let mut full = String::new();
    let mut highlights = Vec::new();
    for span in spans {
        let start = full.len();
        full.push_str(&span.text);
        let end = full.len();
        let mut style = HighlightStyle::default();
        let mut any = false;
        if span.strong {
            style.font_weight = Some(FontWeight::SEMIBOLD);
            any = true;
        }
        if span.emphasis {
            style.font_style = Some(FontStyle::Italic);
            any = true;
        }
        if span.link {
            style.color = Some(rgba(p.primary).into());
            style.underline = Some(gpui::UnderlineStyle {
                thickness: px(1.0),
                color: Some(rgba(with_alpha(p.primary, 0x99)).into()),
                wavy: false,
            });
            any = true;
        }
        if span.code {
            style.background_color = Some(rgba(with_alpha(p.foreground, 0x14)).into());
            style.color = Some(rgba(p.foreground).into());
            any = true;
        }
        if any {
            highlights.push((start..end, style));
        }
    }
    StyledText::new(full).with_highlights(highlights)
}

/// Lightweight deterministic syntax highlighter for common languages (Rust, TS/JS,
/// JSON, Shell, TOML) with zero external grammar crate weight.
fn highlight_code_text(code: &str, language: &str, p: &Palette) -> StyledText {
    let comment_color: gpui::Hsla = rgba(p.muted_foreground).into();
    let string_color: gpui::Hsla = rgba(p.success_foreground).into();
    let keyword_color: gpui::Hsla = rgba(p.info_foreground).into();
    let number_color: gpui::Hsla = rgba(p.warning_foreground).into();

    let keywords: &[&str] = match language.to_ascii_lowercase().as_str() {
        "rust" | "rs" => &[
            "fn", "let", "mut", "pub", "struct", "enum", "impl", "trait", "match", "if", "else",
            "for", "while", "return", "use", "mod", "const", "async", "await", "where", "self",
            "Self", "true", "false", "Some", "None", "Ok", "Err",
        ],
        "ts" | "tsx" | "js" | "jsx" | "typescript" | "javascript" => &[
            "function",
            "const",
            "let",
            "var",
            "return",
            "export",
            "import",
            "from",
            "type",
            "interface",
            "async",
            "await",
            "if",
            "else",
            "true",
            "false",
            "null",
            "undefined",
        ],
        "sh" | "bash" | "powershell" | "ps1" | "shell" => &[
            "cargo", "git", "codex", "if", "then", "fi", "for", "do", "done", "export", "set",
        ],
        _ => &[],
    };

    let mut highlights = Vec::new();
    let bytes = code.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        // Line comments (`//` or `#` for shell/toml/python).
        let is_hash_comment = bytes[i] == b'#'
            && matches!(
                language.to_ascii_lowercase().as_str(),
                "sh" | "bash" | "shell" | "toml" | "py" | "python" | "powershell" | "ps1"
            );
        if (bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'/')) || is_hash_comment {
            let start = i;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            highlights.push((
                start..i,
                HighlightStyle {
                    color: Some(comment_color),
                    ..Default::default()
                },
            ));
            continue;
        }
        // Quoted strings.
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            let quote = bytes[i];
            let start = i;
            i += 1;
            while i < bytes.len() && bytes[i] != quote && bytes[i] != b'\n' {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 2;
                } else {
                    i += 1;
                }
            }
            if i < bytes.len() && bytes[i] == quote {
                i += 1;
            }
            highlights.push((
                start..i,
                HighlightStyle {
                    color: Some(string_color),
                    ..Default::default()
                },
            ));
            continue;
        }
        // Identifiers / keywords.
        if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &code[start..i];
            if keywords.contains(&word) {
                highlights.push((
                    start..i,
                    HighlightStyle {
                        color: Some(keyword_color),
                        font_weight: Some(FontWeight::MEDIUM),
                        ..Default::default()
                    },
                ));
            }
            continue;
        }
        // Numbers.
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.' || bytes[i] == b'_')
            {
                i += 1;
            }
            highlights.push((
                start..i,
                HighlightStyle {
                    color: Some(number_color),
                    ..Default::default()
                },
            ));
            continue;
        }
        i += 1;
    }

    StyledText::new(code.to_owned()).with_highlights(highlights)
}

fn serialize_table_markdown(rows: &[TableRow]) -> String {
    let mut out = String::new();
    for (idx, row) in rows.iter().enumerate() {
        out.push('|');
        for cell in &row.cells {
            out.push(' ');
            for s in cell {
                out.push_str(&s.text);
            }
            out.push_str(" |");
        }
        out.push('\n');
        if idx == 0 && row.header {
            out.push('|');
            for _ in &row.cells {
                out.push_str(" --- |");
            }
            out.push('\n');
        }
    }
    out
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parser_handles_headings_lists_tables_code_and_mermaid() {
        let md = "\
## Heading

Paragraph with **bold** and `inline`.

- Item one
- Item two

| Col A | Col B |
| --- | --- |
| 1 | 2 |

```rust
fn demo() {}
```

```mermaid
flowchart LR
  A --> B
```";
        let blocks = parse_markdown(md);
        assert!(matches!(blocks[0], Block::Heading { level: 2, .. }));
        assert!(matches!(blocks[1], Block::Paragraph(_)));
        assert!(matches!(blocks[2], Block::ListItem { .. }));
        assert!(matches!(blocks[3], Block::ListItem { .. }));
        assert!(matches!(blocks[4], Block::Table(ref r) if r.len() == 2));
        assert!(matches!(blocks[5], Block::Code { ref language, .. } if language == "rust"));
        assert!(matches!(blocks[6], Block::Mermaid { .. }));
    }

    #[test]
    fn parser_bounds_oversized_input_at_utf8_boundary() {
        let huge = "日本語".repeat(MAX_MARKDOWN_BYTES);
        let blocks = parse_markdown(&huge);
        assert_eq!(blocks.len(), 1);
        if let Block::Paragraph(spans) = &blocks[0] {
            assert!(spans[0].text.len() <= MAX_MARKDOWN_BYTES);
        } else {
            panic!("expected bounded paragraph");
        }
    }
}
