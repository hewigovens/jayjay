use jayjay_core::diff::{
    ColumnSpan, ConflictLineKind, DiffLine, DiffSpan, DiffSpanStyle, LinePosition, WrappedDiffLine,
    syntax::SyntaxToken,
};
use jayjay_review::{NoteEntry, NoteSide, NoteStatus, ReviewNoteStatus};

pub(super) fn line(
    style: DiffSpanStyle,
    old_line_position: Option<LinePosition>,
    new_line_position: Option<LinePosition>,
    text: &str,
) -> DiffLine {
    DiffLine {
        old_line_position,
        new_line_position,
        style,
        spans: vec![DiffSpan {
            text: text.to_owned(),
            style,
            token: SyntaxToken::Plain,
            tooltip: None,
        }],
        conflict_kind: ConflictLineKind::None,
        no_eof_newline: false,
        context_region: None,
        moved: None,
        reflowed: false,
    }
}

/// A tiny two-line diff: line 1 unchanged context, line 2 added; short enough that wrap never splits the added line.
pub(super) fn display_lines() -> Vec<DiffLine> {
    vec![
        line(
            DiffSpanStyle::Context,
            LinePosition::from_number(1),
            LinePosition::from_number(1),
            "unchanged",
        ),
        line(
            DiffSpanStyle::Added,
            None,
            LinePosition::from_number(2),
            "added line",
        ),
    ]
}

pub(super) fn wrapped(lines: &[DiffLine]) -> Vec<WrappedDiffLine> {
    LinePosition::all()
        .zip(lines)
        .map(|(line_position, line)| {
            let columns = ColumnSpan::from_indexes(0..line.text().chars().count());
            WrappedDiffLine {
                line_position,
                line_columns: columns.count(),
                columns,
                line: line.clone(),
            }
        })
        .collect()
}

pub(super) fn note(
    id: &str,
    side: NoteSide,
    line: LinePosition,
    body: &str,
    status: NoteStatus,
    resolved: bool,
) -> ReviewNoteStatus {
    ReviewNoteStatus {
        note: NoteEntry {
            id: id.to_owned(),
            change_id: "c1".to_owned(),
            path: "a.txt".to_owned(),
            identity: "id-1".to_owned(),
            side,
            line,
            anchor_excerpt: String::new(),
            anchor_context: Vec::new(),
            ignore_whitespace: false,
            body: body.to_owned(),
            created_at_ms: 0,
            updated_at_ms: 0,
            resolved,
            resolved_at_ms: None,
        },
        status,
        group_index: Some(0),
    }
}
