use crate::structural::alignment::Partners;
use crate::structural::side::Side;

/// A shorter unchanged stretch, such as a lone `}` or `return`, can match unrelated code.
const MIN_UNCHANGED_TEXT: usize = 8;

pub(super) fn relink(partners: &mut Partners, pair: [usize; 2]) {
    for s in [0, 1] {
        if let Some(before) = partners[s][pair[s]].replace(pair[1 - s])
            && before != pair[1 - s]
        {
            partners[1 - s][before] = None;
        }
    }
}

pub(super) fn long_runs(sides: [&Side<'_>; 2], partners: &Partners) -> [Vec<bool>; 2] {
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
