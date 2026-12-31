use crate::side_by_side::{RowSide, SideBySideRow, build_side_by_side_rows};
use crate::types::{
    ColumnCount, ColumnSpan, ConflictLineKind, DiffSide, DiffSpanStyle, FilePosition, LinePosition,
    MovedRow,
};

use super::super::{
    WrappedSide, sbs_line_to_row, visual_index_for_line, visual_index_for_sbs_row, wrap_diff_lines,
    wrap_sbs_rows,
};
use super::fixtures::{conflict_line, diff_line, row_side, span};

#[test]
fn wrap_sbs_rows_pads_to_tallest_side_and_blanks_continuation_line_position() {
    let row = SideBySideRow {
        old: row_side(
            LinePosition::from_number(10),
            "abcdefgh",
            DiffSpanStyle::Removed,
        ),
        new: row_side(LinePosition::from_number(10), "wxyz", DiffSpanStyle::Added),
        full_width: false,
        context_region: None,
    };
    let separator = SideBySideRow {
        old: row_side(None, "12 lines hidden", DiffSpanStyle::Separator),
        new: row_side(None, "12 lines hidden", DiffSpanStyle::Separator),
        full_width: false,
        context_region: None,
    };
    let wrapped = wrap_sbs_rows(
        &[row, separator],
        ColumnCount::new(3),
        ColumnCount::new(3),
        ColumnCount::ZERO,
    );

    assert_eq!(wrapped.len(), 4);
    let old_texts: Vec<String> = wrapped.iter().map(|w| w.row.old.text()).collect();
    let new_texts: Vec<String> = wrapped.iter().map(|w| w.row.new.text()).collect();
    assert_eq!(old_texts, vec!["abc", "def", "gh", "12 lines hidden"]);
    assert_eq!(new_texts, vec!["wxy", "z", "", "12 lines hidden"]);
    assert_eq!(
        wrapped[0].row.old.line_position,
        LinePosition::from_number(10)
    );
    assert_eq!(wrapped[1].row.old.line_position, None);
    assert_eq!(
        wrapped
            .iter()
            .map(|w| (w.row_position, side_cols(&w.old), side_cols(&w.new)))
            .collect::<Vec<_>>(),
        vec![
            (
                LinePosition::from_index(0),
                (ColumnCount::new(8), ColumnSpan::from_indexes(0..3)),
                (ColumnCount::new(4), ColumnSpan::from_indexes(0..3))
            ),
            (
                LinePosition::from_index(0),
                (ColumnCount::new(8), ColumnSpan::from_indexes(3..6)),
                (ColumnCount::new(4), ColumnSpan::from_indexes(3..4))
            ),
            (
                LinePosition::from_index(0),
                (ColumnCount::new(8), ColumnSpan::from_indexes(6..8)),
                (ColumnCount::new(4), ColumnSpan::from_indexes(0..0))
            ),
            (
                LinePosition::from_index(1),
                (ColumnCount::new(15), ColumnSpan::from_indexes(0..15)),
                (ColumnCount::new(15), ColumnSpan::from_indexes(0..15))
            ),
        ]
    );
}

fn side_cols(side: &WrappedSide) -> (ColumnCount, ColumnSpan) {
    (side.line_columns, side.columns)
}

#[test]
fn visual_index_finds_the_wrapped_position_of_a_column() {
    // Unified: a long Added line in the middle inflates the visual count.
    let lines = vec![
        diff_line(
            "foo",
            LinePosition::from_number(1),
            LinePosition::from_number(1),
            DiffSpanStyle::Context,
        ),
        diff_line(
            "abcdefgh",
            LinePosition::from_number(2),
            LinePosition::from_number(2),
            DiffSpanStyle::Added,
        ),
        diff_line(
            "bar",
            LinePosition::from_number(3),
            LinePosition::from_number(3),
            DiffSpanStyle::Context,
        ),
    ];
    let unified = wrap_diff_lines(&lines, ColumnCount::new(3), ColumnCount::ZERO);
    assert_eq!(
        visual_index_for_line(&unified, FilePosition::from_indexes(0, 0)),
        0
    );
    assert_eq!(
        visual_index_for_line(&unified, FilePosition::from_indexes(1, 0)),
        1
    );
    assert_eq!(
        visual_index_for_line(&unified, FilePosition::from_indexes(1, 2)),
        1
    );
    assert_eq!(
        visual_index_for_line(&unified, FilePosition::from_indexes(1, 3)),
        2
    );
    assert_eq!(
        visual_index_for_line(&unified, FilePosition::from_indexes(1, 8)),
        3
    );
    assert_eq!(
        visual_index_for_line(&unified, FilePosition::from_indexes(2, 0)),
        4
    );

    // SBS: same shape across the row pairing.
    let rows = vec![
        SideBySideRow {
            old: row_side(
                LinePosition::from_number(1),
                "abcdefgh",
                DiffSpanStyle::Removed,
            ),
            new: row_side(LinePosition::from_number(1), "wxyz", DiffSpanStyle::Added),
            full_width: false,
            context_region: None,
        },
        SideBySideRow {
            old: row_side(LinePosition::from_number(2), "ok", DiffSpanStyle::Context),
            new: row_side(LinePosition::from_number(2), "ok", DiffSpanStyle::Context),
            full_width: false,
            context_region: None,
        },
    ];
    let sbs = wrap_sbs_rows(
        &rows,
        ColumnCount::new(3),
        ColumnCount::new(3),
        ColumnCount::ZERO,
    );
    assert_eq!(
        visual_index_for_sbs_row(&sbs, FilePosition::from_indexes(0, 0), DiffSide::Old),
        0
    );
    assert_eq!(
        visual_index_for_sbs_row(&sbs, FilePosition::from_indexes(0, 7), DiffSide::Old),
        2
    );
    // The new side ends a row earlier, so its padding row holds none of its columns.
    assert_eq!(
        visual_index_for_sbs_row(&sbs, FilePosition::from_indexes(0, 4), DiffSide::New),
        1
    );
    assert_eq!(
        visual_index_for_sbs_row(&sbs, FilePosition::from_indexes(1, 0), DiffSide::New),
        3
    );
    // Out-of-range falls back to the requested ix.
    assert_eq!(
        visual_index_for_sbs_row(&sbs, FilePosition::from_indexes(99, 0), DiffSide::New),
        99
    );
}

#[test]
fn wrap_sbs_rows_splits_full_width_conflicts_across_both_panes() {
    let row = SideBySideRow {
        old: RowSide::default(),
        new: RowSide {
            line_position: LinePosition::from_number(4),
            spans: vec![span("abcdefghijkl", DiffSpanStyle::Added)],
            style: DiffSpanStyle::Added,
            conflict_kind: ConflictLineKind::Content,
            moved: None,
            reflowed: false,
        },
        full_width: true,
        context_region: None,
    };

    let wrapped = wrap_sbs_rows(
        &[row],
        ColumnCount::new(4),
        ColumnCount::new(4),
        ColumnCount::ZERO,
    );

    assert_eq!(wrapped.len(), 2);
    assert_eq!(wrapped[0].row.old.text(), "abcd");
    assert_eq!(wrapped[0].row.new.text(), "efgh");
    assert_eq!(wrapped[1].row.old.text(), "ijkl");
    assert_eq!(wrapped[1].row.new.text(), "");
    assert_eq!(
        wrapped
            .iter()
            .map(|w| (side_cols(&w.old), side_cols(&w.new)))
            .collect::<Vec<_>>(),
        vec![
            (
                (ColumnCount::new(12), ColumnSpan::from_indexes(0..4)),
                (ColumnCount::new(12), ColumnSpan::from_indexes(4..8))
            ),
            (
                (ColumnCount::new(12), ColumnSpan::from_indexes(8..12)),
                (ColumnCount::new(12), ColumnSpan::from_indexes(12..12))
            )
        ]
    );
    assert!(wrapped.iter().all(|row| row.row.full_width));
    assert!(
        wrapped
            .iter()
            .all(|row| row.row.old.conflict_kind == ConflictLineKind::Content)
    );
    assert!(
        wrapped
            .iter()
            .all(|row| row.row.new.conflict_kind == ConflictLineKind::Content)
    );
}

#[test]
fn a_wide_glyph_across_the_pane_boundary_moves_the_start_of_the_new_pane() {
    let row = SideBySideRow {
        old: RowSide::default(),
        new: row_side(None, "abcdefg中needle", DiffSpanStyle::Added),
        full_width: true,
        context_region: None,
    };
    let wrapped = wrap_sbs_rows(
        &[row],
        ColumnCount::new(8),
        ColumnCount::new(8),
        ColumnCount::ZERO,
    );
    assert_eq!(wrapped.len(), 1);
    assert_eq!(wrapped[0].row.old.text(), "abcdefg中");
    assert_eq!(wrapped[0].old.columns, ColumnSpan::from_indexes(0..9));
    assert_eq!(wrapped[0].row.new.text(), "needle");
    assert_eq!(wrapped[0].new.columns, ColumnSpan::from_indexes(9..15));
}

#[test]
fn a_position_in_a_wrapped_full_width_line_is_on_the_row_that_starts_before_it() {
    let row = SideBySideRow {
        old: RowSide::default(),
        new: row_side(None, "abcdefghijkl", DiffSpanStyle::Added),
        full_width: true,
        context_region: None,
    };
    let wrapped = wrap_sbs_rows(
        &[row],
        ColumnCount::new(4),
        ColumnCount::new(4),
        ColumnCount::ZERO,
    );
    assert_eq!(wrapped.len(), 2);
    for (column, expected) in [(0, 0), (4, 0), (7, 0), (8, 1), (11, 1)] {
        assert_eq!(
            visual_index_for_sbs_row(
                &wrapped,
                FilePosition::from_indexes(0, column),
                DiffSide::New
            ),
            expected,
            "column {column}"
        );
    }
}

#[test]
fn sbs_line_to_row_keeps_conflict_blocks_unpaired() {
    let lines = vec![
        diff_line(
            "ctx",
            LinePosition::from_number(3),
            LinePosition::from_number(3),
            DiffSpanStyle::Context,
        ),
        conflict_line(
            "<<<<<<< conflict 1 of 1",
            DiffSpanStyle::Added,
            ConflictLineKind::Start,
        ),
        conflict_line("-old", DiffSpanStyle::Removed, ConflictLineKind::Removed),
        conflict_line("+new", DiffSpanStyle::Added, ConflictLineKind::Added),
        conflict_line(
            ">>>>>>> conflict 1 of 1 ends",
            DiffSpanStyle::Added,
            ConflictLineKind::End,
        ),
    ];

    let rows = build_side_by_side_rows(&lines);
    let map = sbs_line_to_row(&lines);

    assert_eq!(
        rows.iter()
            .map(|row| (
                row.full_width,
                row.old.line_position,
                row.new.line_position,
                row.new.text()
            ))
            .collect::<Vec<_>>(),
        vec![
            (
                false,
                LinePosition::from_number(3),
                LinePosition::from_number(3),
                "ctx".to_owned()
            ),
            (true, None, None, "Conflict 1 of 1".to_owned()),
            (true, None, LinePosition::from_number(1), "-old".to_owned()),
            (true, None, LinePosition::from_number(1), "+new".to_owned()),
        ]
    );
    assert_eq!(map, [0, 1, 2, 3].map(LinePosition::from_index));
}

#[test]
fn moved_sides_restore_their_own_width_and_keep_visual_mapping() {
    let mut old = row_side(
        LinePosition::from_number(1),
        &"a".repeat(45),
        DiffSpanStyle::Removed,
    );
    let mut new = row_side(
        LinePosition::from_number(9),
        &"b".repeat(70),
        DiffSpanStyle::Added,
    );
    old.moved = Some(MovedRow {
        counterpart_line: LinePosition::from_index(8),
        starts_block: true,
    });
    new.moved = Some(MovedRow {
        counterpart_line: LinePosition::START,
        starts_block: true,
    });
    let rows = [SideBySideRow {
        old,
        new,
        full_width: false,
        context_region: None,
    }];
    let wrapped = wrap_sbs_rows(
        &rows,
        ColumnCount::new(30),
        ColumnCount::new(40),
        ColumnCount::new(10),
    );
    assert_eq!(wrapped.len(), 2);
    assert_eq!(
        wrapped
            .iter()
            .map(|w| side_cols(&w.old))
            .collect::<Vec<_>>(),
        [
            (ColumnCount::new(45), ColumnSpan::from_indexes(0..20)),
            (ColumnCount::new(45), ColumnSpan::from_indexes(20..45))
        ]
    );
    assert_eq!(
        wrapped
            .iter()
            .map(|w| side_cols(&w.new))
            .collect::<Vec<_>>(),
        [
            (ColumnCount::new(70), ColumnSpan::from_indexes(0..30)),
            (ColumnCount::new(70), ColumnSpan::from_indexes(30..70))
        ]
    );
}
