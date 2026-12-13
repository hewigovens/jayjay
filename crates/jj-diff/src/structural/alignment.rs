use std::array;
use std::ops::Range;

use similar::{DiffOp, capture_diff_slices_deadline};

use super::side::{Instant, Side};
use crate::DIFF_ALGORITHM;

/// The unchanged atoms of one replacement run as `[old, new]` pairs, ascending on both sides.
pub(super) struct Alignment<'a> {
    sides: [&'a Side<'a>; 2],
    run: [Range<usize>; 2],
    pairs: Vec<[usize; 2]>,
}

impl<'a> Alignment<'a> {
    pub(super) fn new(
        sides: [&'a Side<'a>; 2],
        run: [Range<usize>; 2],
        anchors: &[(Range<usize>, Range<usize>)],
        deadline: Instant,
    ) -> Self {
        let [a, b] = run.clone();
        let mut pairs = Vec::new();
        let mut left = a.start;
        let mut right = b.start;
        let start = anchors.partition_point(|(x, y)| x.start < a.start || y.start < b.start);
        for (x, y) in anchors[start..]
            .iter()
            .take_while(|(x, y)| x.end <= a.end && y.end <= b.end)
            .cloned()
            .chain([(a.end..a.end, b.end..b.end)])
        {
            pairs.extend(equal_atoms(
                sides,
                [left..x.start, right..y.start],
                deadline,
            ));
            left = x.end;
            right = y.end;
            pairs.extend(x.zip(y).map(|(x, y)| [x, y]));
        }
        let mut alignment = Self { sides, run, pairs };
        alignment.keep_statements_whole();
        alignment
    }

    /// The changed atoms between unchanged ones, as `[deleted, inserted]`.
    pub(super) fn edits(&self) -> impl Iterator<Item = [Range<usize>; 2]> + '_ {
        (0..=self.pairs.len())
            .map(|k| self.gap(k))
            .filter(|gap| gap.iter().any(|atoms| !atoms.is_empty()))
    }

    /// Lines that keep some of their atoms, ascending.
    pub(super) fn kept_lines(&self, side: usize) -> Vec<usize> {
        let mut lines: Vec<_> = self
            .pairs
            .iter()
            .map(|pair| self.sides[side].line_of(pair[side]))
            .collect();
        lines.dedup();
        lines
    }

    /// For each atom of a side, the atom it matches on the other side.
    pub(super) fn partners(&self) -> [Vec<Option<usize>>; 2] {
        array::from_fn(|s| {
            let mut partners = vec![None; self.sides[s].tree.atoms.len()];
            for pair in &self.pairs {
                partners[pair[s]] = Some(pair[1 - s]);
            }
            partners
        })
    }

    /// Match two neighboring rows with each other unless that loses unchanged atoms, as it would when the statement was rewrapped.
    pub(super) fn keep_rows_together(
        &mut self,
        rows: [Range<usize>; 2],
        deadline: Instant,
    ) -> bool {
        let before = self
            .pairs
            .partition_point(|pair| (0..2).all(|s| pair[s] < rows[s].start));
        let after = self
            .pairs
            .partition_point(|pair| (0..2).any(|s| pair[s] < rows[s].end));
        let own = equal_atoms(self.sides, rows, deadline);
        let keep = own.len() >= after - before;
        if keep {
            self.pairs.splice(before..after, own);
        }
        keep
    }

    /// Repeated tokens like `let` or `);` can match either of two statements. Prefer the match that leaves added or deleted lines whole.
    fn keep_statements_whole(&mut self) {
        for k in 0..=self.pairs.len() {
            let gap = self.gap(k);
            let s = usize::from(gap[1].len() > gap[0].len());
            let edit = gap[s].clone();
            if edit.len() < 2 || gap[0].len() == gap[1].len() {
                continue;
            }
            let side = self.sides[s];
            let mut edit_start = edit.start;
            if !side.starts_line(edit.start)
                && let Some(prefix) =
                    (1..=self.adjacent(k, true)).find(|&n| side.starts_line(edit.start - n))
                && let Some(split) = (edit.start + 1..=edit.end.saturating_sub(prefix))
                    .rev()
                    .find(|&i| side.starts_line(i) && side.repeats(edit.start - prefix, i, prefix))
            {
                for (offset, pair) in self.pairs[k - prefix..k].iter_mut().enumerate() {
                    pair[s] = split + offset;
                }
                edit_start = split + prefix;
            }
            if !side.starts_line(edit.end)
                && let Some(suffix) =
                    (1..=self.adjacent(k, false)).find(|&n| side.starts_line(edit.end + n))
                && let Some(split) = (edit_start + suffix..edit.end)
                    .find(|&i| side.starts_line(i) && side.repeats(i - suffix, edit.end, suffix))
            {
                for (offset, pair) in self.pairs[k..k + suffix].iter_mut().enumerate() {
                    pair[s] = split - suffix + offset;
                }
            }
        }
    }

    fn gap(&self, k: usize) -> [Range<usize>; 2] {
        array::from_fn(|s| {
            let start = k
                .checked_sub(1)
                .map_or(self.run[s].start, |last| self.pairs[last][s] + 1);
            let end = self.pairs.get(k).map_or(self.run[s].end, |pair| pair[s]);
            start..end
        })
    }

    /// How many unchanged atoms directly precede or follow gap `k` without another edit between them.
    fn adjacent(&self, k: usize, preceding: bool) -> usize {
        let joined = |pair: &[[usize; 2]]| (0..2).all(|s| pair[0][s] + 1 == pair[1][s]);
        let pairs = if preceding {
            &self.pairs[..k]
        } else {
            &self.pairs[k..]
        };
        let joins = if preceding {
            pairs
                .windows(2)
                .rev()
                .take_while(|pair| joined(pair))
                .count()
        } else {
            pairs.windows(2).take_while(|pair| joined(pair)).count()
        };
        pairs.len().min(joins + 1)
    }
}

impl Side<'_> {
    fn starts_line(&self, atom: usize) -> bool {
        let atoms = &self.tree.atoms;
        atom == 0
            || atom == atoms.len()
            || self.text[atoms[atom - 1].range.end..atoms[atom].range.start].contains('\n')
    }

    fn repeats(&self, a: usize, b: usize, len: usize) -> bool {
        self.keys(a..a + len).eq(self.keys(b..b + len))
    }
}

fn equal_atoms(
    sides: [&Side<'_>; 2],
    atoms: [Range<usize>; 2],
    deadline: Instant,
) -> Vec<[usize; 2]> {
    let [old, new] = array::from_fn(|s| sides[s].keys(atoms[s].clone()).collect::<Vec<_>>());
    #[cfg(not(target_family = "wasm"))]
    let limit = Some(deadline);
    #[cfg(target_family = "wasm")]
    let limit = {
        let _ = deadline;
        None
    };
    capture_diff_slices_deadline(DIFF_ALGORITHM, &old, &new, limit)
        .into_iter()
        .filter_map(|op| match op {
            DiffOp::Equal {
                old_index,
                new_index,
                len,
            } => Some((old_index, new_index, len)),
            _ => None,
        })
        .flat_map(|(x, y, len)| (0..len).map(move |i| [x + i, y + i]))
        .map(|pair| array::from_fn(|s| atoms[s].start + pair[s]))
        .collect()
}
