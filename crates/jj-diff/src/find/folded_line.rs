use unicase::UniCase;
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

use crate::types::{ColumnCount, ColumnPosition, DiffSpan};
use crate::wrap::{GraphemeCell, TAB_SPACES};

/// A display line folded for caseless, canonically equivalent search, whose characters still map to their display columns.
pub(super) struct FoldedLine {
    pub(super) text: String,
    columns: Columns,
}

enum Columns {
    /// Each byte is one character, which fills one cell unless it is one of the tabs at these offsets.
    Ascii { tabs: Vec<usize> },
    /// The folded offset and column where each character starts, then those of the line's end.
    Characters(Vec<(usize, ColumnPosition)>),
}

impl FoldedLine {
    pub(super) fn new(spans: &[DiffSpan]) -> Self {
        let source: String = spans.iter().map(|span| span.text.as_str()).collect();
        if source.is_ascii() && !source.contains("\r\n") {
            return Self {
                text: source.to_ascii_lowercase(),
                columns: Columns::Ascii {
                    tabs: source.match_indices('\t').map(|(tab, _)| tab).collect(),
                },
            };
        }
        let cells = cell_starts(spans);
        let mut text = String::with_capacity(source.len());
        let mut columns = Vec::with_capacity(cells.len());
        let mut cells = cells.into_iter().peekable();
        let mut push_column = |offset: usize, folded: usize| {
            while cells.next_if(|&(cell, _)| cell < offset).is_some() {}
            if let Some((_, column)) = cells.next_if(|&(cell, _)| cell == offset) {
                columns.push((folded, column));
            }
        };
        for (offset, character) in source.grapheme_indices(true) {
            push_column(offset, text.len());
            fold_into(character, &mut text);
        }
        push_column(source.len(), text.len());
        Self {
            text,
            columns: Columns::Characters(columns),
        }
    }

    /// The column at a folded offset, or `None` inside a character.
    pub(super) fn column_at(&self, offset: usize) -> Option<ColumnPosition> {
        match &self.columns {
            Columns::Ascii { tabs } => Some(ascii_column(tabs, offset)),
            Columns::Characters(columns) => columns
                .binary_search_by_key(&offset, |&(offset, _)| offset)
                .ok()
                .map(|ix| columns[ix].1),
        }
    }

    /// The column where the text ends.
    pub(super) fn end_column(&self) -> ColumnPosition {
        let end = self.text.len();
        match &self.columns {
            Columns::Ascii { tabs } => ascii_column(tabs, end),
            Columns::Characters(columns) => {
                let ix = columns.partition_point(|&(offset, _)| offset < end);
                columns[ix].1
            }
        }
    }

    /// Drops trailing whitespace from the text, and with it from `end_column`.
    pub(super) fn trim_end(&mut self) {
        self.text.truncate(self.text.trim_end().len());
    }
}

fn ascii_column(tabs: &[usize], offset: usize) -> ColumnPosition {
    let tabs = tabs.partition_point(|&tab| tab < offset);
    let columns = ColumnCount::from_len(offset + tabs * (TAB_SPACES.len() - 1));
    ColumnPosition::from_index(columns.get())
}

/// The source offset and column of each cell boundary, measured span by span as wrapping does.
fn cell_starts(spans: &[DiffSpan]) -> Vec<(usize, ColumnPosition)> {
    let (mut offset, mut column) = (0, ColumnPosition::START);
    let mut starts = vec![(offset, column)];
    for span in spans {
        for cell in GraphemeCell::all_in(&span.text, column) {
            offset += cell.text.len();
            column = cell.columns.end();
            starts.push((offset, column));
        }
    }
    starts
}

pub(super) fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    fold_into(text, &mut folded);
    folded
}

/// Canonical caseless matching (Unicode definition D145) compares `NFD(toCasefold(NFD(text)))`.
fn fold_into(text: &str, folded: &mut String) {
    if text.is_ascii() {
        folded.extend(text.chars().map(|ch| ch.to_ascii_lowercase()));
        return;
    }
    let decomposed: String = text.nfd().collect();
    folded.extend(UniCase::unicode(decomposed).to_folded_case().nfd());
}
