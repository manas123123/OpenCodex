//! Bounded message Markdown presentation. Parsing is cached per message in UI state.

use crate::ui::design::ui_size;

use gpui::{Div, FontStyle, FontWeight, HighlightStyle, StyledText, div, prelude::*, rgb};
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use std::{borrow::Cow, cell::RefCell, collections::VecDeque, rc::Rc, sync::Arc};

use crate::ui::design::Colors;

pub(super) const MAX_PREVIEW_BYTES: usize = 64 * 1024;

fn preview(text: &str, is_user: bool) -> Cow<'_, str> {
    let bounded = &text[..text.floor_char_boundary(MAX_PREVIEW_BYTES)];
    if is_user && bounded.len() == text.len() {
        let payload = text
            .trim()
            .strip_prefix("<send_user_message_question_reply>")
            .and_then(|value| value.strip_suffix("</send_user_message_question_reply>"));
        if let Some(payload) = payload
            && let Ok(replies) = serde_json::from_str::<Vec<serde_json::Value>>(payload.trim())
            && !replies.is_empty()
            && let Some(answers) = replies
                .iter()
                .map(|reply| reply["answer"].as_str())
                .collect::<Option<Vec<_>>>()
        {
            return Cow::Owned(answers.join("\n\n"));
        }
    }
    Cow::Borrowed(bounded)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum BlockKind {
    Paragraph,
    Heading(u8),
    ListItem(String),
    Quote,
    Code(String),
    Diagram,
    Table(Vec<TableRow>),
    Rule,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Span {
    text: String,
    strong: bool,
    emphasis: bool,
    code: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct TableRow {
    header: bool,
    cells: Vec<Vec<Span>>,
}

#[derive(Clone, Debug)]
pub(super) struct Block {
    pub kind: BlockKind,
    spans: Vec<Span>,
}

pub(super) fn literal(text: &str) -> Block {
    let mut spans = Vec::new();
    add_text(&mut spans, text, false, false, false);
    Block {
        kind: BlockKind::Code(String::new()),
        spans,
    }
}

/// Keeps formatted history bounded even when the user loads many pages.
#[derive(Default)]
pub(super) struct Cache(RefCell<VecDeque<(usize, Rc<[Block]>)>>);

impl Cache {
    pub fn get(&self, index: usize, text: &str, is_user: bool, streaming: bool) -> Rc<[Block]> {
        const CAPACITY: usize = 24;
        if streaming {
            return Rc::from(parse_streaming(&preview(text, is_user)));
        }
        let mut entries = self.0.borrow_mut();
        if let Some(position) = entries.iter().position(|(key, _)| *key == index) {
            let entry = entries.remove(position).unwrap();
            let blocks = entry.1.clone();
            entries.push_back(entry);
            return blocks;
        }
        let blocks: Rc<[Block]> = Rc::from(parse(&preview(text, is_user)));
        if entries.len() == CAPACITY {
            entries.pop_front();
        }
        entries.push_back((index, blocks.clone()));
        blocks
    }

    pub fn invalidate(&self, index: usize) {
        self.0.borrow_mut().retain(|(key, _)| *key != index);
    }

    pub fn clear(&self) {
        self.0.borrow_mut().clear();
    }
}

fn add_text(spans: &mut Vec<Span>, text: &str, strong: bool, emphasis: bool, code: bool) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = spans
        .last_mut()
        .filter(|span| span.strong == strong && span.emphasis == emphasis && span.code == code)
    {
        last.text.push_str(text);
    } else {
        spans.push(Span {
            text: text.into(),
            strong,
            emphasis,
            code,
        });
    }
}

fn flush(blocks: &mut Vec<Block>, current: &mut Option<Block>, diagrams: bool) {
    if let Some(mut block) = current
        .take()
        .filter(|block| !block.spans.is_empty() || matches!(block.kind, BlockKind::Code(_)))
    {
        if diagrams
            && matches!(&block.kind, BlockKind::Code(language) if language.eq_ignore_ascii_case("mermaid"))
        {
            let length: usize = block.spans.iter().map(|span| span.text.len()).sum();
            if length <= super::diagram::MAX_SOURCE_BYTES {
                block.kind = BlockKind::Diagram;
            }
        }
        blocks.push(block);
    }
}

pub(super) fn parse(source: &str) -> Vec<Block> {
    parse_blocks(source, true)
}

pub(super) fn parse_streaming(source: &str) -> Vec<Block> {
    parse_blocks(source, false)
}

fn parse_blocks(source: &str, diagrams: bool) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut current: Option<Block> = None;
    let mut strong = 0_u8;
    let mut emphasis = 0_u8;
    let mut lists: Vec<Option<u64>> = Vec::new();
    let mut marker: Option<String> = None;
    let mut quote_depth = 0_usize;
    let mut table: Option<Vec<TableRow>> = None;
    let mut header = false;
    let mut cell: Option<Vec<Span>> = None;
    let mut options = Options::empty();
    options
        .insert(Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS | Options::ENABLE_STRIKETHROUGH);
    for event in Parser::new_ext(source, options) {
        match event {
            Event::Start(Tag::Table(_)) => {
                flush(&mut blocks, &mut current, diagrams);
                table = Some(Vec::new());
            }
            Event::End(TagEnd::Table) => {
                if let Some(rows) = table.take() {
                    blocks.push(Block {
                        kind: BlockKind::Table(rows),
                        spans: Vec::new(),
                    });
                }
            }
            Event::Start(Tag::TableHead) => {
                header = true;
                if let Some(rows) = table.as_mut() {
                    rows.push(TableRow {
                        header: true,
                        cells: Vec::new(),
                    });
                }
            }
            Event::End(TagEnd::TableHead) => header = false,
            Event::Start(Tag::TableRow) => {
                if let Some(rows) = table.as_mut() {
                    rows.push(TableRow {
                        header,
                        cells: Vec::new(),
                    });
                }
            }
            Event::Start(Tag::TableCell) => cell = Some(Vec::new()),
            Event::End(TagEnd::TableCell) => {
                if let (Some(rows), Some(spans)) = (table.as_mut(), cell.take())
                    && let Some(row) = rows.last_mut()
                {
                    row.cells.push(spans);
                }
            }
            Event::Start(Tag::List(start)) => lists.push(start),
            Event::End(TagEnd::List(_)) => {
                lists.pop();
            }
            Event::Start(Tag::Item) => {
                marker = Some(match lists.last_mut() {
                    Some(Some(number)) => {
                        let value = *number;
                        *number += 1;
                        format!("{value}.")
                    }
                    _ => "•".into(),
                });
            }
            Event::End(TagEnd::Item) => flush(&mut blocks, &mut current, diagrams),
            Event::Start(Tag::BlockQuote(_)) => quote_depth += 1,
            Event::End(TagEnd::BlockQuote(_)) => {
                quote_depth = quote_depth.saturating_sub(1);
            }
            Event::Start(Tag::Paragraph) => {
                flush(&mut blocks, &mut current, diagrams);
                let kind = if let Some(marker) = marker.take() {
                    BlockKind::ListItem(marker)
                } else if quote_depth > 0 {
                    BlockKind::Quote
                } else {
                    BlockKind::Paragraph
                };
                current = Some(Block {
                    kind,
                    spans: Vec::new(),
                });
            }
            Event::End(TagEnd::Paragraph) => flush(&mut blocks, &mut current, diagrams),
            Event::Start(Tag::Heading { level, .. }) => {
                flush(&mut blocks, &mut current, diagrams);
                current = Some(Block {
                    kind: BlockKind::Heading(level as u8),
                    spans: Vec::new(),
                });
            }
            Event::End(TagEnd::Heading(_)) => flush(&mut blocks, &mut current, diagrams),
            Event::Start(Tag::CodeBlock(kind)) => {
                flush(&mut blocks, &mut current, diagrams);
                let language = match kind {
                    CodeBlockKind::Fenced(lang) => {
                        lang.split_whitespace().next().unwrap_or("").to_owned()
                    }
                    CodeBlockKind::Indented => String::new(),
                };
                current = Some(Block {
                    kind: BlockKind::Code(language),
                    spans: Vec::new(),
                });
            }
            Event::End(TagEnd::CodeBlock) => flush(&mut blocks, &mut current, diagrams),
            Event::Start(Tag::Strong) => strong = strong.saturating_add(1),
            Event::End(TagEnd::Strong) => strong = strong.saturating_sub(1),
            Event::Start(Tag::Emphasis) => emphasis = emphasis.saturating_add(1),
            Event::End(TagEnd::Emphasis) => emphasis = emphasis.saturating_sub(1),
            Event::Text(text) | Event::Html(text) | Event::InlineHtml(text) => {
                if let Some(spans) = cell.as_mut() {
                    add_text(spans, &text, strong > 0, emphasis > 0, false);
                } else {
                    let block = current.get_or_insert_with(|| Block {
                        kind: marker
                            .take()
                            .map(BlockKind::ListItem)
                            .unwrap_or(BlockKind::Paragraph),
                        spans: Vec::new(),
                    });
                    add_text(&mut block.spans, &text, strong > 0, emphasis > 0, false);
                }
            }
            Event::Code(text) => {
                if let Some(spans) = cell.as_mut() {
                    add_text(spans, &text, strong > 0, emphasis > 0, true);
                } else {
                    let block = current.get_or_insert_with(|| Block {
                        kind: marker
                            .take()
                            .map(BlockKind::ListItem)
                            .unwrap_or(BlockKind::Paragraph),
                        spans: Vec::new(),
                    });
                    add_text(&mut block.spans, &text, strong > 0, emphasis > 0, true);
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                if let Some(block) = current.as_mut() {
                    add_text(&mut block.spans, "\n", strong > 0, emphasis > 0, false);
                }
            }
            Event::Rule => {
                flush(&mut blocks, &mut current, diagrams);
                blocks.push(Block {
                    kind: BlockKind::Rule,
                    spans: Vec::new(),
                });
            }
            Event::TaskListMarker(done) => {
                if let Some(block) = current.as_mut() {
                    add_text(
                        &mut block.spans,
                        if done { "☑ " } else { "☐ " },
                        strong > 0,
                        emphasis > 0,
                        false,
                    );
                }
            }
            _ => {}
        }
    }
    flush(&mut blocks, &mut current, diagrams);
    blocks
}

fn inline(
    spans: &[Span],
    colors: Colors,
    selected: std::ops::Range<usize>,
) -> (String, Vec<(std::ops::Range<usize>, HighlightStyle)>) {
    let mut text = String::new();
    let mut highlights = Vec::new();
    for span in spans {
        let start = text.len();
        text.push_str(&span.text);
        let end = text.len();
        let low = selected.start.clamp(start, end);
        let high = selected.end.clamp(start, end);
        let (low, high) = if text.is_char_boundary(low) && text.is_char_boundary(high) {
            (low, high)
        } else {
            (start, start)
        };
        let style = HighlightStyle {
            font_weight: span.strong.then_some(FontWeight::SEMIBOLD),
            font_style: span.emphasis.then_some(FontStyle::Italic),
            background_color: span.code.then_some(rgb(colors.code).into()),
            ..Default::default()
        };
        for (range, chosen) in [(start..low, false), (low..high, true), (high..end, false)] {
            if !range.is_empty() && (chosen || span.strong || span.emphasis || span.code) {
                highlights.push((
                    range,
                    if chosen {
                        HighlightStyle {
                            background_color: Some(gpui::rgba(0x5386D780).into()),
                            ..style
                        }
                    } else {
                        style
                    },
                ));
            }
        }
    }
    (text, highlights)
}

pub(super) fn selected_text(
    blocks: &[Block],
    message: usize,
    selection: &super::selection::Selection,
) -> String {
    let mut part = 0;
    let mut output = String::new();
    let mut append = |spans: &[Span], separator: &str, marker: Option<&str>| {
        let range = selection.range((message, part));
        part += 1;
        if range.is_empty() {
            return;
        }
        let text: String = spans.iter().map(|span| span.text.as_str()).collect();
        let low = range.start.min(text.len());
        let high = range.end.min(text.len());
        if let Some(slice) = text.get(low..high).filter(|slice| !slice.is_empty()) {
            if !output.is_empty() {
                output.push_str(separator);
            }
            if low == 0
                && high == text.len()
                && let Some(marker) = marker
            {
                output.push_str(marker);
                output.push(' ');
            }
            output.push_str(slice);
        }
    };
    for block in blocks {
        match &block.kind {
            BlockKind::Diagram | BlockKind::Rule => {}
            BlockKind::Table(rows) => {
                for (row_index, row) in rows.iter().enumerate() {
                    for (column, cell) in row.cells.iter().enumerate() {
                        let separator = if column > 0 {
                            "\t"
                        } else if row_index == 0 {
                            "\n\n"
                        } else {
                            "\n"
                        };
                        append(cell, separator, None);
                    }
                }
            }
            BlockKind::ListItem(marker) => append(&block.spans, "\n", Some(marker)),
            _ => append(&block.spans, "\n\n", None),
        }
    }
    output
}

pub(super) fn render(
    blocks: &[Block],
    colors: Colors,
    message: usize,
    text_size: u8,
    selection: &super::selection::Selection,
    focus: &gpui::FocusHandle,
    view: gpui::WeakEntity<super::AppPreview>,
) -> Div {
    let font_size = f32::from(text_size);
    let mut part = 0;
    let mut selectable = |spans: &[Span]| {
        let key = (message, part);
        part += 1;
        let (text, highlights) = inline(spans, colors, selection.range(key));
        let text = gpui::SharedString::from(text);
        let styled = StyledText::new(text.clone()).with_highlights(highlights);
        selection
            .render(key, styled, focus)
            .id(("transcript-text", key.1))
            .role(gpui::Role::Label)
            .aria_value(text)
    };
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_3()
        .children(blocks.iter().enumerate().map(|(block_index, block)| {
            match &block.kind {
                BlockKind::Paragraph => div()
                    .w_full()
                    .min_w_0()
                    .text_size(ui_size(font_size))
                    .line_height(ui_size(font_size * 1.57))
                    .child(selectable(&block.spans))
                    .into_any_element(),
                BlockKind::Heading(level) => div()
                    .w_full()
                    .min_w_0()
                    .pt_2()
                    .text_size(ui_size(font_size + if *level <= 2 { 4. } else { 1. }))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(selectable(&block.spans))
                    .into_any_element(),
                BlockKind::ListItem(marker) => div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .gap_2()
                    .text_size(ui_size(font_size))
                    .line_height(ui_size(font_size * 1.57))
                    .child(div().w(ui_size(20.)).flex_shrink_0().child(marker.clone()))
                    .child(div().flex_1().min_w_0().child(selectable(&block.spans)))
                    .into_any_element(),
                BlockKind::Quote => div()
                    .w_full()
                    .min_w_0()
                    .pl_4()
                    .border_l_1()
                    .border_color(rgb(colors.border))
                    .text_size(ui_size(font_size))
                    .text_color(rgb(colors.secondary_text))
                    .child(selectable(&block.spans))
                    .into_any_element(),
                BlockKind::Table(rows) => {
                    let columns = rows.iter().map(|row| row.cells.len()).max().unwrap_or(0);
                    div()
                        .w_full()
                        .overflow_hidden()
                        .rounded_lg()
                        .border_1()
                        .border_color(rgb(colors.border))
                        .child(
                            div()
                                .min_w(ui_size((columns.min(12) * 100) as f32))
                                .children(rows.iter().map(|row| {
                                    div()
                                        .w_full()
                                        .flex()
                                        .border_b_1()
                                        .border_color(rgb(colors.border))
                                        .when(row.header, |view| view.bg(rgb(colors.raised)))
                                        .children(row.cells.iter().map(|cell| {
                                            div()
                                                .flex_1()
                                                .min_w(ui_size(100.))
                                                .px_3()
                                                .py_2()
                                                .border_r_1()
                                                .border_color(rgb(colors.border))
                                                .text_size(ui_size(font_size - 2.))
                                                .when(row.header, |view| {
                                                    view.font_weight(FontWeight::SEMIBOLD)
                                                })
                                                .child(selectable(cell))
                                        }))
                                })),
                        )
                        .into_any_element()
                }
                BlockKind::Diagram => {
                    let source: String =
                        block.spans.iter().map(|span| span.text.as_str()).collect();
                    super::diagram::inline(
                        gpui::SharedString::from(format!("mermaid-{message}-{block_index}")).into(),
                        Arc::from(source),
                        colors,
                        view.clone(),
                    )
                }
                BlockKind::Code(language) => div()
                    .w_full()
                    .min_w_0()
                    .rounded_lg()
                    .bg(rgb(colors.code))
                    .flex()
                    .flex_col()
                    .when(!language.is_empty(), |view| {
                        view.child(
                            div()
                                .px_4()
                                .py_2()
                                .border_b_1()
                                .border_color(rgb(colors.border))
                                .text_size(ui_size(10.))
                                .text_color(rgb(colors.secondary_text))
                                .child(language.clone()),
                        )
                    })
                    .child(
                        div()
                            .p_4()
                            .font_family("Geist Mono")
                            .text_size(ui_size(font_size - 2.))
                            .line_height(ui_size(font_size + 4.))
                            .child(selectable(&block.spans)),
                    )
                    .into_any_element(),
                BlockKind::Rule => div()
                    .w_full()
                    .h(ui_size(1.))
                    .bg(rgb(colors.border))
                    .into_any_element(),
            }
        }))
}

#[cfg(test)]
mod tests {
    #[test]
    fn long_previews_are_bounded_at_a_utf8_boundary() {
        let source = format!("a{} remaining", "é".repeat(MAX_PREVIEW_BYTES));
        let excerpt = preview(&source, false);
        assert!(excerpt.len() < MAX_PREVIEW_BYTES && source.starts_with(excerpt.as_ref()));
    }

    #[test]
    fn structured_replies_show_answers_without_changing_the_source() {
        let source = r#"<send_user_message_question_reply>[{"question":"Ready?","answer":"Yes"},{"answer":"Manually"}]</send_user_message_question_reply>"#;
        assert_eq!(preview(source, true), "Yes\n\nManually");
        assert_eq!(preview(source, false), source);
        let malformed =
            "<send_user_message_question_reply>bad JSON</send_user_message_question_reply>";
        assert_eq!(preview(malformed, true), malformed);
    }
    use super::*;
    #[test]
    fn parses_common_message_blocks_without_syntax_markers() {
        let blocks =
            parse("# Title\n\nA **bold** word.\n\n- First\n- Second\n\n```rust\nfn main() {}\n```");
        assert_eq!(blocks.len(), 5);
        assert_eq!(blocks[0].kind, BlockKind::Heading(1));
        assert!(
            blocks[1]
                .spans
                .iter()
                .any(|span| span.strong && span.text == "bold")
        );
        assert_eq!(blocks[2].kind, BlockKind::ListItem("•".into()));
        assert!(matches!(blocks[4].kind, BlockKind::Code(_)));
        assert_eq!(blocks[4].spans[0].text, "fn main() {}\n");
    }

    #[test]
    fn parses_table_header_and_cells_without_pipe_syntax() {
        let blocks = parse("| Name | Value |\n| --- | --- |\n| **RAM** | 86 MiB |\n");
        let BlockKind::Table(rows) = &blocks[0].kind else {
            panic!("expected table");
        };
        assert_eq!(rows.len(), 2);
        assert!(rows[0].header);
        assert_eq!(rows[0].cells[0][0].text, "Name");
        assert_eq!(rows[1].cells[0][0].text, "RAM");
        assert!(rows[1].cells[0][0].strong);
    }

    #[test]
    fn converts_supported_mermaid_fence_to_diagram() {
        let blocks = parse("```mermaid\nflowchart TB\nA[\"First\"]\nB[\"Second\"]\nA --> B\n```");
        assert!(matches!(blocks[0].kind, BlockKind::Diagram));
    }
}
