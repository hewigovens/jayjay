use std::cmp::Reverse;
use std::collections::HashMap;
use std::ops::Range;

use super::side::Side;

type Anchor<'t> = (&'t Range<usize>, &'t Range<usize>);
pub(super) type Match = (Range<usize>, Range<usize>);

/// The in-order chain, which anchors edits, and the matches outside it, which are candidates for moves.
pub(super) fn matching_subtrees(
    old: &Side<'_>,
    new: &Side<'_>,
    aligned: &dyn Fn(usize, usize) -> bool,
) -> (Vec<Match>, Vec<Match>) {
    let mut occurrences: HashMap<u64, [(u32, usize); 2]> = HashMap::new();
    for (side, tree) in [&old.tree, &new.tree].into_iter().enumerate() {
        for (index, subtree) in tree.subtrees.iter().enumerate() {
            let occurrence = &mut occurrences.entry(subtree.hash).or_default()[side];
            *occurrence = (occurrence.0 + 1, index);
        }
    }
    let mut unique: Vec<Anchor<'_>> = occurrences
        .into_values()
        .filter(|[o, n]| o.0 == 1 && n.0 == 1)
        .map(|[o, n]| (&old.tree.subtrees[o.1].atoms, &new.tree.subtrees[n.1].atoms))
        .collect();
    unique.sort_unstable_by_key(|(o, _)| (Reverse(o.len()), o.start));
    let mut old_covered = vec![false; old.tree.atoms.len()];
    let mut new_covered = vec![false; new.tree.atoms.len()];
    unique.retain(|(o, n)| {
        let outermost = !old_covered[o.start]
            && !old_covered[o.end - 1]
            && !new_covered[n.start]
            && !new_covered[n.end - 1]
            && old.keys((*o).clone()).eq(new.keys((*n).clone()));
        if outermost {
            old_covered[(*o).clone()].fill(true);
            new_covered[(*n).clone()].fill(true);
        }
        outermost
    });
    unique.sort_unstable_by_key(|(o, _)| o.start);
    // Agreeing with the displayed rows dominates; size breaks ties.
    let weights: Vec<_> = unique
        .iter()
        .map(|(o, n)| {
            let agreeing = (*o)
                .clone()
                .zip((*n).clone())
                .filter(|&(o, n)| aligned(o, n))
                .count();
            agreeing * 65_536 + o.len()
        })
        .collect();
    let in_chain = heaviest_chain(&unique, &weights, new.tree.atoms.len());
    let (mut in_order, mut moved) = (Vec::new(), Vec::new());
    for ((o, n), in_chain) in unique.into_iter().zip(in_chain) {
        let matches = if in_chain { &mut in_order } else { &mut moved };
        matches.push((o.clone(), n.clone()));
    }
    (in_order, moved)
}

/// Weighted longest increasing subsequence on new positions, using a prefix-max Fenwick tree.
fn heaviest_chain(anchors: &[Anchor<'_>], weights: &[usize], new_len: usize) -> Vec<bool> {
    let mut fenwick = vec![(0, usize::MAX); new_len + 1];
    let mut previous = vec![usize::MAX; anchors.len()];
    let mut best = (0, usize::MAX);
    for (index, (_, n)) in anchors.iter().enumerate() {
        let mut prior = (0, usize::MAX);
        let mut k = n.start;
        while k > 0 {
            prior = prior.max(fenwick[k]);
            k &= k - 1;
        }
        previous[index] = prior.1;
        let chain = (prior.0 + weights[index], index);
        best = best.max(chain);
        let mut k = n.start + 1;
        while k <= new_len {
            fenwick[k] = fenwick[k].max(chain);
            k += k.isolate_lowest_one();
        }
    }
    let mut in_chain = vec![false; anchors.len()];
    let mut index = best.1;
    while index != usize::MAX {
        in_chain[index] = true;
        index = previous[index];
    }
    in_chain
}
