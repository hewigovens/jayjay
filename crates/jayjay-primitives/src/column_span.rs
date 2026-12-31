use std::ops::Range;

use crate::{ColumnCount, ColumnPosition};

/// Consecutive columns, whose end is always a valid position. An empty span is a place between two columns, such as a caret.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ColumnSpan {
    start: ColumnPosition,
    count: ColumnCount,
}

impl ColumnSpan {
    /// `None` when the columns would end past the last one.
    pub const fn new(start: ColumnPosition, count: ColumnCount) -> Option<Self> {
        match start.checked_add(count) {
            Some(_) => Some(Self { start, count }),
            None => None,
        }
    }

    /// The columns from the earlier of two up to, but without, the later.
    pub fn between(a: ColumnPosition, b: ColumnPosition) -> Self {
        Self {
            start: a.min(b),
            count: a.distance(b),
        }
    }

    /// The columns at these indexes of a line. Panics for an index no column has, as `ColumnPosition::from_index` does.
    pub fn from_indexes(indexes: Range<usize>) -> Self {
        let start = u32::try_from(indexes.start).expect("no column has this index");
        Self::new(
            ColumnPosition::from_index(start),
            ColumnCount::from_len(indexes.len()),
        )
        .expect("no column has this index")
    }

    /// The same start with `more` columns, or `None` when they would end past the last one.
    pub const fn checked_extend(self, more: ColumnCount) -> Option<Self> {
        match self.count.checked_add(more) {
            Some(count) => Self::new(self.start, count),
            None => None,
        }
    }

    pub fn contains(self, column: ColumnPosition) -> bool {
        self.start <= column && column < self.end()
    }

    pub const fn count(self) -> ColumnCount {
        self.count
    }

    /// The column after the last one, which is `start` for an empty span.
    pub const fn end(self) -> ColumnPosition {
        ColumnPosition::from_index(self.start.index() + self.count.get())
    }

    pub const fn is_empty(self) -> bool {
        self.count.is_zero()
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.start < other.end() && other.start < self.end()
    }

    /// The first `count` columns and the rest, which is empty when there are no more.
    pub fn split_at(self, count: ColumnCount) -> (Self, Self) {
        let count = count.min(self.count);
        let middle = ColumnPosition::from_index(self.start.index() + count.get());
        (
            Self::between(self.start, middle),
            Self::between(middle, self.end()),
        )
    }

    pub const fn start(self) -> ColumnPosition {
        self.start
    }

    /// The part inside `outer`, counted from where `outer` starts. An empty span is inside at either edge too.
    pub fn within(self, outer: Self) -> Option<Self> {
        let start = self.start.max(outer.start).index();
        let end = self.end().min(outer.end()).index();
        let count = ColumnCount::new(end.checked_sub(start)?);
        if count.is_zero() && !self.is_empty() {
            return None;
        }
        Self::new(
            ColumnPosition::from_index(start - outer.start.index()),
            count,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAST: ColumnPosition = ColumnPosition::from_index(u32::MAX - 1);

    #[test]
    fn a_span_ends_before_its_later_column() {
        let [start, end] = [2, 5].map(ColumnPosition::from_index);
        let span = ColumnSpan::between(end, start);
        assert_eq!(span, ColumnSpan::between(start, end));
        assert_eq!(Some(span), ColumnSpan::new(start, ColumnCount::new(3)));
        assert_eq!((span.start(), span.end()), (start, end));
        assert_eq!(span.count(), ColumnCount::new(3));
        let covers = [1, 2, 4, 5].map(|column| span.contains(ColumnPosition::from_index(column)));
        assert_eq!(covers, [false, true, true, false]);
    }

    #[test]
    fn a_span_never_ends_past_the_last_column() {
        let whole = ColumnSpan::between(ColumnPosition::START, LAST);
        assert_eq!(whole.end(), LAST);
        assert_eq!(
            ColumnSpan::new(LAST, ColumnCount::ZERO),
            Some(ColumnSpan::between(LAST, LAST))
        );
        assert_eq!(ColumnSpan::new(LAST, ColumnCount::ONE), None);
        assert_eq!(whole.checked_extend(ColumnCount::ONE), None);
        let two = ColumnSpan::from_indexes(3..5);
        assert_eq!(
            two.checked_extend(ColumnCount::new(4)),
            Some(ColumnSpan::from_indexes(3..9))
        );
    }

    #[test]
    fn an_empty_span_covers_no_column() {
        let caret = ColumnPosition::from_index(3);
        let empty = ColumnSpan::between(caret, caret);
        assert!(empty.is_empty());
        assert!(!empty.contains(caret));
        assert_eq!((empty.start(), empty.end()), (caret, caret));
    }

    #[test]
    fn spans_that_only_touch_do_not_overlap() {
        let [a, b, c, d] = [2, 4, 5, 8].map(ColumnPosition::from_index);
        let span = ColumnSpan::between(b, d);
        assert!(!span.overlaps(ColumnSpan::between(a, b)));
        assert!(span.overlaps(ColumnSpan::between(a, c)));
        assert!(ColumnSpan::between(a, c).overlaps(span));
    }

    #[test]
    fn a_split_shares_every_column_between_its_halves() {
        let [start, middle, end] = [3, 7, 10].map(ColumnPosition::from_index);
        let span = ColumnSpan::between(start, end);
        assert_eq!(
            span.split_at(ColumnCount::new(4)),
            (
                ColumnSpan::between(start, middle),
                ColumnSpan::between(middle, end)
            )
        );
        assert_eq!(
            span.split_at(ColumnCount::MAX),
            (span, ColumnSpan::between(end, end))
        );
    }

    #[test]
    fn a_span_within_another_counts_from_its_start() {
        let within = |[start, end]: [u32; 2], [outer_start, outer_end]: [u32; 2]| {
            let [start, end, outer_start, outer_end] =
                [start, end, outer_start, outer_end].map(ColumnPosition::from_index);
            ColumnSpan::between(start, end)
                .within(ColumnSpan::between(outer_start, outer_end))
                .map(|span| [span.start(), span.end()].map(ColumnPosition::index))
        };
        assert_eq!(within([2, 8], [4, 10]), Some([0, 4]));
        assert_eq!(within([6, 12], [4, 10]), Some([2, 6]));
        for outside in [[2, 4], [10, 12], [0, 1]] {
            assert_eq!(within(outside, [4, 10]), None);
        }
        for (caret, shown) in [(4, Some([0, 0])), (6, Some([2, 2])), (10, Some([6, 6]))] {
            assert_eq!(within([caret, caret], [4, 10]), shown);
        }
        for outside in [3, 11] {
            assert_eq!(within([outside, outside], [4, 10]), None);
        }
    }

    #[test]
    fn a_span_starts_and_ends_at_its_indexes() {
        let [start, end] = [2, 5].map(ColumnPosition::from_index);
        let span = ColumnSpan::from_indexes(2..5);
        assert_eq!((span.start(), span.end()), (start, end));
        assert!(ColumnSpan::from_indexes(2..2).is_empty());
    }
}
