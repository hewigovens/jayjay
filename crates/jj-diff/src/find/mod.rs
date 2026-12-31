//! Text search over the display lines of a diff.

mod folded_line;
mod matches;

pub use matches::{FindMatch, find_matches};

#[cfg(test)]
mod tests;
