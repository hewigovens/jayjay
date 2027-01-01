use std::ops::Range;

use crate::{LineCount, LinePosition};

/// Consecutive lines, the last of which is always a valid position.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct LineSpan {
    start: LinePosition,
    count: LineCount,
}

impl LineSpan {
    /// `None` when the lines would run past the last one.
    pub const fn new(start: LinePosition, count: LineCount) -> Option<Self> {
        match start.index().checked_add(count.get()) {
            Some(_) => Some(Self { start, count }),
            None => None,
        }
    }

    /// The lines at these indexes of a slice of all lines. Panics for an index no line has, as `LinePosition::from_index` does.
    pub fn from_indexes(indexes: Range<usize>) -> Self {
        let start = u32::try_from(indexes.start).expect("no line has this index");
        Self::new(
            LinePosition::from_index(start),
            LineCount::from_len(indexes.len()),
        )
        .expect("no line has this index")
    }

    /// Every line between two lines given in either order, both included.
    pub fn through(a: LinePosition, b: LinePosition) -> Self {
        Self {
            start: a.min(b),
            count: a.distance(b).saturating_add(LineCount::ONE),
        }
    }

    pub fn contains(self, line: LinePosition) -> bool {
        self.start <= line && line.index() - self.start.index() < self.count.get()
    }

    pub const fn count(self) -> LineCount {
        self.count
    }

    /// Where the lines are in a slice of all lines.
    pub fn indexes(self) -> Range<usize> {
        let start = self.start.index() as usize;
        start..start + self.count.to_usize()
    }

    /// `None` for an empty span.
    pub fn last(self) -> Option<LinePosition> {
        self.lines().next_back()
    }

    pub fn lines(self) -> impl DoubleEndedIterator<Item = LinePosition> {
        let start = self.start.index();
        (start..start + self.count.get()).map(LinePosition::from_index)
    }

    pub const fn start(self) -> LinePosition {
        self.start
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_span_covers_both_ends_in_either_order() {
        let [first, last] = [2, 4].map(LinePosition::from_index);
        let span = LineSpan::through(last, first);
        assert_eq!(span, LineSpan::through(first, last));
        assert_eq!(span.indexes(), 2..5);
        assert_eq!(LineSpan::from_indexes(2..5), span);
        assert_eq!((span.start(), span.last()), (first, Some(last)));
        assert_eq!(
            span.lines().map(LinePosition::index).collect::<Vec<_>>(),
            [2, 3, 4]
        );
        let covers = [1, 2, 4, 5].map(|line| span.contains(LinePosition::from_index(line)));
        assert_eq!(covers, [false, true, true, false]);
    }

    #[test]
    fn a_span_never_runs_past_the_last_line() {
        let [first, last] = [1, u32::MAX].map(|line| LinePosition::from_number(line).unwrap());
        assert_eq!(
            LineSpan::new(last, LineCount::ONE),
            Some(LineSpan::through(last, last))
        );
        assert_eq!(LineSpan::new(last, LineCount::new(2)), None);
        assert_eq!(LineSpan::through(first, last).last(), Some(last));
    }

    #[test]
    fn an_empty_span_has_no_last_line() {
        let empty = LineSpan::new(LinePosition::from_index(3), LineCount::ZERO).unwrap();
        assert_eq!(empty.last(), None);
        assert!(!empty.contains(empty.start()));
        assert_eq!(empty.indexes(), 3..3);
    }
}
