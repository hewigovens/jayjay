use jayjay_core::diff::{DiffLine, LineCount, LineSpan, change_groups};

/// A single changed line is not worth calling a group.
pub(crate) fn selection_covers_whole_change_group(
    display_lines: &[DiffLine],
    selected: LineSpan,
) -> bool {
    selected.count() > LineCount::ONE
        && change_groups(display_lines)
            .iter()
            .any(|group| group.lines == selected)
}
