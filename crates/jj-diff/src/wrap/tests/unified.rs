use crate::types::{
    ColumnCount, ColumnPosition, ColumnSpan, DiffSpanStyle, LinePosition, MovedRow,
};

use super::super::wrap_diff_lines;
use super::fixtures::diff_line;

#[test]
fn wrap_diff_lines_emits_continuation_rows_without_line_numbers() {
    let line = diff_line(
        "abcdefghij",
        LinePosition::from_number(12),
        LinePosition::from_number(14),
        DiffSpanStyle::Added,
    );
    let wrapped = wrap_diff_lines(&[line], ColumnCount::new(4), ColumnCount::ZERO);

    assert_eq!(wrapped.len(), 3);
    let texts: Vec<String> = wrapped.iter().map(|w| w.line.text()).collect();
    assert_eq!(texts, vec!["abcd", "efgh", "ij"]);
    assert_eq!(
        wrapped[0].line.new_line_position,
        LinePosition::from_number(14)
    );
    assert_eq!(wrapped[1].line.new_line_position, None);
    assert_eq!(
        wrapped[2].columns,
        ColumnSpan::between(
            ColumnPosition::from_index(8),
            ColumnPosition::from_index(10)
        )
    );
}

#[test]
fn moved_block_first_rows_leave_room_for_their_jump_label() {
    let moved = |line_position, len, starts_block| {
        let mut line = diff_line(
            &"a".repeat(len),
            Some(line_position),
            None,
            DiffSpanStyle::Removed,
        );
        line.moved = Some(MovedRow {
            counterpart_line: LinePosition::from_index(8),
            starts_block,
        });
        line
    };
    let rows: Vec<_> = wrap_diff_lines(
        &[
            moved(LinePosition::from_index(0), 45, true),
            moved(LinePosition::from_index(1), 25, false),
        ],
        ColumnCount::new(30),
        ColumnCount::new(10),
    )
    .iter()
    .map(|w| (w.line_position, w.columns.count()))
    .collect();
    assert_eq!(
        rows,
        [
            (LinePosition::from_index(0), ColumnCount::new(20)),
            (LinePosition::from_index(0), ColumnCount::new(25)),
            (LinePosition::from_index(1), ColumnCount::new(25)),
        ]
    );
}

#[test]
fn tabs_wrap_as_four_cells() {
    let line = diff_line(
        "\tab\tc",
        LinePosition::from_number(1),
        LinePosition::from_number(1),
        DiffSpanStyle::Added,
    );
    let wrapped = wrap_diff_lines(&[line], ColumnCount::new(6), ColumnCount::ZERO);

    let texts: Vec<String> = wrapped.iter().map(|w| w.line.text()).collect();
    assert_eq!(texts, vec!["\tab", "\tc"]);
    assert_eq!(wrapped[0].line_columns, ColumnCount::new(11));
    assert_eq!(
        wrapped[1].columns,
        ColumnSpan::between(
            ColumnPosition::from_index(6),
            ColumnPosition::from_index(11)
        )
    );
}
