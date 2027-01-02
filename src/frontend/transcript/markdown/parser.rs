//! Bounded GPUI-free Markdown parser and 32-entry LRU parse cache.

use std::{cell::RefCell, collections::VecDeque, rc::Rc};

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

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

type CacheEntry = (String, usize, u64, Rc<[Block]>);

fn text_hash(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

#[derive(Default)]
pub(crate) struct MarkdownCache(RefCell<VecDeque<CacheEntry>>);

impl MarkdownCache {
    pub(crate) fn parse_cached(&self, key: &str, text: &str, _streaming: bool) -> Rc<[Block]> {
        let len = text.len();
        let hash = text_hash(text);
        let mut entries = self.0.borrow_mut();
        if let Some(pos) = entries.iter().position(|(k, _, _, _)| k == key) {
            let existing = &entries[pos];
            if existing.1 == len && existing.2 == hash {
                let item = entries.remove(pos).unwrap();
                let blocks = item.3.clone();
                entries.push_back(item);
                return blocks;
            }
            // Replace existing slot in-place when content updates (e.g. streaming).
            entries.remove(pos);
        }
        let blocks: Rc<[Block]> = Rc::from(parse_markdown(text));
        if entries.len() >= CACHE_CAPACITY {
            entries.pop_front();
        }
        entries.push_back((key.to_owned(), len, hash, blocks.clone()));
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

pub(super) fn serialize_table_markdown(rows: &[TableRow]) -> String {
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

    #[test]
    fn serialize_table_markdown_formats_header_separator_and_rows() {
        let rows = vec![
            TableRow {
                header: true,
                cells: vec![
                    vec![Span {
                        text: "Col A".into(),
                        strong: false,
                        emphasis: false,
                        code: false,
                        link: false,
                    }],
                    vec![Span {
                        text: "Col B".into(),
                        strong: false,
                        emphasis: false,
                        code: false,
                        link: false,
                    }],
                ],
            },
            TableRow {
                header: false,
                cells: vec![
                    vec![Span {
                        text: "1".into(),
                        strong: false,
                        emphasis: false,
                        code: false,
                        link: false,
                    }],
                    vec![Span {
                        text: "2".into(),
                        strong: false,
                        emphasis: false,
                        code: false,
                        link: false,
                    }],
                ],
            },
        ];
        assert_eq!(
            serialize_table_markdown(&rows),
            "| Col A | Col B |\n| --- | --- |\n| 1 | 2 |\n"
        );
    }
}
