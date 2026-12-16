use std::collections::{HashMap, HashSet};

use crate::structural::alignment::Partners;
use crate::structural::side::Side;
use crate::types::FileDiff;

impl FileDiff {
    /// The atoms at the start of each kept line that the alignment sees as removed and added again.
    pub(super) fn kept_but_unmatched(
        &self,
        sides: [&Side<'_>; 2],
        partners: &Partners,
    ) -> Vec<[usize; 2]> {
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
