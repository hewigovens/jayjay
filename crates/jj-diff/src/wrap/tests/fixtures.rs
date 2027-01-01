use crate::side_by_side::RowSide;
use crate::syntax::SyntaxToken;
use crate::types::{ConflictLineKind, DiffLine, DiffSpan, DiffSpanStyle, LinePosition};

pub(super) fn diff_line(
    text: &str,
    old_line_position: Option<LinePosition>,
    new_line_position: Option<LinePosition>,
    style: DiffSpanStyle,
) -> DiffLine {
    DiffLine {
        old_line_position,
        new_line_position,
        style,
        spans: vec![span(text, style)],
        conflict_kind: ConflictLineKind::None,
        no_eof_newline: false,
        context_region: None,
        moved: None,
        reflowed: false,
    }
}

pub(super) fn conflict_line(
    text: &str,
    style: DiffSpanStyle,
    conflict_kind: ConflictLineKind,
) -> DiffLine {
    DiffLine {
        old_line_position: None,
        new_line_position: Some(LinePosition::START),
        style,
        spans: vec![span(text, style)],
        conflict_kind,
        no_eof_newline: false,
        context_region: None,
        moved: None,
        reflowed: false,
    }
}

pub(super) fn row_side(
    line_position: Option<LinePosition>,
    text: &str,
    style: DiffSpanStyle,
) -> RowSide {
    RowSide {
        line_position,
        spans: vec![span(text, style)],
        style,
        conflict_kind: ConflictLineKind::None,
        moved: None,
        reflowed: false,
    }
}

pub(super) fn span(text: &str, style: DiffSpanStyle) -> DiffSpan {
    DiffSpan {
        text: text.to_owned(),
        style,
        token: SyntaxToken::Plain,
        tooltip: None,
    }
}
