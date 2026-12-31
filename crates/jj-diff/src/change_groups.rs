use super::types::{ChangeGroup, DiffLine, DiffSide, DiffSpanStyle, LinePosition, LineSpan};

/// The canonical group index used by review marks and notes across SwiftUI and CLI surfaces.
pub fn change_groups(lines: &[DiffLine]) -> Vec<ChangeGroup> {
    change_group_spans(lines)
        .into_iter()
        .zip(0..)
        .map(|(span, index)| build_change_group(index, span, lines))
        .collect()
}

/// Scans spans first and materializes only the matching group's payload, so reconciling a note does not clone every changed line's text.
pub fn change_group_for_anchor(
    lines: &[DiffLine],
    side: DiffSide,
    line_position: LinePosition,
    anchor_excerpt: &str,
) -> Option<ChangeGroup> {
    change_group_spans(lines)
        .into_iter()
        .zip(0..)
        .find(|(span, _)| {
            lines[span.indexes()]
                .iter()
                .any(|line| line_matches_anchor(line, side, line_position, anchor_excerpt))
        })
        .map(|(span, index)| build_change_group(index, span, lines))
}

/// Each run of changed lines.
pub(crate) fn change_group_spans(lines: &[DiffLine]) -> Vec<LineSpan> {
    let mut start = 0;
    let mut spans = Vec::new();
    for run in lines.chunk_by(|a, b| a.is_changed() == b.is_changed()) {
        let end = start + run.len();
        if run[0].is_changed() {
            let [first, last] =
                [start, end - 1].map(|index| LinePosition::from_index(index as u32));
            spans.push(LineSpan::through(first, last));
        }
        start = end;
    }
    spans
}

fn build_change_group(index: u32, span: LineSpan, lines: &[DiffLine]) -> ChangeGroup {
    let group_lines = &lines[span.indexes()];
    let anchor = group_lines
        .iter()
        .find_map(anchor_for_line)
        .expect("change group must contain a changed line with a line number");

    ChangeGroup {
        index,
        lines: span,
        anchor_side: anchor.0,
        anchor_line: anchor.1,
        anchor_excerpt: anchor.2,
        anchor_context: group_lines.iter().map(DiffLine::text).collect(),
    }
}

fn anchor_for_line(line: &DiffLine) -> Option<(DiffSide, LinePosition, String)> {
    let (side, line_position) = line.anchor_side_and_position()?;
    Some((side, line_position, line.text()))
}

fn line_matches_anchor(
    line: &DiffLine,
    side: DiffSide,
    line_position: LinePosition,
    anchor_excerpt: &str,
) -> bool {
    match (side, line.style) {
        (DiffSide::Old, DiffSpanStyle::Removed) => {
            line.old_line_position == Some(line_position) && line.text() == anchor_excerpt
        }
        (DiffSide::New, DiffSpanStyle::Added) => {
            line.new_line_position == Some(line_position) && line.text() == anchor_excerpt
        }
        _ => false,
    }
}
