use std::fmt;
use std::iter::Sum;

/// How many columns wide something is, in the unit of the `ColumnPosition`s it is used with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ColumnCount(u32);

impl ColumnCount {
    pub const MAX: Self = Self(u32::MAX);
    pub const ONE: Self = Self(1);
    pub const ZERO: Self = Self(0);

    pub const fn new(count: u32) -> Self {
        Self(count)
    }

    /// The columns in a collection of this length. Panics when there are more than a `u32` counts.
    pub const fn from_len(len: usize) -> Self {
        assert!(len <= u32::MAX as usize, "too many columns to count");
        Self(len as u32)
    }

    pub const fn checked_add(self, more: Self) -> Option<Self> {
        match self.0.checked_add(more.0) {
            Some(count) => Some(Self(count)),
            None => None,
        }
    }

    pub const fn get(self) -> u32 {
        self.0
    }

    pub const fn is_zero(self) -> bool {
        self.0 == 0
    }

    /// Stops at the largest count.
    pub const fn saturating_add(self, more: Self) -> Self {
        Self(self.0.saturating_add(more.0))
    }

    /// Stops at zero.
    pub const fn saturating_sub(self, fewer: Self) -> Self {
        Self(self.0.saturating_sub(fewer.0))
    }

    /// The length of a collection with one item for each column.
    pub const fn to_usize(self) -> usize {
        self.0 as usize
    }
}

impl fmt::Display for ColumnCount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// Stops at the largest count, as `saturating_add` does.
impl Sum for ColumnCount {
    fn sum<I: Iterator<Item = Self>>(counts: I) -> Self {
        counts.fold(Self::ZERO, Self::saturating_add)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_never_wraps_around() {
        let [two, three] = [2, 3].map(ColumnCount::new);
        assert_eq!(two.checked_add(ColumnCount::ONE), Some(three));
        assert_eq!(ColumnCount::MAX.checked_add(ColumnCount::ONE), None);
        assert_eq!(
            ColumnCount::MAX.saturating_add(ColumnCount::ONE),
            ColumnCount::MAX
        );
        assert_eq!(two.saturating_sub(three), ColumnCount::ZERO);
        assert_eq!(
            [two, three].into_iter().sum::<ColumnCount>(),
            ColumnCount::new(5)
        );
        assert_eq!(
            [ColumnCount::MAX, two].into_iter().sum::<ColumnCount>(),
            ColumnCount::MAX
        );
    }
}
