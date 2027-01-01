use std::collections::HashSet;

use super::row::Row;
use crate::types::{LineCount, LinePosition, LineSpan};

/// Both copies of a shorter or closer block are easy to see without a label.
const MIN_LABELED_ROWS: LineCount = LineCount::new(3);
const MIN_ROWS_TO_COPY: LineCount = LineCount::new(10);

pub(super) fn distant_blocks(
    rows: &[Row],
    reflowed: &[bool],
    pairs: impl Iterator<Item = [usize; 2]>,
) -> Vec<[LineSpan; 2]> {
    let mut dimmed = [HashSet::new(), HashSet::new()];
    for (row, _) in rows.iter().zip(reflowed).filter(|(_, r)| **r) {
        dimmed[row.side].insert(row.file_line_position);
    }
    let mut blocks: Vec<[[usize; 2]; 2]> = Vec::new();
    for pair in pairs {
        let extends = |&[_, last]: &[[usize; 2]; 2]| {
            (0..2).all(|s| {
                let (last, next) = (
                    rows[last[s]].file_line_position,
                    rows[pair[s]].file_line_position,
                );
                let mut between = (last.index() + 1..next.index()).map(LinePosition::from_index);
                last <= next && between.all(|line| dimmed[s].contains(&line))
            })
        };
        match blocks.last_mut().filter(|block| extends(block)) {
            Some(block) => block[1] = pair,
            None => blocks.push([pair, pair]),
        }
    }
    let shown = unified_positions(rows);
    blocks
        .into_iter()
        .filter(|[[old, new], _]| shown[*old].distance(shown[*new]) >= MIN_ROWS_TO_COPY)
        .map(|[first, last]| {
            [0, 1].map(|s| {
                LineSpan::through(
                    rows[first[s]].file_line_position,
                    rows[last[s]].file_line_position,
                )
            })
        })
        .filter(|lines| lines.iter().all(|span| span.count() >= MIN_LABELED_ROWS))
        .collect()
}

/// The unified view shows the removed rows of a block before the added ones.
fn unified_positions(rows: &[Row]) -> Vec<LinePosition> {
    let mut shown: Vec<_> = rows.iter().map(|row| row.diff_line_position).collect();
    let mut first = 0;
    for block in rows.chunk_by(Row::is_followed_by) {
        let mut order: Vec<usize> = (first..first + block.len()).collect();
        order.sort_by_key(|&r| rows[r].side);
        for (offset, r) in order.into_iter().enumerate() {
            shown[r] = rows[first + offset].diff_line_position;
        }
        first += block.len();
    }
    shown
}
