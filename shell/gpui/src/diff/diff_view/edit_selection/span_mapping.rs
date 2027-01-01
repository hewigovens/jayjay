use std::collections::HashSet;

use jayjay_core::diff::{DiffLine, DiffSpanStyle, LinePosition, LineSpan, compute_file_diff_full};
use jayjay_core::{DiffEditSpan, diff_edit_spans};

/// Matches by (style, old_line_position, new_line_position): collapsing only elides unchanged context and never renumbers changed lines.
pub(crate) fn display_span_to_diff_edit_spans(
    path: &str,
    display_lines: &[DiffLine],
    old_content: &str,
    new_content: &str,
    ignore_whitespace: bool,
    display_span: LineSpan,
) -> Vec<DiffEditSpan> {
    let selected_keys: HashSet<ChangedLineKey> = display_span
        .indexes()
        .filter_map(|ix| display_lines.get(ix))
        .filter_map(ChangedLineKey::for_line)
        .collect();
    if selected_keys.is_empty() {
        return Vec::new();
    }

    let full = compute_file_diff_full(path, old_content, new_content, ignore_whitespace);
    let full_line_positions: Vec<LinePosition> = LinePosition::all()
        .zip(&full.lines)
        .filter(|(_, line)| {
            ChangedLineKey::for_line(line).is_some_and(|key| selected_keys.contains(&key))
        })
        .map(|(position, _)| position)
        .collect();

    diff_edit_spans(full_line_positions)
}

#[derive(PartialEq, Eq, Hash, Clone, Copy)]
struct ChangedLineKey {
    added: bool,
    old_line_position: Option<LinePosition>,
    new_line_position: Option<LinePosition>,
}

impl ChangedLineKey {
    fn for_line(line: &DiffLine) -> Option<Self> {
        match line.style {
            DiffSpanStyle::Added => Some(Self {
                added: true,
                old_line_position: line.old_line_position,
                new_line_position: line.new_line_position,
            }),
            DiffSpanStyle::Removed => Some(Self {
                added: false,
                old_line_position: line.old_line_position,
                new_line_position: line.new_line_position,
            }),
            _ => None,
        }
    }
}
