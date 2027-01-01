//! Per-window cache for wrapped diff lines, keyed on (`Arc<FileDiff>` identity, wrap cols); retaining the source Arc makes pointer identity stable and avoids re-wrapping (which deep-clones every `DiffLine`) on every mouse-move during a drag.

use std::cell::OnceCell;
use std::ops::Deref;
use std::sync::Arc;

use gpui::{App, Pixels, WindowTextSystem, px};
use jayjay_core::FileSizeFormatter;
use jayjay_core::diff::side_by_side::SideBySideRow;
use jayjay_core::diff::{
    ColumnCount, DiffLine, DiffSpanStyle, FileDiff, LinePosition, WrappedDiffLine, WrappedSbsRow,
    build_diff_display_lines, build_side_by_side_rows, sbs_line_to_row, wrap_diff_lines,
    wrap_sbs_rows,
};
use jayjay_review::ReviewNoteStatus;

use super::moved_label::{label_font_size, label_text, label_width};
use super::review_row_map::ReviewRowMap;
use super::row_anchor::{RowAnchor, VisibleRows};
use super::rows::{DiffRenderRows, build_diff_render_rows, notes_fingerprint};
use crate::app::{fonts, theme::theme};
use crate::diff::SbsSide;
use crate::diff::find_highlights::{FindHighlights, FindRowMatch};

#[derive(Default)]
pub(crate) struct DiffWrapCache {
    file_size_formatter: OnceCell<FileSizeFormatter>,
    display: Option<DisplayEntry>,
    unified: Option<UnifiedEntry>,
    sbs: Option<SbsEntry>,
    rows: Option<RowsEntry>,
    review: Option<ReviewEntry>,
    visible: Option<VisibleRows>,
    /// With the rows the pin last followed.
    pinned: Option<(RowAnchor, VisibleRows)>,
    moved_label: Option<MovedLabelMeasure>,
}

struct MovedLabelMeasure {
    diff: Arc<FileDiff>,
    family: String,
    size: Pixels,
    advance: Pixels,
    cols: ColumnCount,
}

struct ReviewEntry {
    diff: Arc<FileDiff>,
    rows: Arc<ReviewRowMap>,
}

struct DisplayEntry {
    diff: Arc<FileDiff>,
    lines: Arc<Vec<DiffLine>>,
}

struct UnifiedEntry {
    diff: Arc<FileDiff>,
    cols: ColumnCount,
    lines: Arc<Vec<WrappedDiffLine>>,
    label_cols: ColumnCount,
}

struct SbsEntry {
    diff: Arc<FileDiff>,
    // Unwrapped rows for `diff`, kept so a width change only rewraps.
    source_rows: Arc<Vec<SideBySideRow>>,
    old_cols: ColumnCount,
    new_cols: ColumnCount,
    rows: Arc<CachedSbsRows>,
    label_cols: ColumnCount,
}

/// The display line a source row shows on each side; a padded side and a separator show none.
#[derive(Clone, Copy, Default)]
struct RowDisplayLines {
    old: Option<LinePosition>,
    new: Option<LinePosition>,
}

pub(crate) struct CachedSbsRows {
    rows: Vec<WrappedSbsRow>,
    /// Per source row.
    display_lines: Arc<Vec<RowDisplayLines>>,
}

impl CachedSbsRows {
    pub(crate) fn display_line(&self, ix: usize, side: SbsSide) -> Option<LinePosition> {
        let row = self.rows.get(ix)?.row_position;
        let lines = self.display_lines.get(row.index() as usize)?;
        match side {
            SbsSide::Old => lines.old,
            SbsSide::New => lines.new,
            SbsSide::Unified => None,
        }
    }

    /// The parts of matches that one pane of a visual row shows.
    pub(crate) fn find_matches(
        &self,
        ix: usize,
        side: SbsSide,
        find: &FindHighlights,
    ) -> Vec<FindRowMatch> {
        let Some(row) = self.rows.get(ix) else {
            return Vec::new();
        };
        let columns = match side {
            SbsSide::Old => row.old.columns,
            _ => row.new.columns,
        };
        let (line, side) = if row.row.full_width {
            // Both panes continue one line, which may be in only one version.
            let line = self
                .display_line(ix, SbsSide::New)
                .or_else(|| self.display_line(ix, SbsSide::Old));
            (line, SbsSide::Unified)
        } else {
            (self.display_line(ix, side), side)
        };
        line.map_or_else(Vec::new, |line| find.in_row(line, side, columns))
    }
}

impl Deref for CachedSbsRows {
    type Target = [WrappedSbsRow];

    fn deref(&self) -> &Self::Target {
        &self.rows
    }
}

/// Keyed on (diff identity, cols, notes fingerprint); the fingerprint must change on both in-process mutations and external disk reloads that flip a note's reconciled status, which a local generation counter would miss.
struct RowsEntry {
    diff: Arc<FileDiff>,
    cols: ColumnCount,
    notes_fingerprint: u64,
    rows: Arc<DiffRenderRows>,
    label_cols: ColumnCount,
}

impl DiffWrapCache {
    pub(crate) fn moved_label_cols(&mut self, fd: &Arc<FileDiff>, cx: &App) -> ColumnCount {
        let family = fonts::interface();
        let size = label_font_size(theme(cx));
        let advance = fonts::mono_advance(cx, px(theme(cx).code_font_size()));
        if let Some(entry) = &self.moved_label
            && Arc::ptr_eq(&entry.diff, fd)
            && entry.family == family
            && entry.size == size
            && entry.advance == advance
        {
            return entry.cols;
        }
        let text_system = WindowTextSystem::new(cx.text_system().clone());
        let width = fd
            .lines
            .iter()
            .filter_map(|line| {
                let moved = line.moved.filter(|moved| moved.starts_block)?;
                Some(label_width(
                    &label_text(moved, line.style),
                    size,
                    theme(cx),
                    &text_system,
                ))
            })
            .max()
            .unwrap_or(px(0.));
        let cols = ColumnCount::new((f32::from(width) / f32::from(advance)).ceil() as u32);
        self.moved_label = Some(MovedLabelMeasure {
            diff: fd.clone(),
            family,
            size,
            advance,
            cols,
        });
        cols
    }

    fn file_size_formatter(&self) -> &FileSizeFormatter {
        self.file_size_formatter
            .get_or_init(|| FileSizeFormatter::new(&crate::platform::numeric_locale()))
    }

    /// Records the rows a diff body is showing; returns the row to scroll to while a pinned source line follows a reflow. The pin lasts until a render repeats the rows it last followed, since a font change wraps them again a frame later, once the gutter has its new width.
    pub(crate) fn show(&mut self, rows: VisibleRows) -> Option<f32> {
        let row = match self.pinned.take() {
            Some((anchor, followed)) if !followed.same(&rows) => {
                let row = rows.row(&anchor);
                self.pinned = Some((anchor, rows.clone()));
                row
            }
            _ => None,
        };
        self.visible = Some(rows);
        row
    }

    pub(crate) fn hide(&mut self) {
        self.visible = None;
    }

    pub(crate) fn pin_row(&mut self, row: f32) {
        self.pinned = self
            .visible
            .as_ref()
            .and_then(|rows| Some((rows.anchor(row)?, rows.clone())));
    }

    pub(crate) fn review_rows(&mut self, fd: &Arc<FileDiff>) -> Arc<ReviewRowMap> {
        if let Some(entry) = &self.review
            && Arc::ptr_eq(&entry.diff, fd)
        {
            return entry.rows.clone();
        }
        let rows = Arc::new(ReviewRowMap::new(fd));
        self.review = Some(ReviewEntry {
            diff: fd.clone(),
            rows: rows.clone(),
        });
        rows
    }

    pub(crate) fn unified(
        &mut self,
        fd: &Arc<FileDiff>,
        cols: ColumnCount,
        label_cols: ColumnCount,
    ) -> Arc<Vec<WrappedDiffLine>> {
        if let Some(entry) = &self.unified
            && Arc::ptr_eq(&entry.diff, fd)
            && entry.cols == cols
            && entry.label_cols == label_cols
        {
            return entry.lines.clone();
        }
        let display_lines = self.display_lines(fd);
        let lines = Arc::new(wrap_diff_lines(&display_lines, cols, label_cols));
        self.unified = Some(UnifiedEntry {
            diff: fd.clone(),
            cols,
            lines: lines.clone(),
            label_cols,
        });
        lines
    }

    /// The lines of `fd` as shown, which wrapped rows and find matches index.
    pub(crate) fn display_lines(&mut self, fd: &Arc<FileDiff>) -> Arc<Vec<DiffLine>> {
        if let Some(entry) = &self.display
            && Arc::ptr_eq(&entry.diff, fd)
        {
            return entry.lines.clone();
        }
        let mut lines = build_diff_display_lines(&fd.lines);
        for line in &mut lines {
            self.file_size_formatter()
                .localize_binary_spans(&mut line.spans);
        }
        let lines = Arc::new(lines);
        self.display = Some(DisplayEntry {
            diff: fd.clone(),
            lines: lines.clone(),
        });
        lines
    }

    /// Row list for `fd`'s unified rendering at `cols`, given notes already filtered to this hunk (see `RepoWindow::notes_for_selected_hunk`); reuses the same `unified` entry so `Line` row indices match the `Arc<Vec<WrappedDiffLine>>` callers separately fetch via `unified`.
    pub(crate) fn rows(
        &mut self,
        fd: &Arc<FileDiff>,
        cols: ColumnCount,
        notes: &[ReviewNoteStatus],
        label_cols: ColumnCount,
    ) -> Arc<DiffRenderRows> {
        let fingerprint = notes_fingerprint(notes);
        if let Some(entry) = &self.rows
            && Arc::ptr_eq(&entry.diff, fd)
            && entry.cols == cols
            && entry.label_cols == label_cols
            && entry.notes_fingerprint == fingerprint
        {
            return entry.rows.clone();
        }
        let wrapped = self.unified(fd, cols, label_cols);
        let display_lines = self.display_lines(fd);
        let rendered = Arc::new(build_diff_render_rows(
            &wrapped,
            &display_lines,
            notes,
            cols,
        ));
        self.rows = Some(RowsEntry {
            diff: fd.clone(),
            cols,
            notes_fingerprint: fingerprint,
            label_cols,
            rows: rendered.clone(),
        });
        rendered
    }

    pub(crate) fn side_by_side(
        &mut self,
        fd: &Arc<FileDiff>,
        old_cols: ColumnCount,
        new_cols: ColumnCount,
        label_cols: ColumnCount,
    ) -> Arc<CachedSbsRows> {
        if let Some(entry) = &self.sbs
            && Arc::ptr_eq(&entry.diff, fd)
            && entry.old_cols == old_cols
            && entry.new_cols == new_cols
            && entry.label_cols == label_cols
        {
            return entry.rows.clone();
        }
        let (source_rows, display_lines) = match self.sbs.as_ref() {
            Some(entry) if Arc::ptr_eq(&entry.diff, fd) => {
                (entry.source_rows.clone(), entry.rows.display_lines.clone())
            }
            _ => self.side_by_side_source(fd),
        };
        let rows = Arc::new(CachedSbsRows {
            rows: wrap_sbs_rows(&source_rows, old_cols, new_cols, label_cols),
            display_lines,
        });
        self.sbs = Some(SbsEntry {
            diff: fd.clone(),
            source_rows,
            old_cols,
            new_cols,
            label_cols,
            rows: rows.clone(),
        });
        rows
    }

    fn side_by_side_source(
        &mut self,
        fd: &Arc<FileDiff>,
    ) -> (Arc<Vec<SideBySideRow>>, Arc<Vec<RowDisplayLines>>) {
        let mut rows = build_side_by_side_rows(&fd.lines);
        for row in &mut rows {
            self.file_size_formatter()
                .localize_binary_spans(&mut row.old.spans);
            self.file_size_formatter()
                .localize_binary_spans(&mut row.new.spans);
        }
        let mut row_lines = vec![RowDisplayLines::default(); rows.len()];
        let display_lines = self.display_lines(fd);
        for ((display_line, line), row) in LinePosition::all()
            .zip(display_lines.iter())
            .zip(sbs_line_to_row(&fd.lines))
        {
            let row = &mut row_lines[row.index() as usize];
            if !matches!(line.style, DiffSpanStyle::Added | DiffSpanStyle::Separator) {
                row.old = Some(display_line);
            }
            if !matches!(
                line.style,
                DiffSpanStyle::Removed | DiffSpanStyle::Separator
            ) {
                row.new = Some(display_line);
            }
        }
        (Arc::new(rows), Arc::new(row_lines))
    }
}

#[cfg(test)]
mod tests;
