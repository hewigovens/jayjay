use std::ops::Range;

use super::folded_line::FoldedLine;
use super::matches::FindFragment;
use crate::types::{ColumnPosition, ColumnSpan, LinePosition};

/// Neighbouring lines of one version of a file as one text, each followed by a line break.
#[derive(Default)]
pub(super) struct JoinedLines<'a> {
    pub(super) text: String,
    lines: Vec<JoinedLine<'a>>,
}

struct JoinedLine<'a> {
    start: usize,
    position: LinePosition,
    line: &'a FoldedLine,
}

impl<'a> FromIterator<(LinePosition, &'a FoldedLine)> for JoinedLines<'a> {
    fn from_iter<I: IntoIterator<Item = (LinePosition, &'a FoldedLine)>>(lines: I) -> Self {
        let mut joined = Self::default();
        for (position, line) in lines {
            joined.lines.push(JoinedLine {
                start: joined.text.len(),
                position,
                line,
            });
            joined.text.push_str(&line.text);
            joined.text.push('\n');
        }
        joined
    }
}

impl JoinedLines<'_> {
    /// The part of each line in a non-empty `range`, or `None` when an end is inside a character.
    pub(super) fn fragments(&self, range: Range<usize>) -> Option<Vec<FindFragment>> {
        let first = self.line_at(range.start);
        // A line break belongs to the line it ends, so a match ending in one does not reach the next line.
        let last = self.line_at(range.end - 1);
        let start = self.lines[first].column_at(range.start)?;
        let end = self.lines[last].column_at(range.end)?;
        let fragments = (first..=last).map(|ix| {
            let JoinedLine { position, line, .. } = self.lines[ix];
            let start = if ix == first {
                start
            } else {
                ColumnPosition::START
            };
            let end = if ix == last { end } else { line.end_column() };
            FindFragment {
                line: position,
                columns: ColumnSpan::between(start, end),
            }
        });
        Some(fragments.collect())
    }

    fn line_at(&self, offset: usize) -> usize {
        self.lines.partition_point(|line| line.start <= offset) - 1
    }
}

impl JoinedLine<'_> {
    fn column_at(&self, offset: usize) -> Option<ColumnPosition> {
        let offset = offset - self.start;
        if offset >= self.line.text.len() {
            return Some(self.line.end_column());
        }
        self.line.column_at(offset)
    }
}
