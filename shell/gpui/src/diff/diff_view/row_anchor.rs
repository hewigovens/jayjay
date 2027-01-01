use std::sync::Arc;

use gpui::{UniformListScrollHandle, point, px};
use jayjay_core::diff::{FileDiff, LinePosition, WrappedDiffLine};

use super::rows::{DiffRenderRow, DiffRenderRows};
use super::wrap_cache::CachedSbsRows;

#[derive(Clone)]
pub(crate) enum VisibleRows {
    Unified {
        diff: Arc<FileDiff>,
        lines: Arc<Vec<WrappedDiffLine>>,
        rendered: Arc<DiffRenderRows>,
    },
    SideBySide {
        diff: Arc<FileDiff>,
        rows: Arc<CachedSbsRows>,
    },
}

/// A source line and how far into its wrapped rows the view was, which survives reflow when the code font changes.
pub(crate) struct RowAnchor {
    diff: Arc<FileDiff>,
    source: LinePosition,
    position: f32,
}

impl VisibleRows {
    fn diff(&self) -> &Arc<FileDiff> {
        match self {
            Self::Unified { diff, .. } | Self::SideBySide { diff, .. } => diff,
        }
    }

    pub(super) fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Unified {
                    lines, rendered, ..
                },
                Self::Unified {
                    lines: other_lines,
                    rendered: other_rendered,
                    ..
                },
            ) => Arc::ptr_eq(lines, other_lines) && Arc::ptr_eq(rendered, other_rendered),
            (Self::SideBySide { rows, .. }, Self::SideBySide { rows: other, .. }) => {
                Arc::ptr_eq(rows, other)
            }
            _ => false,
        }
    }

    /// Note rows belong to the line above them.
    fn sources(&self) -> Vec<LinePosition> {
        match self {
            Self::Unified {
                lines, rendered, ..
            } => {
                let mut source = LinePosition::START;
                rendered
                    .rows
                    .iter()
                    .map(|row| {
                        if let DiffRenderRow::Line(ix) = row {
                            source = lines[*ix].line_position;
                        }
                        source
                    })
                    .collect()
            }
            Self::SideBySide { rows, .. } => rows.iter().map(|row| row.row_position).collect(),
        }
    }

    /// `row` is fractional so a partly scrolled row keeps its offset.
    pub(crate) fn anchor(&self, row: f32) -> Option<RowAnchor> {
        let sources = self.sources();
        let source = *sources.get(row as usize)?;
        let (start, len) = source_rows(&sources, source)?;
        Some(RowAnchor {
            diff: self.diff().clone(),
            source,
            position: (row - start as f32) / len as f32,
        })
    }

    pub(crate) fn row(&self, anchor: &RowAnchor) -> Option<f32> {
        if !Arc::ptr_eq(self.diff(), &anchor.diff) {
            return None;
        }
        let (start, len) = source_rows(&self.sources(), anchor.source)?;
        Some(start as f32 + anchor.position * len as f32)
    }
}

fn source_rows(sources: &[LinePosition], source: LinePosition) -> Option<(usize, usize)> {
    let start = sources.iter().position(|&s| s == source)?;
    let len = sources[start..]
        .iter()
        .take_while(|&&s| s == source)
        .count();
    Some((start, len))
}

pub(super) fn scroll_to_row(scroll: &UniformListScrollHandle, row: f32, row_height: f32) {
    let base = scroll.0.borrow().base_handle.clone();
    base.set_offset(point(base.offset().x, px(-row * row_height)));
}
