use std::ops::{Range, RangeInclusive};

use super::DiffViewMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SbsSide {
    Unified,
    Old,
    New,
}

impl SbsSide {
    /// The layout whose lines a selection on this side counts.
    pub(crate) fn view_mode(self) -> DiffViewMode {
        match self {
            Self::Unified => DiffViewMode::Unified,
            Self::Old | Self::New => DiffViewMode::SideBySide,
        }
    }
}

// `side` gates highlight rendering; old/new clicks are mutually exclusive.
#[derive(Debug, Clone, Copy)]
pub struct DiffSelection {
    anchor_line: usize,
    anchor_col: usize,
    pub(crate) focus_line: usize,
    pub(crate) focus_col: usize,
    pub(crate) side: SbsSide,
    pub(crate) dragging: bool,
}

impl DiffSelection {
    pub fn start(line: usize, col: usize, side: SbsSide) -> Self {
        Self {
            anchor_line: line,
            anchor_col: col,
            focus_line: line,
            focus_col: col,
            side,
            dragging: true,
        }
    }

    pub(crate) fn extend(&mut self, line: usize, col: usize) {
        self.focus_line = line;
        self.focus_col = col;
    }

    pub(crate) fn word(line: usize, word: Range<usize>, side: SbsSide) -> Self {
        Self {
            focus_col: word.end,
            dragging: false,
            ..Self::start(line, word.start, side)
        }
    }

    /// The selected cells of a selection inside one line.
    pub(crate) fn line_cols(&self) -> Option<(usize, Range<usize>)> {
        (self.anchor_line == self.focus_line).then(|| {
            let cols = self.anchor_col.min(self.focus_col)..self.anchor_col.max(self.focus_col);
            (self.focus_line, cols)
        })
    }

    pub(crate) fn line_range(&self) -> RangeInclusive<usize> {
        ordered_range(self.anchor_line, self.focus_line)
    }

    #[cfg(test)]
    fn covers(&self, line_ix: usize, side: SbsSide) -> bool {
        self.side == side && self.line_range().contains(&line_ix)
    }

    // None when line is outside selection; line_len clamps drags past EOL.
    pub(crate) fn col_range_for(&self, line_ix: usize, line_len: usize) -> Option<Range<usize>> {
        if !self.line_range().contains(&line_ix) {
            return None;
        }
        let (lo_line, lo_col, hi_line, hi_col) =
            if (self.anchor_line, self.anchor_col) <= (self.focus_line, self.focus_col) {
                (
                    self.anchor_line,
                    self.anchor_col,
                    self.focus_line,
                    self.focus_col,
                )
            } else {
                (
                    self.focus_line,
                    self.focus_col,
                    self.anchor_line,
                    self.anchor_col,
                )
            };
        let start = if line_ix == lo_line { lo_col } else { 0 };
        let end = if line_ix == hi_line { hi_col } else { line_len };
        let start = start.min(line_len);
        let end = end.min(line_len);
        if start >= end {
            Some(start..start)
        } else {
            Some(start..end)
        }
    }

    // Slices by display cells, the unit of the highlight and mouse geometry; a wide glyph the range only partly covers is included.
    pub(crate) fn selected_text(&self, line_ix: usize, text: &str) -> Option<String> {
        let cells = grapheme_cells(text);
        let line_len = cells.last().map_or(0, |cell| cell.cell_end);
        let cols = self.col_range_for(line_ix, line_len)?;
        if cols.is_empty() {
            return Some(String::new());
        }
        Some(
            cells
                .iter()
                .filter(|cell| cell.cell_start < cols.end && cols.start < cell.cell_end)
                .map(|cell| cell.text)
                .collect(),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GutterLineSelection {
    pub path: String,
    pub anchor_line_ix: usize,
    pub focus_line_ix: usize,
}

impl GutterLineSelection {
    pub(crate) fn start(path: String, line_ix: usize) -> Self {
        Self {
            path,
            anchor_line_ix: line_ix,
            focus_line_ix: line_ix,
        }
    }

    pub(crate) fn extend(&mut self, line_ix: usize) {
        self.focus_line_ix = line_ix;
    }

    pub(crate) fn line_range(&self) -> RangeInclusive<usize> {
        ordered_range(self.anchor_line_ix, self.focus_line_ix)
    }

    pub(crate) fn covers(&self, path: &str, line_ix: usize) -> bool {
        self.path == path && self.line_range().contains(&line_ix)
    }
}

fn ordered_range(a: usize, b: usize) -> RangeInclusive<usize> {
    a.min(b)..=a.max(b)
}

// `col` and the result are measured in display cells (wide CJK/emoji glyphs span two), matching the wrap geometry and pixel-to-cell mouse mapping; a non-word click returns an empty range.
pub fn word_at(text: &str, col: usize) -> Range<usize> {
    let cells = grapheme_cells(text);
    if cells.is_empty() {
        return 0..0;
    }
    let ix = cells
        .iter()
        .position(|c| col < c.cell_end)
        .unwrap_or(cells.len() - 1);
    let is_word = |g: &str| g.chars().all(|c| c.is_alphanumeric() || c == '_') && !g.is_empty();
    if !is_word(cells[ix].text) {
        return cells[ix].cell_start..cells[ix].cell_start;
    }
    let mut start = ix;
    while start > 0 && is_word(cells[start - 1].text) {
        start -= 1;
    }
    let mut end = ix + 1;
    while end < cells.len() && is_word(cells[end].text) {
        end += 1;
    }
    cells[start].cell_start..cells[end - 1].cell_end
}

/// The UTF-16 offset of the glyph drawn at display cell `col`, or `None` past the end of the text.
pub(crate) fn utf16_at_cell(text: &str, col: usize) -> Option<u32> {
    let cells = grapheme_cells(text);
    let ix = cells.iter().position(|cell| col < cell.cell_end)?;
    let units: usize = cells[..ix]
        .iter()
        .map(|cell| cell.text.encode_utf16().count())
        .sum();
    Some(units as u32)
}

pub(crate) fn cells_at_utf16(text: &str, units: Range<usize>) -> Range<usize> {
    let mut unit = 0;
    let mut cols = 0..0;
    for cell in grapheme_cells(text) {
        if unit <= units.start {
            cols.start = cell.cell_start;
        }
        if unit < units.end {
            cols.end = cell.cell_end;
        }
        unit += cell.text.encode_utf16().count();
    }
    cols
}

struct GraphemeCell<'a> {
    text: &'a str,
    cell_start: usize,
    cell_end: usize,
}

fn grapheme_cells(text: &str) -> Vec<GraphemeCell<'_>> {
    use unicode_segmentation::UnicodeSegmentation;
    let mut cell = 0usize;
    text.graphemes(true)
        .map(|g| {
            let w = jayjay_core::diff::grapheme_cells(g);
            let start = cell;
            cell += w;
            GraphemeCell {
                text: g,
                cell_start: start,
                cell_end: cell,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_range_orders_endpoints_low_to_high() {
        let mut sel = DiffSelection::start(5, 0, SbsSide::Unified);
        sel.extend(2, 0);
        assert_eq!(*sel.line_range().start(), 2);
        assert_eq!(*sel.line_range().end(), 5);
    }

    #[test]
    fn covers_respects_side() {
        let sel = DiffSelection::start(2, 0, SbsSide::Old);
        assert!(sel.covers(2, SbsSide::Old));
        assert!(!sel.covers(2, SbsSide::New));
        assert!(!sel.covers(2, SbsSide::Unified));
    }

    #[test]
    fn col_range_full_for_middle_lines_partial_for_edges() {
        let mut sel = DiffSelection::start(2, 5, SbsSide::Unified);
        sel.extend(4, 7);
        assert_eq!(sel.col_range_for(2, 20), Some(5..20));
        assert_eq!(sel.col_range_for(3, 20), Some(0..20));
        assert_eq!(sel.col_range_for(4, 20), Some(0..7));
        assert_eq!(sel.col_range_for(5, 20), None);
    }

    #[test]
    fn col_range_clamps_to_line_length() {
        let mut sel = DiffSelection::start(2, 100, SbsSide::Unified);
        sel.extend(2, 200);
        assert_eq!(sel.col_range_for(2, 10), Some(10..10));
    }

    #[test]
    fn selected_text_slices_wide_glyphs_by_display_cells() {
        let mut sel = DiffSelection::start(0, 4, SbsSide::Unified);
        sel.extend(0, 7);
        assert_eq!(sel.selected_text(0, "中文abc").as_deref(), Some("abc"));
        sel.extend(0, 1);
        assert_eq!(sel.selected_text(0, "中文abc").as_deref(), Some("中文"));
        let mut multi = DiffSelection::start(0, 2, SbsSide::Unified);
        multi.extend(1, 2);
        assert_eq!(multi.selected_text(0, "中文abc").as_deref(), Some("文abc"));
        assert_eq!(multi.selected_text(1, "日本語").as_deref(), Some("日"));
        assert_eq!(multi.selected_text(2, "日本語"), None);
    }

    #[test]
    fn word_at_finds_alphanumeric_run() {
        let r = word_at("foo bar baz", 5);
        assert_eq!(r, 4..7);
    }

    #[test]
    fn word_at_includes_underscore() {
        let r = word_at("foo_bar baz", 4);
        assert_eq!(r, 0..7);
    }

    #[test]
    fn word_at_returns_empty_on_whitespace() {
        let r = word_at("foo bar", 3);
        assert_eq!(r, 3..3);
    }

    #[test]
    fn gutter_selection_line_range_orders_endpoints_low_to_high() {
        let mut sel = GutterLineSelection::start("a.txt".to_owned(), 5);
        sel.extend(2);
        assert_eq!(*sel.line_range().start(), 2);
        assert_eq!(*sel.line_range().end(), 5);
    }

    #[test]
    fn gutter_selection_covers_respects_path() {
        let sel = GutterLineSelection::start("a.txt".to_owned(), 2);
        assert!(sel.covers("a.txt", 2));
        assert!(!sel.covers("b.txt", 2));
        assert!(!sel.covers("a.txt", 3));
    }

    #[test]
    fn cells_and_utf16_offsets_convert_across_wide_glyphs() {
        let text = "你😀\tload()";
        assert_eq!(utf16_at_cell(text, 9), Some(5));
        assert_eq!(cells_at_utf16(text, 4..8), 8..12);
        assert_eq!(utf16_at_cell(text, 14), None);
    }

    #[test]
    fn word_at_uses_display_cells_for_wide_glyphs() {
        // CJK glyphs are 2 display cells wide; cell math must not drift from the accumulated wide-glyph width.
        let text = "你好 abc";
        assert_eq!(word_at(text, 6), 5..8);
        assert_eq!(word_at(text, 1), 0..4);
    }
}
