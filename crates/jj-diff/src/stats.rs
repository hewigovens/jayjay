use super::line_diff::{LineOp, line_diff};
use super::types::LineCount;

/// Insertion/deletion counts matching the rendered diff rows, including the active whitespace mode.
pub fn count_changed_lines(
    old: &str,
    new: &str,
    ignore_whitespace: bool,
) -> (LineCount, LineCount) {
    let mut insertions = LineCount::ZERO;
    let mut deletions = LineCount::ZERO;
    for op in line_diff(old, new, ignore_whitespace) {
        match op {
            LineOp::Add => insertions = insertions.saturating_add(LineCount::ONE),
            LineOp::Remove => deletions = deletions.saturating_add(LineCount::ONE),
            LineOp::Equal => {}
        }
    }
    (insertions, deletions)
}
