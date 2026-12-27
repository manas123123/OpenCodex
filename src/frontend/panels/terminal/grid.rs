//! `vt100`-backed terminal screen buffer, scrollback, alternate screen, and GPUI renderer.

use std::num::NonZeroU16;

use gpui::{FontStyle, FontWeight, HighlightStyle, Hsla, StyledText, UnderlineStyle, px, rgba};

use crate::frontend::theme::{Palette, with_alpha};

const SCROLLBACK_LIMIT: usize = 2000;

fn nz(v: u16) -> NonZeroU16 {
    NonZeroU16::new(v.max(1)).expect("max(1) is non-zero")
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TermSelection {
    pub anchor: (u16, u16),
    pub head: (u16, u16),
}

impl TermSelection {
    fn normalized(self) -> ((u16, u16), (u16, u16)) {
        if self.anchor <= self.head {
            (self.anchor, self.head)
        } else {
            (self.head, self.anchor)
        }
    }

    fn contains(self, row: u16, col: u16) -> bool {
        let ((sr, sc), (er, ec)) = self.normalized();
        if row < sr || row > er {
            return false;
        }
        if sr == er {
            col >= sc && col <= ec
        } else if row == sr {
            col >= sc
        } else if row == er {
            col <= ec
        } else {
            true
        }
    }
}

pub(crate) struct TerminalEmulator {
    parser: vt100::Parser,
    pub rows: u16,
    pub cols: u16,
    scrollback_offset: usize,
    pub selection: Option<TermSelection>,
    pub exited: bool,
}

impl TerminalEmulator {
    pub(crate) fn new(rows: u16, cols: u16) -> Self {
        let rows = rows.max(4);
        let cols = cols.max(16);
        Self {
            parser: vt100::Parser::new(nz(rows), nz(cols), SCROLLBACK_LIMIT),
            rows,
            cols,
            scrollback_offset: 0,
            selection: None,
            exited: false,
        }
    }

    pub(crate) fn start_selection(&mut self, row: u16, col: u16) {
        let r = row.min(self.rows.saturating_sub(1));
        let c = col.min(self.cols.saturating_sub(1));
        self.selection = Some(TermSelection {
            anchor: (r, c),
            head: (r, c),
        });
    }

    pub(crate) fn update_selection(&mut self, row: u16, col: u16) -> bool {
        let Some(sel) = &mut self.selection else {
            return false;
        };
        let r = row.min(self.rows.saturating_sub(1));
        let c = col.min(self.cols.saturating_sub(1));
        if sel.head == (r, c) {
            return false;
        }
        sel.head = (r, c);
        true
    }

    pub(crate) fn clear_selection(&mut self) -> bool {
        self.selection.take().is_some()
    }

    pub(crate) fn selected_text(&self) -> Option<String> {
        let sel = self.selection?;
        if sel.anchor == sel.head {
            return None;
        }
        let screen = self.parser.screen();
        let (rows, cols) = screen.size();
        let ((sr, sc), (er, ec)) = sel.normalized();
        let er = er.min(rows.get().saturating_sub(1));
        let cols_max = cols.get();
        let mut lines = Vec::new();
        for row in sr..=er {
            let start_c = if row == sr { sc } else { 0 };
            let end_c = if row == er {
                ec.min(cols_max.saturating_sub(1))
            } else {
                cols_max.saturating_sub(1)
            };
            let mut line = String::new();
            for col in start_c..=end_c {
                let Some(cell) = screen.cell(row, col) else {
                    continue;
                };
                if cell.is_wide_continuation() {
                    continue;
                }
                let ch = cell.contents();
                if ch.is_empty() {
                    line.push(' ');
                } else {
                    line.push_str(ch);
                }
            }
            lines.push(line.trim_end().to_owned());
        }
        let text = lines.join("\n");
        (!text.is_empty()).then_some(text)
    }

    pub(crate) fn process(&mut self, bytes: &[u8]) {
        self.parser.process(bytes);
    }

    pub(crate) fn resize(&mut self, rows: u16, cols: u16) {
        let rows = rows.max(4);
        let cols = cols.max(16);
        if self.rows == rows && self.cols == cols {
            return;
        }
        self.rows = rows;
        self.cols = cols;
        self.parser.screen_mut().set_size(nz(rows), nz(cols));
    }

    pub(crate) fn scroll_by(&mut self, delta_lines: isize) {
        if self.parser.screen().alternate_screen() {
            return;
        }
        let next = if delta_lines > 0 {
            self.scrollback_offset
                .saturating_add(delta_lines as usize)
                .min(SCROLLBACK_LIMIT)
        } else {
            self.scrollback_offset
                .saturating_sub(delta_lines.unsigned_abs())
        };
        self.parser.screen_mut().set_scrollback(next);
        self.scrollback_offset = self.parser.screen().scrollback();
    }

    pub(crate) fn reset_scrollback(&mut self) {
        if self.scrollback_offset != 0 {
            self.scrollback_offset = 0;
            self.parser.screen_mut().set_scrollback(0);
        }
    }

    pub(crate) fn clear(&mut self) {
        self.parser = vt100::Parser::new(nz(self.rows), nz(self.cols), SCROLLBACK_LIMIT);
        self.scrollback_offset = 0;
    }

    pub(crate) fn visible_text(&self) -> String {
        self.parser.screen().contents()
    }

    pub(crate) fn application_cursor(&self) -> bool {
        self.parser.screen().application_cursor()
    }

    pub(crate) fn bracketed_paste(&self) -> bool {
        self.parser.screen().bracketed_paste()
    }

    pub(crate) fn cursor_position(&self) -> (u16, u16) {
        self.parser.screen().cursor_position()
    }

    /// Renders visible terminal rows as styled GPUI text runs with SGR colors,
    /// text attributes, and block cursor highlight when focused.
    pub(crate) fn render_rows(&self, p: &Palette, focused: bool) -> Vec<StyledText> {
        let screen = self.parser.screen();
        let (rows, cols) = screen.size();
        let rows_u16 = rows.get();
        let cols_u16 = cols.get();
        let (cur_row, cur_col) = screen.cursor_position();
        let show_cursor = focused && !screen.hide_cursor() && self.scrollback_offset == 0;
        let default_fg = rgba(p.foreground).into();
        let default_bg = rgba(p.code_background).into();

        let mut out = Vec::with_capacity(rows_u16 as usize);
        for row in 0..rows_u16 {
            let mut line = String::with_capacity(cols_u16 as usize);
            let mut highlights: Vec<(std::ops::Range<usize>, HighlightStyle)> = Vec::new();
            let mut cur_style: Option<HighlightStyle> = None;
            let mut run_start = 0usize;

            for col in 0..cols_u16 {
                let Some(cell) = screen.cell(row, col) else {
                    continue;
                };
                if cell.is_wide_continuation() {
                    continue;
                }
                let start = line.len();
                let ch = cell.contents();
                if ch.is_empty() {
                    line.push(' ');
                } else {
                    line.push_str(ch);
                }

                let is_cursor = show_cursor && row == cur_row && col == cur_col;
                let is_selected = self
                    .selection
                    .is_some_and(|s| s.anchor != s.head && s.contains(row, col));
                let mut style = cell_highlight(cell, is_cursor, p, default_fg, default_bg);
                if is_selected {
                    let s = style.get_or_insert_with(HighlightStyle::default);
                    s.background_color = Some(rgba(with_alpha(p.primary, 0x4A)).into());
                }
                if cur_style != style {
                    if let Some(prev) = cur_style.take() {
                        highlights.push((run_start..start, prev));
                    }
                    cur_style = style;
                    run_start = start;
                }
            }

            if let Some(prev) = cur_style {
                highlights.push((run_start..line.len(), prev));
            }

            out.push(StyledText::new(line).with_highlights(highlights));
        }
        out
    }
}

fn cell_highlight(
    cell: &vt100::Cell,
    is_cursor: bool,
    p: &Palette,
    default_fg: Hsla,
    default_bg: Hsla,
) -> Option<HighlightStyle> {
    let mut fg = map_color(cell.fgcolor(), p.is_dark);
    let mut bg = map_color(cell.bgcolor(), p.is_dark);
    if cell.inverse() || is_cursor {
        let new_fg = bg.unwrap_or(default_bg);
        let new_bg = if is_cursor {
            rgba(with_alpha(p.foreground, 0xD9)).into()
        } else {
            fg.unwrap_or(default_fg)
        };
        fg = Some(new_fg);
        bg = Some(new_bg);
    }

    let bold = cell.bold();
    let italic = cell.italic();
    let underline = cell.underline();
    let dim = cell.dim();

    if fg.is_none() && bg.is_none() && !bold && !italic && !underline && !dim {
        return None;
    }

    let mut style = HighlightStyle::default();
    if let Some(mut c) = fg {
        if dim {
            c.a *= 0.65;
        }
        style.color = Some(c);
    } else if dim {
        let mut c = default_fg;
        c.a *= 0.65;
        style.color = Some(c);
    }
    if let Some(c) = bg {
        style.background_color = Some(c);
    }
    if bold {
        style.font_weight = Some(FontWeight::BOLD);
    }
    if italic {
        style.font_style = Some(FontStyle::Italic);
    }
    if underline {
        style.underline = Some(UnderlineStyle {
            thickness: px(1.0),
            color: style.color.or(Some(default_fg)),
            wavy: false,
        });
    }
    Some(style)
}

fn map_color(color: vt100::Color, is_dark: bool) -> Option<Hsla> {
    match color {
        vt100::Color::Default => None,
        vt100::Color::Rgb(r, g, b) => Some(rgb_hsla(r, g, b)),
        vt100::Color::Idx(idx) => Some(ansi_256_hsla(idx, is_dark)),
    }
}

fn rgb_hsla(r: u8, g: u8, b: u8) -> Hsla {
    let packed = ((r as u32) << 24) | ((g as u32) << 16) | ((b as u32) << 8) | 0xFF;
    rgba(packed).into()
}

fn ansi_256_hsla(idx: u8, is_dark: bool) -> Hsla {
    const DARK_16: [(u8, u8, u8); 16] = [
        (0x18, 0x18, 0x1B),
        (0xF8, 0x71, 0x71),
        (0x4A, 0xDE, 0x80),
        (0xFA, 0xCC, 0x15),
        (0x60, 0xA5, 0xFA),
        (0xC0, 0x84, 0xFC),
        (0x22, 0xD3, 0xEE),
        (0xE4, 0xE4, 0xE7),
        (0x52, 0x52, 0x5B),
        (0xFC, 0xA5, 0xA5),
        (0x86, 0xEF, 0xAC),
        (0xFD, 0xE0, 0x47),
        (0x93, 0xC5, 0xFD),
        (0xD8, 0xB4, 0xFE),
        (0x67, 0xE8, 0xF9),
        (0xFF, 0xFF, 0xFF),
    ];
    const LIGHT_16: [(u8, u8, u8); 16] = [
        (0x18, 0x18, 0x1B),
        (0xDC, 0x26, 0x26),
        (0x16, 0xA3, 0x4A),
        (0xCA, 0x8A, 0x04),
        (0x25, 0x63, 0xEB),
        (0x93, 0x33, 0xEA),
        (0x08, 0x91, 0xB2),
        (0x52, 0x52, 0x5B),
        (0x71, 0x71, 0x7A),
        (0xEF, 0x44, 0x44),
        (0x22, 0xC5, 0x5E),
        (0xEA, 0xB3, 0x08),
        (0x3B, 0x82, 0xF6),
        (0xA8, 0x55, 0xF7),
        (0x06, 0xB6, 0xD4),
        (0x09, 0x09, 0x0B),
    ];
    if idx < 16 {
        let (r, g, b) = if is_dark {
            DARK_16[idx as usize]
        } else {
            LIGHT_16[idx as usize]
        };
        return rgb_hsla(r, g, b);
    }
    if idx < 232 {
        let n = idx - 16;
        let ri = n / 36;
        let gi = (n % 36) / 6;
        let bi = n % 6;
        let level = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
        return rgb_hsla(level(ri), level(gi), level(bi));
    }
    let gray = 8 + (idx - 232) * 10;
    rgb_hsla(gray, gray, gray)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emulator_handles_ansi_colors_cursor_and_alternate_screen() {
        let mut emu = TerminalEmulator::new(10, 40);
        emu.process(b"Normal \x1b[32mGreen\x1b[0m\r\nLine2");
        let txt = emu.visible_text();
        assert!(txt.contains("Normal Green"));
        assert!(txt.contains("Line2"));

        // Enter alternate screen, draw TUI content, then leave and verify main screen restored.
        emu.process(b"\x1b[?1049h\x1b[HALT SCREEN");
        assert!(emu.visible_text().contains("ALT SCREEN"));
        emu.process(b"\x1b[?1049l");
        let back = emu.visible_text();
        assert!(back.contains("Normal Green"));
        assert!(!back.contains("ALT SCREEN"));
    }

    #[test]
    fn emulator_tracks_scrollback_and_resizes() {
        let mut emu = TerminalEmulator::new(5, 20);
        for i in 0..20 {
            emu.process(format!("row-{i}\r\n").as_bytes());
        }
        assert!(emu.visible_text().contains("row-19"));
        emu.scroll_by(5);
        assert!(emu.scrollback_offset > 0);
        emu.reset_scrollback();
        assert_eq!(emu.scrollback_offset, 0);
        emu.resize(8, 50);
        assert_eq!(emu.rows, 8);
        assert_eq!(emu.cols, 50);
    }

    #[test]
    fn cell_selection_extracts_single_multiline_and_reversed_ranges() {
        let mut emu = TerminalEmulator::new(6, 40);
        emu.process(b"Hello World\r\nSecond line\r\nThird line");

        // Single-click (empty selection) yields None so Ctrl+C stays SIGINT.
        emu.start_selection(0, 2);
        assert_eq!(emu.selected_text(), None);

        // Single line drag.
        emu.update_selection(0, 4);
        assert_eq!(emu.selected_text().as_deref(), Some("llo"));

        // Reversed multiline drag trims trailing spaces per row.
        emu.start_selection(1, 5);
        emu.update_selection(0, 6);
        assert_eq!(emu.selected_text().as_deref(), Some("World\nSecond"));

        assert!(emu.clear_selection());
        assert_eq!(emu.selected_text(), None);
    }
}
