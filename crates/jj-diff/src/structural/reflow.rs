use std::collections::{HashMap, HashSet};
use std::ops::Range;

use super::alignment::Alignment;
use super::anchors::Match;
use super::emphasis::{Emphasis, Mark};
use super::moved_lines::MovedLines;
use super::side::{Instant, Side};
use crate::types::{ConflictLineKind, DiffLine, DiffSpanStyle, FileDiff, LineSpan, MovedRow};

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

/// A shorter unchanged stretch, such as a lone `}` or `return`, can match unrelated code.
const MIN_UNCHANGED_TEXT: usize = 8;

/// Both copies of a shorter or closer block are easy to see without a label.
const MIN_LABELED_ROWS: u32 = 3;
const MIN_ROWS_TO_COPY: usize = 10;

/// For each atom of a side, the atom it matches on the other side.
type Partners = [Vec<Option<usize>>; 2];

#[derive(Default)]
pub(super) struct Reflow {
    /// Emphasis for every row of the blocks that hold unchanged code.
    pub(super) edits: Emphasis,
    /// Changed rows whose code is unchanged and only sits on another line or at another indentation.
    pub(super) rows: Vec<usize>,
    /// Links between copies that are too far apart to see together.
    pub(super) moved: Vec<(usize, MovedRow)>,
}

struct Row {
    index: usize,
    side: usize,
    number: u32,
    atoms: Range<usize>,
}

impl Row {
    /// Whether this row trades places with a kept line, which only this row's color shows.
    fn passes(&self, matched: &[Option<usize>], kept: &[[usize; 2]]) -> bool {
        let Some(&Some(partner)) = matched.first() else {
            return false;
        };
        kept.iter()
            .any(|kept| (self.atoms.start < kept[self.side]) != (partner < kept[1 - self.side]))
    }

    /// Whether two tokens that still follow each other join other expressions, as when a line break ends a statement early.
    fn joins_differently(&self, sides: [&Side<'_>; 2], partners: &Partners) -> bool {
        let (side, other) = (self.side, 1 - self.side);
        let atoms = [side, other].map(|s| &sides[s].tree.atoms);
        (self.atoms.start.max(1)..(self.atoms.end + 1).min(atoms[0].len())).any(|atom| {
            let (Some(before), Some(after)) = (partners[side][atom - 1], partners[side][atom])
            else {
                return false;
            };
            before + 1 == after && atoms[0][atom].joint != atoms[1][after].joint
        })
    }

    /// Marks new code on a line that also keeps some; the row color already says a whole line is new or gone.
    fn marks(&self, line: &DiffLine, sides: [&Side<'_>; 2], partners: &Partners) -> Vec<Mark> {
        let len = line.spans.iter().map(|span| span.text.len()).sum();
        let mut marks = vec![Mark::Unchanged; len];
        let side = sides[self.side];
        let Some(start) = side.position(line) else {
            return marks;
        };
        if self.is_rewritten(sides, partners) {
            return marks;
        }
        for atom in self.atoms.clone() {
            if partners[self.side][atom].is_some() {
                continue;
            }
            let range = &side.tree.atoms[atom].range;
            let from = range.start.saturating_sub(start).min(len);
            let to = range.end.saturating_sub(start).min(len);
            marks[from..to].fill(Mark::Changed);
        }
        marks
    }

    /// Whether the line keeps nothing, or too little of the one line that replaced it, the limit the word diff has too.
    fn is_rewritten(&self, sides: [&Side<'_>; 2], partners: &Partners) -> bool {
        let (side, other) = (self.side, 1 - self.side);
        let matched = &partners[side][self.atoms.clone()];
        let Some(&first) = matched.iter().flatten().next() else {
            return true;
        };
        let replacement = sides[other].atoms_on(sides[other].line_of(first) as u32 + 1);
        let only_pair = matched
            .iter()
            .flatten()
            .all(|atom| replacement.contains(atom))
            && partners[other][replacement.clone()]
                .iter()
                .flatten()
                .all(|atom| self.atoms.contains(atom));
        let size = |side: usize, atoms: Range<usize>| -> usize {
            sides[side].keys(atoms).map(|(_, text)| text.len()).sum()
        };
        let kept: usize = matched
            .iter()
            .flatten()
            .map(|&atom| size(other, atom..atom + 1))
            .sum();
        only_pair && kept * 3 < size(side, self.atoms.clone()).min(size(other, replacement))
    }
}

impl FileDiff {
    pub(super) fn reflow(
        &self,
        sides: [&Side<'_>; 2],
        anchors: &[Match],
        moved: Vec<Match>,
        deadline: Instant,
    ) -> Reflow {
        if LAYOUT_SENSITIVE.contains(&self.language.as_str()) {
            return Default::default();
        }
        let mut displayed = sides.map(|side| vec![None; side.tree.atoms.len()]);
        let mut rows = Vec::new();
        for (index, line) in self.lines.iter().enumerate() {
            let (side, number) = match (line.style, line.old_line_no, line.new_line_no) {
                (DiffSpanStyle::Removed, Some(number), _) => (0, number),
                (DiffSpanStyle::Added, _, Some(number)) => (1, number),
                _ => continue,
            };
            if line.conflict_kind != ConflictLineKind::None {
                return Default::default();
            }
            let atoms = sides[side].atoms_on(number);
            displayed[side][atoms.clone()].fill(Some(rows.len()));
            rows.push(Row {
                index,
                side,
                number,
                atoms,
            });
        }
        let atoms = sides.map(|side| 0..side.tree.atoms.len());
        let alignment = Alignment::new(sides, atoms, anchors, deadline);
        let mut partners = alignment.partners();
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
                    && !sides[other].edits_in_place(matched, &partners[other], &row.atoms)
                    && !row.joins_differently(sides, &partners)
                    && (moves.iter().any(|block| block.row(&self.lines[row.index]).is_some())
                        || !row.passes(matched, &passed))
            })
            .collect();
        self.follow_neighbors(&rows, &mut reflowed);
        let mut edits = Vec::new();
        let mut first = 0;
        for block in rows.chunk_by(|a, b| a.index + 1 == b.index) {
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
        let rows = rows.iter().zip(reflowed);
        Reflow {
            edits,
            rows: rows
                .filter(|(_, reflowed)| *reflowed)
                .map(|(row, _)| row.index)
                .collect(),
            moved,
        }
    }

    /// Kept lines that the alignment sees as removed and added again, as the `[old, new]` atoms they start at.
    fn kept_but_unmatched(&self, sides: [&Side<'_>; 2], partners: &Partners) -> Vec<[usize; 2]> {
        let old = sides[0];
        let lines: Vec<_> = self
            .kept_rows(old.lines.line_at(old.text.len()) + 1)
            .into_iter()
            .enumerate()
            .filter(|(_, kept)| *kept != usize::MAX)
            .map(|(line, kept)| [line, kept])
            .collect();
        let hidden = hidden_edits(sides, &lines, partners);
        lines
            .into_iter()
            .map(|lines| [0, 1].map(|s| sides[s].atoms_on(lines[s] as u32 + 1)))
            .filter(|atoms| {
                let unmatched = (0..2).any(|s| partners[s][atoms[s].clone()].contains(&None));
                let words = old
                    .keys(atoms[0].clone())
                    .any(|(_, text)| text.contains(char::is_alphanumeric));
                (unmatched && words) || atoms[0].clone().any(|atom| hidden.contains(&atom))
            })
            .map(|atoms| atoms.map(|atoms| atoms.start))
            .collect()
    }

    /// A blank row or one like `});` says nothing on its own, so it follows the code around it.
    fn follow_neighbors(&self, rows: &[Row], reflowed: &mut [bool]) {
        let words: Vec<bool> = rows
            .iter()
            .map(|row| self.lines[row.index].text().contains(char::is_alphanumeric))
            .collect();
        let joined = |a: usize, b: usize| rows[b].index - rows[a].index == b - a;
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

/// Old atoms of kept lines that were removed and added again without a changed row showing it, as when code leaves a block past its `}`.
fn hidden_edits(
    sides: [&Side<'_>; 2],
    lines: &[[usize; 2]],
    partners: &Partners,
) -> HashSet<usize> {
    // A block comment is on many lines; counting it only where it starts keeps these pairs one-to-one, so a chain cannot loop.
    let starting = |s: usize, line: usize| {
        let side = sides[s];
        side.atoms_on(line as u32 + 1)
            .skip_while(move |&atom| side.line_of(atom) < line)
    };
    let kept: HashMap<usize, usize> = lines
        .iter()
        .flat_map(|&[old, new]| starting(0, old).zip(starting(1, new)))
        .collect();
    let mut hidden = HashSet::new();
    for &removed in kept.keys().filter(|&&atom| partners[0][atom].is_none()) {
        let mut chain = vec![removed];
        let mut next = partners[1][kept[&removed]];
        while let Some((atom, new)) = next.and_then(|atom| Some((atom, kept.get(&atom)?))) {
            chain.push(atom);
            next = partners[1][*new];
        }
        // A chain that ends at a changed row is an edit that row shows, like a removed wrapper.
        if next.is_none() {
            hidden.extend(chain);
        }
    }
    hidden
}

/// Matches `pair` with each other in place of whatever they matched before.
fn relink(partners: &mut Partners, pair: [usize; 2]) {
    for s in [0, 1] {
        if let Some(before) = partners[s][pair[s]].replace(pair[1 - s])
            && before != pair[1 - s]
        {
            partners[1 - s][before] = None;
        }
    }
}

/// For each atom of a side, whether it belongs to an unbroken match with enough letters and digits.
fn long_runs(sides: [&Side<'_>; 2], partners: &Partners) -> [Vec<bool>; 2] {
    let mut long = sides.map(|side| vec![false; side.tree.atoms.len()]);
    let pairs: Vec<[usize; 2]> = partners[0]
        .iter()
        .enumerate()
        .filter_map(|(old, new)| Some([old, (*new)?]))
        .collect();
    for run in pairs.chunk_by(|a, b| (0..2).all(|s| a[s] + 1 == b[s])) {
        let text: usize = sides[0]
            .keys(run[0][0]..run[0][0] + run.len())
            .map(|(_, atom)| atom.chars().filter(|c| c.is_alphanumeric()).count())
            .sum();
        if text >= MIN_UNCHANGED_TEXT {
            for (s, long) in long.iter_mut().enumerate() {
                long[run[0][s]..run[0][s] + run.len()].fill(true);
            }
        }
    }
    long
}

/// Dimmed blocks as `[old, new]` lines whose copies are too far apart to see that they match.
fn distant_blocks(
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
    // The unified view shows the removed rows of a block before the added ones.
    let mut shown = vec![0; rows.len()];
    let mut first = 0;
    for block in rows.chunk_by(|a, b| a.index + 1 == b.index) {
        let mut order: Vec<usize> = (first..first + block.len()).collect();
        order.sort_by_key(|&r| rows[r].side);
        for (offset, r) in order.into_iter().enumerate() {
            shown[r] = rows[first].index + offset;
        }
        first += block.len();
    }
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

impl Side<'_> {
    fn atoms_on(&self, number: u32) -> Range<usize> {
        let Some((start, text)) = self.lines.get(self.text, number) else {
            return 0..0;
        };
        let atoms = &self.tree.atoms;
        let first = atoms.partition_point(|atom| atom.range.end <= start);
        let last = atoms.partition_point(|atom| atom.range.start < start + text.len());
        first..last.max(first)
    }

    /// One line of this side holds the whole `row` and new code besides, so it reads as an ordinary edit.
    fn edits_in_place(
        &self,
        matched: &[Option<usize>],
        partners: &[Option<usize>],
        row: &Range<usize>,
    ) -> bool {
        let (Some(Some(first)), Some(Some(last))) = (matched.first(), matched.last()) else {
            return false;
        };
        let line = self.line_of(*first);
        let atoms = self.atoms_on(line as u32 + 1);
        line == self.line_of(*last)
            && atoms.len() > matched.len()
            && partners[atoms]
                .iter()
                .flatten()
                .all(|partner| row.contains(partner))
    }
}
