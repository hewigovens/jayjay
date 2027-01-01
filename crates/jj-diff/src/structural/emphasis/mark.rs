use std::ops::Range;

use tree_sitter::Language;

use crate::structural::side::Side;
use crate::structural::tree::{Atom, is_string_or_comment};
use crate::types::LinePosition;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Mark {
    Unchanged,
    Changed,
    KeepWord,
}

pub(crate) type Emphasis = Vec<(LinePosition, Vec<Mark>)>;

pub(super) struct EditMarks<'a> {
    sides: [&'a Side<'a>; 2],
    grammar: &'a Language,
    marks: [Vec<Mark>; 2],
}

impl<'a> EditMarks<'a> {
    pub(super) fn new(sides: [&'a Side<'a>; 2], grammar: &'a Language) -> Self {
        Self {
            sides,
            grammar,
            marks: sides.map(|side| vec![Mark::Unchanged; side.text.len()]),
        }
    }

    pub(super) fn of(&self, side: usize, bytes: Range<usize>) -> &[Mark] {
        &self.marks[side][bytes]
    }

    pub(super) fn mark_edit(
        &mut self,
        edit: [Range<usize>; 2],
        aligned: impl Fn(usize, usize) -> bool,
    ) {
        let sides = self.sides;
        let atoms = [0, 1].map(|s| &sides[s].tree.atoms[edit[s].clone()]);
        for (marks, atoms) in self.marks.iter_mut().zip(atoms) {
            for atom in atoms {
                marks[atom.range.clone()].fill(Mark::Changed);
            }
        }
        let grammar = self.grammar;
        let [deleted, inserted] = atoms.map(|atoms| {
            atoms.iter().filter(|atom: &&Atom| {
                grammar
                    .node_kind_for_id(atom.kind)
                    .is_some_and(is_string_or_comment)
            })
        });
        for (old, new) in deleted.zip(inserted) {
            // Only paired rows have a word mask. Reflow can move a replacement onto an unpaired row.
            if old.kind == new.kind
                && aligned(old.range.start, new.range.start)
                && aligned(old.range.end - 1, new.range.end - 1)
            {
                self.marks[0][old.range.clone()].fill(Mark::KeepWord);
                self.marks[1][new.range.clone()].fill(Mark::KeepWord);
            }
        }
    }
}
