use crate::side_by_side::SideBySideRow;
use crate::types::{ColumnCount, ColumnSpan, DiffLine, FilePosition, LinePosition};

/// One visual row of a unified diff, whose columns count display cells.
#[derive(Debug, Clone)]
pub struct WrappedDiffLine {
    /// The display line this row is part of.
    pub line_position: LinePosition,
    /// How wide the whole display line is.
    pub line_columns: ColumnCount,
    pub columns: ColumnSpan,
    pub line: DiffLine,
}

impl WrappedDiffLine {
    pub fn start(&self) -> FilePosition {
        FilePosition::new(self.line_position, self.columns.start())
    }
}

/// Per-side wrap geometry for one visual row of a side-by-side diff.
#[derive(Debug, Clone)]
pub struct WrappedSide {
    /// How wide this side of the whole row is.
    pub line_columns: ColumnCount,
    pub columns: ColumnSpan,
}

impl WrappedSide {
    /// A side that fits on one visual row.
    pub(super) fn whole(line_columns: ColumnCount) -> Self {
        Self {
            line_columns,
            columns: ColumnSpan::from_indexes(0..line_columns.to_usize()),
        }
    }
}

#[derive(Debug, Clone)]
pub struct WrappedSbsRow {
    /// The side-by-side row this row is part of, counted like a line.
    pub row_position: LinePosition,
    pub old: WrappedSide,
    pub new: WrappedSide,
    pub row: SideBySideRow,
}
