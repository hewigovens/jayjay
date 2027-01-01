use std::ops::Range;

use super::chunks::{SpanChunk, side_chunks, side_chunks_after_first, spans_columns};
use super::cols::cols_for;
use super::grapheme_cell::GraphemeCell;
use super::types::{WrappedSbsRow, WrappedSide};
use crate::conflicts::{build_diff_display_items, build_diff_display_lines};
use crate::side_by_side::{RowSide, SideBySideRow};
use crate::types::{
    ColumnCount, ColumnPosition, ColumnSpan, ConflictLineKind, DiffDisplayItem, DiffLine, DiffSide,
    DiffSpan, DiffSpanStyle, FilePosition, LinePosition, LineSpan,
};

/// Wrap SBS rows, padding the shorter side so both panes advance in lock-step. `moved_label_cols` reserves the shell-measured jump-label width; pass zero when no labels are rendered.
#[cfg_attr(feature = "hotpath", hotpath::measure)]
pub fn wrap_sbs_rows(
    rows: &[SideBySideRow],
    old_cols: ColumnCount,
    new_cols: ColumnCount,
    moved_label_cols: ColumnCount,
) -> Vec<WrappedSbsRow> {
    let old_cols = old_cols.max(ColumnCount::ONE);
    let new_cols = new_cols.max(ColumnCount::ONE);
    let mut wrapped = Vec::new();

    for (row_position, row) in LinePosition::all().zip(rows) {
        if row.old.style == DiffSpanStyle::Separator {
            wrapped.push(WrappedSbsRow {
                row_position,
                old: WrappedSide::whole(spans_columns(&row.old.spans)),
                new: WrappedSide::whole(spans_columns(&row.new.spans)),
                row: row.clone(),
            });
            continue;
        }

        if row.full_width {
            wrap_full_width_row(row_position, row, old_cols, new_cols, &mut wrapped);
            continue;
        }

        let old_chunks = side_chunks_after_first(
            &row.old.spans,
            cols_for(row.old.moved, old_cols, moved_label_cols),
            old_cols,
        );
        let new_chunks = side_chunks_after_first(
            &row.new.spans,
            cols_for(row.new.moved, new_cols, moved_label_cols),
            new_cols,
        );
        let old_line_columns = chunks_columns(&old_chunks);
        let new_line_columns = chunks_columns(&new_chunks);
        let visual_count = old_chunks.len().max(new_chunks.len());
        let mut old_chunks = old_chunks.into_iter();
        let mut new_chunks = new_chunks.into_iter();
        for visual_ix in 0..visual_count {
            let old = old_chunks.next().unwrap_or_default();
            let new = new_chunks.next().unwrap_or_default();
            wrapped.push(WrappedSbsRow {
                row_position,
                old: WrappedSide {
                    line_columns: old_line_columns,
                    columns: old.columns,
                },
                new: WrappedSide {
                    line_columns: new_line_columns,
                    columns: new.columns,
                },
                row: SideBySideRow {
                    old: continuation_side(&row.old, visual_ix, old.spans),
                    new: continuation_side(&row.new, visual_ix, new.spans),
                    full_width: false,
                    context_region: row.context_region,
                },
            });
        }
    }

    wrapped
}

/// The wrapped row showing `position` on `side`, whose line is the source row, or that row's own index when it has none.
/// O(log N) to the row via `partition_point`: `wrap_sbs_rows` emits rows in order.
pub fn visual_index_for_sbs_row(
    wrapped: &[WrappedSbsRow],
    position: FilePosition,
    side: DiffSide,
) -> usize {
    let first = wrapped.partition_point(|row| row.row_position < position.line());
    let continuations = wrapped[first..]
        .iter()
        .take_while(|row| row.row_position == position.line())
        .skip(1)
        .take_while(|row| {
            let side = match side {
                // A full-width row starts in the old pane, whichever version its line is in.
                _ if row.row.full_width => &row.old,
                DiffSide::Old => &row.old,
                DiffSide::New => &row.new,
            };
            // Rows that only pad this side start over at column zero.
            side.columns.start() > ColumnPosition::START
                && side.columns.start() <= position.column()
        });
    match wrapped.get(first) {
        Some(row) if row.row_position == position.line() => first + continuations.count(),
        _ => position.line().index() as usize,
    }
}

/// Map each post-conflict-projection display line to the `SideBySideRow` that consumes it; the returned vector is indexed by `build_diff_display_lines(lines)`, not the raw input slice.
pub fn sbs_line_to_row(lines: &[DiffLine]) -> Vec<LinePosition> {
    let display_lines = build_diff_display_lines(lines);
    let lines = display_lines.as_slice();
    let mut map = vec![LinePosition::START; lines.len()];
    let mut rows = LinePosition::all();
    for item in build_diff_display_items(lines) {
        match item {
            DiffDisplayItem::Lines { span } => {
                map_regular_lines(lines, span, &mut map, &mut rows);
            }
            DiffDisplayItem::ConflictBlock { block } => {
                assign_rows(&mut map[block.lines.indexes()], &mut rows);
            }
        }
    }
    map
}

fn assign_rows(lines: &mut [LinePosition], rows: &mut impl Iterator<Item = LinePosition>) {
    for (line, row) in lines.iter_mut().zip(rows) {
        *line = row;
    }
}

fn map_regular_lines(
    lines: &[DiffLine],
    span: LineSpan,
    map: &mut [LinePosition],
    rows: &mut impl Iterator<Item = LinePosition>,
) {
    let Range { start: mut i, end } = span.indexes();
    while i < end {
        if lines[i].conflict_kind != ConflictLineKind::None {
            assign_rows(&mut map[i..=i], rows);
            i += 1;
            continue;
        }
        match lines[i].style {
            DiffSpanStyle::Context | DiffSpanStyle::Separator => {
                assign_rows(&mut map[i..=i], rows);
                i += 1;
            }
            // Mirrors the wildcard skip in `build_side_by_side_rows`.
            DiffSpanStyle::Unchanged => {
                i += 1;
            }
            DiffSpanStyle::Removed => {
                let rem_start = i;
                while i < end && lines[i].style == DiffSpanStyle::Removed {
                    i += 1;
                }
                let removed = rem_start..i;
                let add_start = i;
                while i < end && lines[i].style == DiffSpanStyle::Added {
                    i += 1;
                }
                let added = add_start..i;
                let pairs: Vec<_> = rows.take(removed.len().max(added.len())).collect();
                assign_rows(&mut map[removed], &mut pairs.iter().copied());
                assign_rows(&mut map[added], &mut pairs.iter().copied());
            }
            DiffSpanStyle::Added => {
                assign_rows(&mut map[i..=i], rows);
                i += 1;
            }
        }
    }
}

/// Per-side payload for one visual row: keep `line_position` only on the first row;
/// continuation rows have none but the same style.
fn continuation_side(
    source: &RowSide,
    visual_ix: usize,
    spans: Vec<crate::types::DiffSpan>,
) -> RowSide {
    RowSide {
        line_position: source.line_position.filter(|_| visual_ix == 0),
        spans,
        style: source.style,
        conflict_kind: source.conflict_kind,
        moved: source.moved,
        reflowed: source.reflowed,
    }
}

fn wrap_full_width_row(
    row_position: LinePosition,
    row: &SideBySideRow,
    old_cols: ColumnCount,
    new_cols: ColumnCount,
    wrapped: &mut Vec<WrappedSbsRow>,
) {
    let source = full_width_source(row);
    let line_columns = spans_columns(&source.spans);
    let cols = old_cols.saturating_add(new_cols);
    let chunks = side_chunks(&source.spans, cols);
    for chunk in chunks {
        let (old_columns, _) = chunk.columns.split_at(old_cols);
        let old_spans = spans_within(&source.spans, old_columns);
        // A wide glyph across the boundary is drawn whole in the old pane, so the new one starts after it.
        let (old_columns, new_columns) = chunk.columns.split_at(spans_columns(&old_spans));
        let new_spans = spans_within(&source.spans, new_columns);
        wrapped.push(WrappedSbsRow {
            row_position,
            old: WrappedSide {
                line_columns,
                columns: old_columns,
            },
            new: WrappedSide {
                line_columns,
                columns: new_columns,
            },
            row: SideBySideRow {
                old: full_width_side(source, old_spans),
                new: full_width_side(source, new_spans),
                full_width: true,
                context_region: None,
            },
        });
    }
}

fn full_width_source(row: &SideBySideRow) -> &RowSide {
    if row.new.conflict_kind != ConflictLineKind::None || !row.new.spans.is_empty() {
        &row.new
    } else {
        &row.old
    }
}

fn full_width_side(source: &RowSide, spans: Vec<DiffSpan>) -> RowSide {
    RowSide {
        line_position: None,
        spans,
        style: source.style,
        conflict_kind: source.conflict_kind,
        moved: source.moved,
        reflowed: source.reflowed,
    }
}

/// Slice `spans` to the text in `columns`, keeping clusters whole: a
/// straddling glyph is assigned by its first cell so the two sides never split it.
fn spans_within(spans: &[DiffSpan], columns: ColumnSpan) -> Vec<DiffSpan> {
    if columns.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::new();
    let mut column = ColumnPosition::START;
    for span in spans {
        let mut text = String::new();
        for cell in GraphemeCell::all_in(&span.text, column) {
            if columns.contains(cell.columns.start()) {
                text.push_str(cell.text);
            }
            column = cell.columns.end();
        }
        if !text.is_empty() {
            out.push(DiffSpan {
                text,
                style: span.style,
                token: span.token,
                tooltip: span.tooltip.clone(),
            });
        }
    }
    out
}

fn chunks_columns(chunks: &[SpanChunk]) -> ColumnCount {
    chunks.iter().map(|chunk| chunk.columns.count()).sum()
}
