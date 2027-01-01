use std::fmt;
use std::iter::Sum;

use serde::{Deserialize, Serialize};

/// How many lines there are, as opposed to which one a `LinePosition` is.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct LineCount(u32);

impl LineCount {
    pub const MAX: Self = Self(u32::MAX);
    pub const ONE: Self = Self(1);
    pub const ZERO: Self = Self(0);

    pub const fn new(count: u32) -> Self {
        Self(count)
    }

    /// The lines in a collection of this length. Panics when there are more than a `u32` counts.
    pub const fn from_len(len: usize) -> Self {
        assert!(len <= u32::MAX as usize, "too many lines to count");
        Self(len as u32)
    }

    pub const fn checked_add(self, more: Self) -> Option<Self> {
        match self.0.checked_add(more.0) {
            Some(count) => Some(Self(count)),
            None => None,
        }
    }

    /// `None` when `fewer` is more than there are.
    pub const fn checked_sub(self, fewer: Self) -> Option<Self> {
        match self.0.checked_sub(fewer.0) {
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

    /// The length of a collection with one item for each line.
    pub const fn to_usize(self) -> usize {
        self.0 as usize
    }
}

impl fmt::Display for LineCount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// Stops at the largest count, as `saturating_add` does.
impl Sum for LineCount {
    fn sum<I: Iterator<Item = Self>>(counts: I) -> Self {
        counts.fold(Self::ZERO, Self::saturating_add)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_never_wraps_around() {
        let [two, three] = [2, 3].map(LineCount::new);
        assert_eq!(two.checked_add(LineCount::ONE), Some(three));
        assert_eq!(LineCount::MAX.checked_add(LineCount::ONE), None);
        assert_eq!(
            LineCount::MAX.saturating_add(LineCount::ONE),
            LineCount::MAX
        );
        assert_eq!(three.checked_sub(two), Some(LineCount::ONE));
        assert_eq!(two.checked_sub(three), None);
        assert_eq!(two.saturating_sub(three), LineCount::ZERO);
        assert_eq!(
            [two, three].into_iter().sum::<LineCount>(),
            LineCount::new(5)
        );
        assert_eq!(
            [LineCount::MAX, two].into_iter().sum::<LineCount>(),
            LineCount::MAX
        );
    }

    #[test]
    fn a_count_is_stored_as_a_plain_number() {
        let count = LineCount::new(12);
        assert_eq!(serde_json::to_string(&count).unwrap(), "12");
        assert_eq!(serde_json::from_str::<LineCount>("12").unwrap(), count);
    }
}
