use super::row::Row;
use crate::types::{FileDiff, LineCount};

impl FileDiff {
    /// A blank row or one like `});` says nothing on its own, so it follows the code around it.
    pub(super) fn follow_neighbors(&self, rows: &[Row], reflowed: &mut [bool]) {
        let words: Vec<bool> = rows
            .iter()
            .map(|row| row.line(self).text().contains(char::is_alphanumeric))
            .collect();
        let joined = |a: usize, b: usize| {
            rows[a]
                .diff_line_position
                .checked_add(LineCount::from_len(b - a))
                == Some(rows[b].diff_line_position)
        };
        for r in 0..rows.len() {
            if !reflowed[r] || words[r] {
                continue;
            }
            let same_side = |&n: &usize| rows[n].side == rows[r].side;
            let before = (0..r)
                .rev()
                .take_while(|&n| joined(n, r))
                .filter(same_side)
                .find(|&n| words[n] || !reflowed[n]);
            let after = (r + 1..rows.len())
                .take_while(|&n| joined(r, n))
                .filter(same_side)
                .find(|&n| words[n] || !reflowed[n]);
            let mut neighbors = [before, after].into_iter().flatten().map(|n| reflowed[n]);
            reflowed[r] = if rows[r].atoms.is_empty() {
                (before.is_some() || after.is_some()) && neighbors.all(|n| n)
            } else {
                neighbors.any(|n| n)
            };
        }
    }
}
