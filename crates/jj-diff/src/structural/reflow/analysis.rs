use super::links::distant_blocks;
use super::partners::{long_runs, relink};
use super::row::Row;
use crate::structural::alignment::Alignment;
use crate::structural::anchors::Match;
use crate::structural::emphasis::Emphasis;
use crate::structural::moved_lines::MovedLines;
use crate::structural::side::{Instant, Side};
use crate::types::{ConflictLineKind, DiffSpanStyle, FileDiff, MovedRow};

/// Languages where indentation, line breaks or spaces are part of the code.
const LAYOUT_SENSITIVE: &[&str] = &[
    "python",
    "elm",
    "shell",
    "bash",
    "fish",
    "powershell",
    "html",
];

#[derive(Default)]
pub(crate) struct Reflow {
    pub(crate) edits: Emphasis,
    pub(crate) rows: Vec<usize>,
    pub(crate) moved: Vec<(usize, MovedRow)>,
}

impl FileDiff {
    pub(crate) fn reflow(
        &self,
        sides: [&Side<'_>; 2],
        anchors: &[Match],
        moved: Vec<Match>,
        deadline: Instant,
    ) -> Reflow {
        if LAYOUT_SENSITIVE.contains(&self.language.as_str()) {
            return Reflow::default();
        }
        let Some(rows) = self.reflow_rows(sides) else {
            return Reflow::default();
        };
        let mut displayed = sides.map(|side| vec![None; side.tree.atoms.len()]);
        for (r, row) in rows.iter().enumerate() {
            displayed[row.side][row.atoms.clone()].fill(Some(r));
        }
        let atoms = sides.map(|side| 0..side.tree.atoms.len());
        let mut partners = Alignment::new(sides, atoms, anchors, deadline).partners();
        let moves = if self.may_have_moves() {
            let found = moved
                .into_iter()
                .filter_map(|atoms| MovedLines::new(sides, atoms));
            self.moves_between_hunks(&found.collect::<Vec<_>>())
        } else {
            Vec::new()
        };
        for (old, new) in moves.iter().map(|block| block.atoms.clone()) {
            for pair in old.zip(new) {
                relink(&mut partners, pair.into());
            }
        }

        let unchanged = long_runs(sides, &partners);
        let passed = self.kept_but_unmatched(sides, &partners);
        let mut reflowed: Vec<bool> = rows
            .iter()
            .map(|row| {
                let other = 1 - row.side;
                let matched = &partners[row.side][row.atoms.clone()];
                unchanged[row.side][row.atoms.clone()].iter().all(|u| *u)
                    // A match on a context line means this row shows the edit of another copy of that line.
                    && matched.iter().flatten().all(|&atom| displayed[other][atom].is_some())
                    && !row.is_edited_in_place(sides[other], &partners)
                    && !row.joins_differently(sides, &partners)
                    && (moves.iter().any(|block| block.row(&self.lines[row.index]).is_some())
                        || !row.passes(matched, &passed))
            })
            .collect();
        self.follow_neighbors(&rows, &mut reflowed);

        let mut edits = Vec::new();
        let mut first = 0;
        for block in rows.chunk_by(Row::is_followed_by) {
            let last = first + block.len();
            // The word diff pairs rows by position, which compares unrelated lines here.
            if reflowed[first..last].contains(&true) {
                edits.extend(block.iter().map(|row| {
                    let marks = row.marks(&self.lines[row.index], sides, &partners);
                    (row.index, marks)
                }));
            }
            first = last;
        }

        let pairs = partners[0].iter().enumerate().filter_map(|(old, new)| {
            let pair = [displayed[0][old]?, displayed[1][(*new)?]?];
            pair.iter().all(|&r| reflowed[r]).then_some(pair)
        });
        let mut blocks: Vec<_> = moves.iter().map(MovedLines::lines).collect();
        blocks.extend(distant_blocks(&rows, &reflowed, pairs));
        let moved = rows
            .iter()
            .filter_map(|row| {
                let line = &self.lines[row.index];
                let moved = blocks.iter().find_map(|lines| MovedRow::of(line, *lines))?;
                Some((row.index, moved))
            })
            .collect();
        Reflow {
            edits,
            rows: rows
                .iter()
                .zip(reflowed)
                .filter_map(|(row, reflowed)| reflowed.then_some(row.index))
                .collect(),
            moved,
        }
    }

    fn reflow_rows(&self, sides: [&Side<'_>; 2]) -> Option<Vec<Row>> {
        let mut rows = Vec::new();
        for (index, line) in self.lines.iter().enumerate() {
            let (side, number) = match (line.style, line.old_line_no, line.new_line_no) {
                (DiffSpanStyle::Removed, Some(number), _) => (0, number),
                (DiffSpanStyle::Added, _, Some(number)) => (1, number),
                _ => continue,
            };
            if line.conflict_kind != ConflictLineKind::None {
                return None;
            }
            rows.push(Row {
                index,
                side,
                number,
                atoms: sides[side].atoms_on(number),
            });
        }
        Some(rows)
    }
}
