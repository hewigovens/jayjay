use std::ops::Range;

use crate::structural::alignment::Partners;
use crate::structural::emphasis::Mark;
use crate::structural::side::Side;
use crate::types::{DiffLine, FileDiff, LinePosition};

pub(super) struct Row {
    pub(super) diff_line_position: LinePosition,
    pub(super) side: usize,
    pub(super) file_line_position: LinePosition,
    pub(super) atoms: Range<usize>,
}

impl Row {
    pub(super) fn line<'a>(&self, diff: &'a FileDiff) -> &'a DiffLine {
        &diff.lines[self.diff_line_position.index() as usize]
    }

    pub(super) fn is_followed_by(&self, next: &Self) -> bool {
        self.diff_line_position.next() == Some(next.diff_line_position)
    }

    /// Whether this row trades places with a kept line, which only this row's color shows.
    pub(super) fn passes(&self, matched: &[Option<usize>], kept: &[[usize; 2]]) -> bool {
        let Some(&Some(partner)) = matched.first() else {
            return false;
        };
        kept.iter()
            .any(|kept| (self.atoms.start < kept[self.side]) != (partner < kept[1 - self.side]))
    }

    /// Whether two tokens that still follow each other join other expressions, as when a line break ends a statement early.
    pub(super) fn joins_differently(&self, sides: [&Side<'_>; 2], partners: &Partners) -> bool {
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

    /// Whether one line of the `other` side holds this whole row and new code besides, so it reads as an ordinary edit.
    pub(super) fn is_edited_in_place(&self, other: &Side<'_>, partners: &Partners) -> bool {
        let matched = &partners[self.side][self.atoms.clone()];
        let (Some(Some(first)), Some(Some(last))) = (matched.first(), matched.last()) else {
            return false;
        };
        let line = other.line_of(*first);
        let atoms = other.atoms_on(line);
        line == other.line_of(*last)
            && atoms.len() > matched.len()
            && partners[1 - self.side][atoms]
                .iter()
                .flatten()
                .all(|partner| self.atoms.contains(partner))
    }

    pub(super) fn marks(
        &self,
        line: &DiffLine,
        sides: [&Side<'_>; 2],
        partners: &Partners,
    ) -> Vec<Mark> {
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

    fn is_rewritten(&self, sides: [&Side<'_>; 2], partners: &Partners) -> bool {
        let (side, other) = (self.side, 1 - self.side);
        let matched = &partners[side][self.atoms.clone()];
        let Some(&first) = matched.iter().flatten().next() else {
            return true;
        };
        let replacement = sides[other].atoms_on(sides[other].line_of(first));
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
        // The word diff gives up on a pair at the same share.
        only_pair && kept * 3 < size(side, self.atoms.clone()).min(size(other, replacement))
    }
}
