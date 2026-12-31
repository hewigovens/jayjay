use unicode_segmentation::UnicodeSegmentation;

use super::chunks::grapheme_width;
use crate::types::{ColumnPosition, ColumnSpan};

/// A character of a displayed line and the columns it fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraphemeCell<'a> {
    pub text: &'a str,
    pub columns: ColumnSpan,
}

impl<'a> GraphemeCell<'a> {
    /// The characters of `text`, the first of which starts at `start`.
    pub fn all_in(text: &'a str, start: ColumnPosition) -> impl Iterator<Item = Self> {
        text.graphemes(true).scan(start, |next, text| {
            let columns = ColumnSpan::new(*next, grapheme_width(text))?;
            *next = columns.end();
            Some(Self { text, columns })
        })
    }
}
