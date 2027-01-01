use jayjay_core::diff::{
    ColumnCount, ColumnPosition, ColumnSpan, DiffSide, FilePosition, GraphemeCell, LinePosition,
    LineSpan,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SbsSide {
    Unified,
    Old,
    New,
}

impl SbsSide {
    /// Whether text in one version of the file is on this side; both sides show text with no version of its own.
    pub(crate) fn shows(self, version: Option<DiffSide>) -> bool {
        !matches!(
            (self, version),
            (Self::Old, Some(DiffSide::New)) | (Self::New, Some(DiffSide::Old))
        )
    }
}

// `side` gates highlight rendering; old/new clicks are mutually exclusive.
#[derive(Debug, Clone, Copy)]
pub struct DiffSelection {
    anchor: FilePosition,
    pub(crate) focus: FilePosition,
    pub(crate) side: SbsSide,
    pub(crate) dragging: bool,
}

impl DiffSelection {
    pub fn start(position: FilePosition, side: SbsSide) -> Self {
        Self {
            anchor: position,
            focus: position,
            side,
            dragging: true,
        }
    }

    pub(crate) fn extend(&mut self, position: FilePosition) {
        self.focus = position;
    }

    /// The finished selection of `columns` on one line.
    pub(crate) fn word(line: LinePosition, columns: ColumnSpan, side: SbsSide) -> Self {
        Self {
            anchor: FilePosition::new(line, columns.start()),
            focus: FilePosition::new(line, columns.end()),
            side,
            dragging: false,
        }
    }

    pub(crate) fn line_span(&self) -> LineSpan {
        LineSpan::through(self.anchor.line(), self.focus.line())
    }

    #[cfg(test)]
    fn covers(&self, line: LinePosition, side: SbsSide) -> bool {
        self.side == side && self.line_span().contains(line)
    }

    // None when line is outside selection; line_columns clamps drags past EOL.
    pub(crate) fn col_span_for(
        &self,
        line: LinePosition,
        line_columns: ColumnCount,
    ) -> Option<ColumnSpan> {
        if !self.line_span().contains(line) {
            return None;
        }
        let first = self.anchor.min(self.focus);
        let last = self.anchor.max(self.focus);
        let line_end = ColumnPosition::START.checked_add(line_columns)?;
        let start = if first.line() == line {
            first.column().min(line_end)
        } else {
            ColumnPosition::START
        };
        let end = if last.line() == line {
            last.column().min(line_end)
        } else {
            line_end
        };
        Some(ColumnSpan::between(start, end))
    }

    pub(crate) fn selected_text(&self, line: LinePosition, text: &str) -> Option<String> {
        let cells: Vec<_> = GraphemeCell::all_in(text, ColumnPosition::START).collect();
        let line_columns = cells.iter().map(|cell| cell.columns.count()).sum();
        let cols = self.col_span_for(line, line_columns)?;
        if cols.is_empty() {
            return Some(String::new());
        }
        Some(
            cells
                .iter()
                .filter(|cell| cell.columns.overlaps(cols))
                .map(|cell| cell.text)
                .collect(),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GutterLineSelection {
    pub path: String,
    pub anchor: LinePosition,
    pub focus: LinePosition,
}

impl GutterLineSelection {
    pub(crate) fn start(path: String, line: LinePosition) -> Self {
        Self {
            path,
            anchor: line,
            focus: line,
        }
    }

    pub(crate) fn extend(&mut self, line: LinePosition) {
        self.focus = line;
    }

    pub(crate) fn line_span(&self) -> LineSpan {
        LineSpan::through(self.anchor, self.focus)
    }

    pub(crate) fn covers(&self, path: &str, line: LinePosition) -> bool {
        self.path == path && self.line_span().contains(line)
    }
}

// `column` and the result are measured in display cells (wide CJK/emoji glyphs span two), matching the wrap geometry and pixel-to-cell mouse mapping; a non-word click returns an empty span.
pub fn word_at(text: &str, column: ColumnPosition) -> ColumnSpan {
    let cells: Vec<_> = GraphemeCell::all_in(text, ColumnPosition::START).collect();
    if cells.is_empty() {
        return ColumnSpan::default();
    }
    let ix = cells
        .iter()
        .position(|c| column < c.columns.end())
        .unwrap_or(cells.len() - 1);
    let is_word = |g: &str| g.chars().all(|c| c.is_alphanumeric() || c == '_') && !g.is_empty();
    if !is_word(cells[ix].text) {
        let start = cells[ix].columns.start();
        return ColumnSpan::between(start, start);
    }
    let mut start = ix;
    while start > 0 && is_word(cells[start - 1].text) {
        start -= 1;
    }
    let mut end = ix + 1;
    while end < cells.len() && is_word(cells[end].text) {
        end += 1;
    }
    ColumnSpan::between(cells[start].columns.start(), cells[end - 1].columns.end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_span_orders_endpoints_low_to_high() {
        let mut sel = DiffSelection::start(FilePosition::from_indexes(5, 0), SbsSide::Unified);
        sel.extend(FilePosition::from_indexes(2, 0));
        assert_eq!(sel.line_span(), LineSpan::from_indexes(2..6));
    }

    #[test]
    fn covers_respects_side() {
        let sel = DiffSelection::start(FilePosition::from_indexes(2, 0), SbsSide::Old);
        assert!(sel.covers(LinePosition::from_index(2), SbsSide::Old));
        assert!(!sel.covers(LinePosition::from_index(2), SbsSide::New));
        assert!(!sel.covers(LinePosition::from_index(2), SbsSide::Unified));
    }

    #[test]
    fn col_span_full_for_middle_lines_partial_for_edges() {
        let mut sel = DiffSelection::start(FilePosition::from_indexes(2, 5), SbsSide::Unified);
        sel.extend(FilePosition::from_indexes(4, 7));
        assert_eq!(
            sel.col_span_for(LinePosition::from_index(2), ColumnCount::new(20)),
            Some(ColumnSpan::between(
                ColumnPosition::from_index(5),
                ColumnPosition::from_index(20)
            ))
        );
        assert_eq!(
            sel.col_span_for(LinePosition::from_index(3), ColumnCount::new(20)),
            Some(ColumnSpan::between(
                ColumnPosition::START,
                ColumnPosition::from_index(20)
            ))
        );
        assert_eq!(
            sel.col_span_for(LinePosition::from_index(4), ColumnCount::new(20)),
            Some(ColumnSpan::between(
                ColumnPosition::START,
                ColumnPosition::from_index(7)
            ))
        );
        assert_eq!(
            sel.col_span_for(LinePosition::from_index(5), ColumnCount::new(20)),
            None
        );
    }

    #[test]
    fn col_span_clamps_to_line_length() {
        let mut sel = DiffSelection::start(FilePosition::from_indexes(2, 100), SbsSide::Unified);
        sel.extend(FilePosition::from_indexes(2, 200));
        assert_eq!(
            sel.col_span_for(LinePosition::from_index(2), ColumnCount::new(10)),
            Some(ColumnSpan::between(
                ColumnPosition::from_index(10),
                ColumnPosition::from_index(10)
            ))
        );
    }

    #[test]
    fn selected_text_slices_wide_glyphs_by_display_cells() {
        let mut sel = DiffSelection::start(FilePosition::from_indexes(0, 4), SbsSide::Unified);
        sel.extend(FilePosition::from_indexes(0, 7));
        assert_eq!(
            sel.selected_text(LinePosition::START, "中文abc").as_deref(),
            Some("abc")
        );
        sel.extend(FilePosition::from_indexes(0, 1));
        assert_eq!(
            sel.selected_text(LinePosition::START, "中文abc").as_deref(),
            Some("中文")
        );
        let mut multi = DiffSelection::start(FilePosition::from_indexes(0, 2), SbsSide::Unified);
        multi.extend(FilePosition::from_indexes(1, 2));
        assert_eq!(
            multi
                .selected_text(LinePosition::START, "中文abc")
                .as_deref(),
            Some("文abc")
        );
        assert_eq!(
            multi
                .selected_text(LinePosition::from_index(1), "日本語")
                .as_deref(),
            Some("日")
        );
        assert_eq!(
            multi.selected_text(LinePosition::from_index(2), "日本語"),
            None
        );
    }

    #[test]
    fn word_at_finds_alphanumeric_run() {
        let r = word_at("foo bar baz", ColumnPosition::from_index(5));
        assert_eq!(
            r,
            ColumnSpan::between(ColumnPosition::from_index(4), ColumnPosition::from_index(7))
        );
    }

    #[test]
    fn word_at_includes_underscore() {
        let r = word_at("foo_bar baz", ColumnPosition::from_index(4));
        assert_eq!(
            r,
            ColumnSpan::between(ColumnPosition::START, ColumnPosition::from_index(7))
        );
    }

    #[test]
    fn word_at_returns_empty_on_whitespace() {
        let r = word_at("foo bar", ColumnPosition::from_index(3));
        assert_eq!(
            r,
            ColumnSpan::between(ColumnPosition::from_index(3), ColumnPosition::from_index(3))
        );
    }

    #[test]
    fn gutter_selection_line_span_orders_endpoints_low_to_high() {
        let mut sel = GutterLineSelection::start("a.txt".to_owned(), LinePosition::from_index(5));
        sel.extend(LinePosition::from_index(2));
        assert_eq!(sel.line_span(), LineSpan::from_indexes(2..6));
    }

    #[test]
    fn gutter_selection_covers_respects_path() {
        let sel = GutterLineSelection::start("a.txt".to_owned(), LinePosition::from_index(2));
        assert!(sel.covers("a.txt", LinePosition::from_index(2)));
        assert!(!sel.covers("b.txt", LinePosition::from_index(2)));
        assert!(!sel.covers("a.txt", LinePosition::from_index(3)));
    }

    #[test]
    fn word_at_uses_display_cells_for_wide_glyphs() {
        // CJK glyphs are 2 display cells wide; cell math must not drift from the accumulated wide-glyph width.
        let text = "你好 abc";
        assert_eq!(
            word_at(text, ColumnPosition::from_index(6)),
            ColumnSpan::between(ColumnPosition::from_index(5), ColumnPosition::from_index(8))
        );
        assert_eq!(
            word_at(text, ColumnPosition::from_index(1)),
            ColumnSpan::between(ColumnPosition::START, ColumnPosition::from_index(4))
        );
    }
}
