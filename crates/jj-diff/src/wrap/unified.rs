use super::chunks::{line_columns, side_chunks_after_first};
use super::cols::cols_for;
use super::types::WrappedDiffLine;
use crate::types::{ColumnCount, ColumnSpan, DiffLine, DiffSpanStyle, FilePosition, LinePosition};

/// Wrap unified lines into visual rows. Continuation rows share `line_position`, start
/// past the first column, and carry no line numbers. `cols` counts display cells, so
/// wide glyphs wrap at the pane edge. `moved_label_cols` reserves the shell-measured jump-label width on a moved block's first row; pass zero when no labels are rendered.
#[cfg_attr(feature = "hotpath", hotpath::measure)]
pub fn wrap_diff_lines(
    lines: &[DiffLine],
    cols: ColumnCount,
    moved_label_cols: ColumnCount,
) -> Vec<WrappedDiffLine> {
    let cols = cols.max(ColumnCount::ONE);
    let mut wrapped = Vec::new();
    for (line_position, line) in LinePosition::all().zip(lines) {
        let line_columns = line_columns(line);
        let first_cols = cols_for(line.moved, cols, moved_label_cols);
        if line.style == DiffSpanStyle::Separator || line_columns <= first_cols {
            wrapped.push(WrappedDiffLine {
                line_position,
                line_columns,
                columns: ColumnSpan::from_indexes(0..line_columns.to_usize()),
                line: line.clone(),
            });
            continue;
        }

        let chunks = side_chunks_after_first(&line.spans, first_cols, cols);
        let last_ix = chunks.len() - 1;
        for (visual_ix, chunk) in chunks.into_iter().enumerate() {
            wrapped.push(WrappedDiffLine {
                line_position,
                line_columns,
                columns: chunk.columns,
                line: DiffLine {
                    old_line_position: (visual_ix == 0).then_some(line.old_line_position).flatten(),
                    new_line_position: (visual_ix == 0).then_some(line.new_line_position).flatten(),
                    style: line.style,
                    spans: chunk.spans,
                    conflict_kind: line.conflict_kind,
                    no_eof_newline: line.no_eof_newline && visual_ix == last_ix,
                    context_region: None,
                    moved: line.moved,
                    reflowed: line.reflowed,
                },
            });
        }
    }
    wrapped
}

/// The wrapped row showing `position` in the display lines, or its line's own index when it has none.
/// O(log N) via `partition_point`: `wrap_diff_lines` emits rows in line and column order.
pub fn visual_index_for_line(wrapped: &[WrappedDiffLine], position: FilePosition) -> usize {
    let after = wrapped.partition_point(|row| row.start() <= position);
    match after.checked_sub(1) {
        Some(index) if wrapped[index].line_position == position.line() => index,
        _ => position.line().index() as usize,
    }
}
