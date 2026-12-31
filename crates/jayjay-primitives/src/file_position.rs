use std::error::Error;
use std::fmt;
use std::num::ParseIntError;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

use crate::{ColumnCount, LineCount};

/// A line, which code counts from zero with `index`, and people and editors count from one with `number`; the last index is `u32::MAX - 1`, so every line has a number.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LinePosition(u32);

impl LinePosition {
    pub const START: Self = Self(0);

    /// Every line, starting with the first.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..u32::MAX).map(Self)
    }

    pub const fn from_index(index: u32) -> Self {
        assert!(index < u32::MAX, "no line has this index");
        Self(index)
    }

    /// `None` for zero, which numbers no line.
    pub const fn from_number(number: u32) -> Option<Self> {
        match number.checked_sub(1) {
            Some(index) => Some(Self(index)),
            None => None,
        }
    }

    /// The line `lines` further down, or `None` past the last one.
    pub const fn checked_add(self, lines: LineCount) -> Option<Self> {
        match self.0.checked_add(lines.get()) {
            Some(index) if index < u32::MAX => Some(Self(index)),
            _ => None,
        }
    }

    /// How many lines down, or up, the other one is.
    pub const fn distance(self, other: Self) -> LineCount {
        LineCount::new(self.0.abs_diff(other.0))
    }

    pub const fn index(self) -> u32 {
        self.0
    }

    /// The line after this one, or `None` after the last one.
    pub const fn next(self) -> Option<Self> {
        self.checked_add(LineCount::ONE)
    }

    pub const fn number(self) -> u32 {
        self.0 + 1
    }
}

impl fmt::Display for LinePosition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.number().fmt(f)
    }
}

/// Reads a line number, as `Display` writes it.
impl FromStr for LinePosition {
    type Err = ParseLinePositionError;

    fn from_str(number: &str) -> Result<Self, Self::Err> {
        let number = number.parse().map_err(ParseLinePositionError::Number)?;
        Self::from_number(number).ok_or(ParseLinePositionError::Zero)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseLinePositionError {
    Number(ParseIntError),
    Zero,
}

impl fmt::Display for ParseLinePositionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(error) => error.fmt(f),
            Self::Zero => f.write_str("line numbers start at 1"),
        }
    }
}

impl Error for ParseLinePositionError {}

/// Stored and sent as the line number.
impl Serialize for LinePosition {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u32(self.number())
    }
}

impl<'de> Deserialize<'de> for LinePosition {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::from_number(u32::deserialize(deserializer)?)
            .ok_or_else(|| de::Error::custom(ParseLinePositionError::Zero))
    }
}

/// A column, counted like a `LinePosition`. Its unit, such as display cells or UTF-16 code units, is up to whoever made it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ColumnPosition(u32);

impl ColumnPosition {
    pub const START: Self = Self(0);

    pub const fn from_index(index: u32) -> Self {
        assert!(index < u32::MAX, "no column has this index");
        Self(index)
    }

    /// `None` for zero, which numbers no column.
    pub const fn from_number(number: u32) -> Option<Self> {
        match number.checked_sub(1) {
            Some(index) => Some(Self(index)),
            None => None,
        }
    }

    /// The column `columns` further along, or `None` past the last one.
    pub const fn checked_add(self, columns: ColumnCount) -> Option<Self> {
        match self.0.checked_add(columns.get()) {
            Some(index) if index < u32::MAX => Some(Self(index)),
            _ => None,
        }
    }

    /// How many columns further along, or back, the other one is.
    pub const fn distance(self, other: Self) -> ColumnCount {
        ColumnCount::new(self.0.abs_diff(other.0))
    }

    pub const fn index(self) -> u32 {
        self.0
    }

    pub const fn number(self) -> u32 {
        self.0 + 1
    }
}

/// A line and column. Ordered as it reads, and shown as `line:column` numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FilePosition {
    line: LinePosition,
    column: ColumnPosition,
}

impl FilePosition {
    pub const fn new(line: LinePosition, column: ColumnPosition) -> Self {
        Self { line, column }
    }

    pub const fn from_indexes(line: u32, column: u32) -> Self {
        Self::new(
            LinePosition::from_index(line),
            ColumnPosition::from_index(column),
        )
    }

    /// The place `columns` further along the same line, or `None` past the last column.
    pub const fn advance_columns(self, columns: ColumnCount) -> Option<Self> {
        match self.column.checked_add(columns) {
            Some(column) => Some(self.with_column(column)),
            None => None,
        }
    }

    pub const fn column(self) -> ColumnPosition {
        self.column
    }

    pub const fn line(self) -> LinePosition {
        self.line
    }

    /// Another place on the same line.
    pub const fn with_column(self, column: ColumnPosition) -> Self {
        Self::new(self.line, column)
    }

    /// The same column of another line.
    pub const fn with_line(self, line: LinePosition) -> Self {
        Self::new(line, self.column)
    }
}

impl fmt::Display for FilePosition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line.number(), self.column.number())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indexes_count_from_zero_and_numbers_from_one() {
        let first = LinePosition::from_index(0);
        assert_eq!((first.index(), first.number()), (0, 1));
        assert_eq!(LinePosition::from_number(1), Some(first));
        assert_eq!(LinePosition::from_number(0), None);
        let first = ColumnPosition::from_index(0);
        assert_eq!((first.index(), first.number()), (0, 1));
        assert_eq!(ColumnPosition::from_number(1), Some(first));
        assert_eq!(ColumnPosition::from_number(0), None);
    }

    #[test]
    fn a_line_position_parses_from_the_number_it_shows() {
        let line = LinePosition::from_index(41);
        assert_eq!(line.to_string().parse(), Ok(line));
        let error = |text: &str| text.parse::<LinePosition>().unwrap_err().to_string();
        assert_eq!(error("0"), "line numbers start at 1");
        assert_eq!(error("nope"), "invalid digit found in string");
    }

    #[test]
    fn a_file_position_orders_by_line_and_shows_numbers() {
        let at = FilePosition::from_indexes;
        assert!(at(1, 9) < at(2, 0));
        assert!(at(2, 0) < at(2, 1));
        assert_eq!(at(41, 6).to_string(), "42:7");
    }

    #[test]
    fn moving_past_the_last_line_or_column_gives_none() {
        let last = LinePosition::from_number(u32::MAX).unwrap();
        assert_eq!(last.number(), u32::MAX);
        assert_eq!(last.next(), None);
        assert_eq!(
            LinePosition::from_index(5).checked_add(LineCount::MAX),
            None
        );
        let last = ColumnPosition::from_number(u32::MAX).unwrap();
        assert_eq!(last.checked_add(ColumnCount::ONE), None);
        assert_eq!(
            FilePosition::new(LinePosition::START, last).advance_columns(ColumnCount::ONE),
            None
        );
    }

    #[test]
    fn a_distance_is_the_same_both_ways() {
        let [a, b] = [3, 8].map(LinePosition::from_index);
        assert_eq!(
            (a.distance(b), b.distance(a)),
            (LineCount::new(5), LineCount::new(5))
        );
        let [a, b] = [3, 8].map(ColumnPosition::from_index);
        assert_eq!(
            (a.distance(b), b.distance(a)),
            (ColumnCount::new(5), ColumnCount::new(5))
        );
    }

    #[test]
    fn a_moved_position_keeps_its_other_coordinate() {
        let position = FilePosition::from_indexes(3, 5);
        assert_eq!(
            position.advance_columns(ColumnCount::new(2)),
            Some(FilePosition::from_indexes(3, 7))
        );
        let line = LinePosition::from_index(8);
        assert_eq!(position.with_line(line), FilePosition::from_indexes(8, 5));
        assert_eq!(
            position.with_column(ColumnPosition::START),
            FilePosition::from_indexes(3, 0)
        );
    }
}
