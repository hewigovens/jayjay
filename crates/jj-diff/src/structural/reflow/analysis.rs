use super::links::distant_blocks;
use super::partners::{long_runs, relink};
use super::row::Row;
use crate::structural::alignment::Alignment;
use crate::structural::anchors::Match;
use crate::structural::emphasis::Emphasis;
use crate::structural::moved_lines::MovedLines;
use crate::structural::side::{Instant, Side};
use crate::types::{ConflictLineKind, DiffSpanStyle, FileDiff, LinePosition, MovedRow};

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
    pub(crate) rows: Vec<LinePosition>,
    pub(crate) moved: Vec<(LinePosition, MovedRow)>,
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
                    && (moves.iter().any(|block| block.row(row.line(self)).is_some())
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
                    let marks = row.marks(row.line(self), sides, &partners);
                    (row.diff_line_position, marks)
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
                let line = row.line(self);
                let moved = blocks.iter().find_map(|lines| MovedRow::of(line, *lines))?;
                Some((row.diff_line_position, moved))
            })
            .collect();
        Reflow {
            edits,
            rows: rows
                .iter()
                .zip(reflowed)
                .filter_map(|(row, reflowed)| reflowed.then_some(row.diff_line_position))
                .collect(),
            moved,
        }
    }

    fn reflow_rows(&self, sides: [&Side<'_>; 2]) -> Option<Vec<Row>> {
        let mut rows = Vec::new();
        for (diff_line_position, line) in LinePosition::all().zip(&self.lines) {
            let (side, file_line_position) =
                match (line.style, line.old_line_position, line.new_line_position) {
                    (DiffSpanStyle::Removed, Some(position), _) => (0, position),
                    (DiffSpanStyle::Added, _, Some(position)) => (1, position),
                    _ => continue,
                };
            if line.conflict_kind != ConflictLineKind::None {
                return None;
            }
            rows.push(Row {
                diff_line_position,
                side,
                file_line_position,
                atoms: sides[side].atoms_on(file_line_position),
            });
        }
        Some(rows)
    }
}
