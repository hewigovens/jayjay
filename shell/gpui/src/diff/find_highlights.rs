use std::collections::HashMap;
use std::sync::Arc;

use jayjay_core::diff::{
    ColumnSpan, DiffLine, DiffSide, FileDiff, FilePosition, FindMatch, LinePosition, find_matches,
};

use super::SbsSide;

/// Which match of a query, counted in the order next visits them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct FindMatchIndex(usize);

impl FindMatchIndex {
    pub(crate) const FIRST: Self = Self(0);

    fn all() -> impl Iterator<Item = Self> {
        (0..usize::MAX).map(Self)
    }

    pub(crate) const fn index(self) -> usize {
        self.0
    }

    fn next(self) -> Option<Self> {
        self.0.checked_add(1).map(Self)
    }

    pub(crate) const fn number(self) -> usize {
        self.0 + 1
    }
}

/// The matches of one query in one diff, indexed by the display lines that show them.
pub(crate) struct FindResults {
    diff: Arc<FileDiff>,
    query: String,
    matches: Vec<FindMatch>,
    lines: HashMap<LinePosition, Vec<FindLineMatch>>,
}

/// The part of a match one display line shows.
struct FindLineMatch {
    index: FindMatchIndex,
    side: Option<DiffSide>,
    columns: ColumnSpan,
}

impl FindResults {
    pub(crate) fn new(diff: Arc<FileDiff>, display_lines: &[DiffLine], query: &str) -> Self {
        let matches = find_matches(display_lines, query);
        let mut lines: HashMap<_, Vec<_>> = HashMap::new();
        for (index, found) in FindMatchIndex::all().zip(&matches) {
            // A blank line has nothing to highlight.
            let visible = found
                .fragments
                .iter()
                .filter(|part| !part.columns.is_empty());
            for fragment in visible {
                lines.entry(fragment.line).or_default().push(FindLineMatch {
                    index,
                    side: found.side,
                    columns: fragment.columns,
                });
            }
        }
        // Matches in the old and in the new version can overlap; in this order both their starts and their ends ascend.
        for parts in lines.values_mut() {
            parts.sort_by_key(|part| part.columns);
        }
        Self {
            diff,
            query: query.to_owned(),
            matches,
            lines,
        }
    }

    /// Wraps to the first match after the last.
    pub(crate) fn after(&self, index: FindMatchIndex) -> FindMatchIndex {
        index
            .next()
            .filter(|next| self.get(*next).is_some())
            .unwrap_or(FindMatchIndex::FIRST)
    }

    /// Wraps to the last match before the first.
    pub(crate) fn before(&self, index: FindMatchIndex) -> FindMatchIndex {
        let last = self.matches.len().saturating_sub(1);
        FindMatchIndex(index.0.checked_sub(1).unwrap_or(last))
    }

    /// The match at `position` or the first after it, or the very first when there is none.
    pub(crate) fn first_from(&self, position: FilePosition) -> FindMatchIndex {
        FindMatchIndex::all()
            .zip(&self.matches)
            .find(|(_, found)| found.contains(position) || found.start() >= position)
            .map_or(FindMatchIndex::FIRST, |(index, _)| index)
    }

    pub(crate) fn get(&self, index: FindMatchIndex) -> Option<&FindMatch> {
        self.matches.get(index.0)
    }

    pub(crate) fn is_for(&self, diff: &Arc<FileDiff>) -> bool {
        Arc::ptr_eq(&self.diff, diff)
    }

    pub(crate) fn matches(&self) -> &[FindMatch] {
        &self.matches
    }

    pub(crate) fn query(&self) -> &str {
        &self.query
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum FindMatchKind {
    Other,
    /// The match next and previous move from.
    Current,
}

/// The part of a match one visual row shows, in columns from the row's start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FindRowMatch {
    pub(crate) cols: ColumnSpan,
    pub(crate) kind: FindMatchKind,
}

/// What the rows of a diff need to draw its matches.
#[derive(Clone)]
pub(crate) struct FindHighlights {
    pub(crate) results: Arc<FindResults>,
    pub(crate) current: FindMatchIndex,
}

impl FindHighlights {
    /// The matches in the `cols` of a display line that one visual row of `side` shows.
    pub(crate) fn in_row(
        &self,
        display_line: LinePosition,
        side: SbsSide,
        cols: ColumnSpan,
    ) -> Vec<FindRowMatch> {
        let Some(matches) = self.results.lines.get(&display_line) else {
            return Vec::new();
        };
        // A long line can hold thousands of matches, and every row it wraps to asks on every frame.
        let first = matches.partition_point(|part| part.columns.end() <= cols.start());
        let last = matches.partition_point(|part| part.columns.start() < cols.end());
        matches[first..last]
            .iter()
            .filter(|part| side.shows(part.side))
            .filter_map(|part| {
                Some(FindRowMatch {
                    cols: part.columns.within(cols)?,
                    kind: if part.index == self.current {
                        FindMatchKind::Current
                    } else {
                        FindMatchKind::Other
                    },
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use jayjay_core::diff::compute_file_diff;

    use super::*;

    #[test]
    fn a_side_draws_only_the_matches_in_its_version() {
        let diff = Arc::new(compute_file_diff("a.txt", "x\nold\n", "x\nnew\n", false));
        let shown = |query: &str, side| {
            let find = FindHighlights {
                results: Arc::new(FindResults::new(diff.clone(), &diff.lines, query)),
                current: FindMatchIndex::FIRST,
            };
            let cols = ColumnSpan::from_indexes(0..10);
            find.in_row(LinePosition::START, side, cols).len()
        };
        let sides = [SbsSide::Unified, SbsSide::Old, SbsSide::New];
        assert_eq!(sides.map(|side| shown("x\nold", side)), [1, 1, 0]);
        assert_eq!(sides.map(|side| shown("x\nnew", side)), [1, 0, 1]);
        assert_eq!(sides.map(|side| shown("x", side)), [1, 1, 1]);
    }

    #[test]
    fn next_and_previous_wrap_around_the_matches() {
        let diff = Arc::new(compute_file_diff("a.txt", "", "a a\n", false));
        let results = FindResults::new(diff.clone(), &diff.lines, "a");
        let first = FindMatchIndex::FIRST;
        let last = results.after(first);
        assert_eq!(last.number(), 2);
        assert_eq!(results.after(last), first);
        assert_eq!(results.before(first), last);
        assert_eq!(results.before(last), first);
    }
}
