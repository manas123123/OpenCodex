//! Inline span styling and deterministic lightweight syntax highlighting.

use gpui::{FontStyle, FontWeight, HighlightStyle, StyledText, px, rgba};

use crate::frontend::theme::{Palette, with_alpha};

use super::parser::Span;

pub(super) fn render_spans(spans: &[Span], p: &Palette) -> StyledText {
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
pub(super) fn highlight_code_text(code: &str, language: &str, p: &Palette) -> StyledText {
    let comment_color: gpui::Hsla = rgba(p.muted_foreground).into();
    let string_color: gpui::Hsla = rgba(p.success_foreground).into();
    let keyword_color: gpui::Hsla = rgba(p.info_foreground).into();
    let number_color: gpui::Hsla = rgba(p.warning_foreground).into();

    let lang_lower = language.to_ascii_lowercase();
    let is_rust = matches!(lang_lower.as_str(), "rust" | "rs");
    let is_hash_comment_lang = matches!(
        lang_lower.as_str(),
        "sh" | "bash" | "shell" | "toml" | "py" | "python" | "powershell" | "ps1"
    );
    let keywords: &[&str] = match lang_lower.as_str() {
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
        let is_hash_comment = bytes[i] == b'#' && is_hash_comment_lang;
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
        // Rust lifetimes (`'a`, `'static`) vs char literals (`'x'`, `'\n'`).
        if is_rust && bytes[i] == b'\'' {
            let next1 = bytes.get(i + 1).copied();
            let next2 = bytes.get(i + 2).copied();
            if let Some(c1) = next1
                && (c1.is_ascii_alphabetic() || c1 == b'_')
                && next2 != Some(b'\'')
            {
                let start = i;
                i += 1;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                highlights.push((
                    start..i,
                    HighlightStyle {
                        color: Some(keyword_color),
                        ..Default::default()
                    },
                ));
                continue;
            }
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
