use std::collections::HashSet;

use super::row::Row;
use crate::types::LineSpan;

/// Both copies of a shorter or closer block are easy to see without a label.
const MIN_LABELED_ROWS: u32 = 3;
const MIN_ROWS_TO_COPY: usize = 10;

pub(super) fn distant_blocks(
    rows: &[Row],
    reflowed: &[bool],
    pairs: impl Iterator<Item = [usize; 2]>,
) -> Vec<[LineSpan; 2]> {
    let mut dimmed = [HashSet::new(), HashSet::new()];
    for (row, _) in rows.iter().zip(reflowed).filter(|(_, r)| **r) {
        dimmed[row.side].insert(row.number);
    }
    let mut blocks: Vec<[[usize; 2]; 2]> = Vec::new();
    for pair in pairs {
        let extends = |&[_, last]: &[[usize; 2]; 2]| {
            (0..2).all(|s| {
                let (last, next) = (rows[last[s]].number, rows[pair[s]].number);
                last <= next && (last + 1..next).all(|number| dimmed[s].contains(&number))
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
        .filter(|[[old, new], _]| shown[*old].abs_diff(shown[*new]) >= MIN_ROWS_TO_COPY)
        .map(|[first, last]| {
            [0, 1].map(|s| LineSpan {
                start: rows[first[s]].number,
                count: rows[last[s]].number - rows[first[s]].number + 1,
            })
        })
        .filter(|lines| lines.iter().all(|span| span.count >= MIN_LABELED_ROWS))
        .collect()
}

/// The unified view shows the removed rows of a block before the added ones.
fn unified_positions(rows: &[Row]) -> Vec<usize> {
    let mut shown = vec![0; rows.len()];
    let mut first = 0;
    for block in rows.chunk_by(Row::is_followed_by) {
        let mut order: Vec<usize> = (first..first + block.len()).collect();
        order.sort_by_key(|&r| rows[r].side);
        for (offset, r) in order.into_iter().enumerate() {
            shown[r] = rows[first].index + offset;
        }
        first += block.len();
    }
    shown
}
