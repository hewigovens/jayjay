use std::ops::Range;
use std::sync::Arc;

use jayjay_core::diff::side_by_side::RowSide;
use jayjay_core::diff::{
    ConflictLineKind, DiffSpan, DiffSpanStyle, WrappedDiffLine, WrappedSbsRow, find_name, symbol_at,
};

use super::wrap_cache::CachedSbsRows;
use crate::diff::SbsSide;
use crate::diff::selection::{cells_at_utf16, utf16_at_cell};

/// A line of a file as one side of a diff numbers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SourceLine {
    /// A removed line, which only the old version has.
    Old(u32),
    New(u32),
}

impl SourceLine {
    pub(crate) fn new_line(self) -> Option<u32> {
        match self {
            Self::Old(_) => None,
            Self::New(line) => Some(line),
        }
    }
}

/// Where a line sits in a diff, by the index and side a `DiffSelection` uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LinePosition {
    pub(crate) ix: usize,
    pub(crate) side: SbsSide,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PointedName {
    /// With the type, module or variable written before it.
    pub(crate) symbol: String,
    pub(crate) name: String,
    /// The bare name's display cells.
    pub(crate) cols: Range<usize>,
    pub(crate) line: SourceLine,
}

/// The wrapped rows a diff body shows, which put a source line back together.
#[derive(Clone)]
pub(crate) enum SourceRows {
    Unified(Arc<Vec<WrappedDiffLine>>),
    SideBySide(Arc<CachedSbsRows>),
}

impl SourceRows {
    fn side(row: &WrappedSbsRow, side: SbsSide) -> &RowSide {
        if side == SbsSide::Old {
            &row.row.old
        } else {
            &row.row.new
        }
    }

    fn spans(&self, at: LinePosition) -> Vec<DiffSpan> {
        let ix = at.ix as u32;
        match self {
            Self::Unified(lines) => lines[lines.partition_point(|line| line.line_ix < ix)..]
                .iter()
                .take_while(|line| line.line_ix == ix)
                .flat_map(|line| line.line.spans.iter().cloned())
                .collect(),
            Self::SideBySide(rows) => rows[rows.partition_point(|row| row.row_ix < ix)..]
                .iter()
                .take_while(|row| row.row_ix == ix)
                .flat_map(|row| Self::side(row, at.side).spans.iter().cloned())
                .collect(),
        }
    }

    pub(crate) fn text(&self, at: LinePosition) -> String {
        text_of(&self.spans(at))
    }

    fn source_line(&self, at: LinePosition) -> Option<SourceLine> {
        let ix = at.ix as u32;
        match self {
            Self::Unified(lines) => {
                let line = lines.get(lines.partition_point(|line| line.line_ix < ix))?;
                unified_source_line(line)
            }
            Self::SideBySide(rows) => {
                let row = rows.get(rows.partition_point(|row| row.row_ix < ix))?;
                side_source_line(row, at.side)
            }
        }
    }

    /// The name at display cell `col`, or `None` over anything that names nothing.
    pub(crate) fn name_at(&self, at: LinePosition, col: usize) -> Option<PointedName> {
        let line = self.source_line(at)?;
        let spans = self.spans(at);
        let text = text_of(&spans);
        let symbol = symbol_at(&spans, utf16_at_cell(&text, col)?)?;
        let units = symbol.start as usize..(symbol.start + symbol.length) as usize;
        Some(PointedName {
            name: String::from_utf16_lossy(&text.encode_utf16().collect::<Vec<_>>()[units.clone()]),
            cols: cells_at_utf16(&text, units),
            symbol: symbol.name,
            line,
        })
    }

    pub(crate) fn position(&self, line: SourceLine) -> Option<LinePosition> {
        match self {
            Self::Unified(lines) => lines
                .iter()
                .find(|row| row.col_start == 0 && unified_source_line(row) == Some(line))
                .map(|row| LinePosition {
                    ix: row.line_ix as usize,
                    side: SbsSide::Unified,
                }),
            Self::SideBySide(rows) => {
                let side = match line {
                    SourceLine::Old(_) => SbsSide::Old,
                    SourceLine::New(_) => SbsSide::New,
                };
                rows.iter()
                    .find(|row| side_source_line(row, side) == Some(line))
                    .map(|row| LinePosition {
                        ix: row.row_ix as usize,
                        side,
                    })
            }
        }
    }

    /// The display cells of the first place `name` stands on its own in a line.
    pub(crate) fn cols_of(&self, at: LinePosition, name: &str) -> Option<Range<usize>> {
        let spans = self.spans(at);
        let text = text_of(&spans);
        let found = find_name(&spans, name)?;
        let units = found.start as usize..(found.start + found.length) as usize;
        Some(cells_at_utf16(&text, units))
    }
}

fn text_of(spans: &[DiffSpan]) -> String {
    spans.iter().map(|span| span.text.as_str()).collect()
}

fn unified_source_line(row: &WrappedDiffLine) -> Option<SourceLine> {
    let line = &row.line;
    if line.conflict_kind != ConflictLineKind::None {
        return None;
    }
    if line.style == DiffSpanStyle::Removed {
        line.old_line_no.map(SourceLine::Old)
    } else {
        line.new_line_no.map(SourceLine::New)
    }
}

fn side_source_line(row: &WrappedSbsRow, side: SbsSide) -> Option<SourceLine> {
    let shown = SourceRows::side(row, side);
    if shown.conflict_kind != ConflictLineKind::None {
        return None;
    }
    if shown.style == DiffSpanStyle::Removed {
        shown.line_no.parse().ok().map(SourceLine::Old)
    } else {
        row.row.new.line_no.parse().ok().map(SourceLine::New)
    }
}
