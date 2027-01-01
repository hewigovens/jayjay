//! Text search over the display lines of a diff.

mod folded_line;
mod joined_lines;
mod matches;

pub use matches::{FindFragment, FindMatch, find_matches};

#[cfg(test)]
mod tests;
