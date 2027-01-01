use super::*;
use crate::types::{
    ColumnCount, ColumnSpan, ConflictLineKind, DiffLine, DiffSide, DiffSpan, DiffSpanStyle,
    LinePosition,
};
use crate::{SyntaxToken, build_diff_display_lines, compute_file_diff, wrap_diff_lines};

fn line(style: DiffSpanStyle, spans: &[&str]) -> DiffLine {
    DiffLine {
        old_line_position: None,
        new_line_position: None,
        style,
        spans: spans
            .iter()
            .map(|text| DiffSpan {
                text: (*text).to_owned(),
                style,
                token: SyntaxToken::Plain,
                tooltip: None,
            })
            .collect(),
        conflict_kind: ConflictLineKind::None,
        no_eof_newline: false,
        context_region: None,
        moved: None,
        reflowed: false,
    }
}

fn context(spans: &[&str]) -> DiffLine {
    line(DiffSpanStyle::Context, spans)
}

fn fragment(line: LinePosition, columns: ColumnSpan) -> FindFragment {
    FindFragment { line, columns }
}

/// Each match's fragments.
fn found(lines: &[DiffLine], query: &str) -> Vec<Vec<FindFragment>> {
    find_matches(lines, query)
        .into_iter()
        .map(|found| found.fragments)
        .collect()
}

fn found_in(text: &str, query: &str) -> Vec<ColumnSpan> {
    found(&[context(&[text])], query)
        .iter()
        .map(|fragments| fragments[0].columns)
        .collect()
}

#[test]
fn a_match_crosses_syntax_and_word_spans() {
    let diff = compute_file_diff("a.rs", "", "fn charge(bytes: u64) {}\n", false);
    assert!(diff.lines[0].spans.len() > 3);
    assert_eq!(
        found(&diff.lines, "charge("),
        [[fragment(
            LinePosition::START,
            ColumnSpan::from_indexes(3..10)
        )]]
    );
    assert_eq!(
        found(&diff.lines, "FN Charge(bytes:"),
        [[fragment(
            LinePosition::START,
            ColumnSpan::from_indexes(0..16)
        )]]
    );
}

#[test]
fn every_occurrence_on_a_line_is_its_own_match() {
    assert_eq!(
        found_in("aaaa a", "aa"),
        [0..2, 2..4].map(ColumnSpan::from_indexes)
    );
    assert_eq!(found_in("abc", ""), []);
    assert_eq!(found_in("abc", "abcd"), []);
}

#[test]
fn separators_are_not_searched() {
    let lines = [
        line(DiffSpanStyle::Separator, &["12 unmodified lines"]),
        context(&["lines"]),
    ];
    assert_eq!(
        found(&lines, "lines"),
        [[fragment(
            LinePosition::from_index(1),
            ColumnSpan::from_indexes(0..5)
        )]]
    );
}

#[test]
fn columns_count_display_cells_as_wrapping_does() {
    assert_eq!(
        found_in("\tx = 中文x", "x"),
        [4..5, 12..13].map(ColumnSpan::from_indexes)
    );
    assert_eq!(
        found_in("\tx = 中文x", "文X"),
        [ColumnSpan::from_indexes(10..13)]
    );
    let lines = [context(&["\t中", "文 e\u{301}👩‍👩‍👧 end"])];
    let columns = wrap_diff_lines(&lines, ColumnCount::new(100), ColumnCount::ZERO)[0].columns;
    let (_, columns) = columns.split_at(columns.count().saturating_sub(ColumnCount::new(3)));
    assert_eq!(
        found(&lines, "end"),
        [[fragment(LinePosition::START, columns)]]
    );
}

#[test]
fn case_folds_fully_whatever_the_folded_length() {
    assert_eq!(
        found_in("die Straße", "STRASSE"),
        [ColumnSpan::from_indexes(4..10)]
    );
    assert_eq!(
        found_in("STRASSE", "straße"),
        [ColumnSpan::from_indexes(0..7)]
    );
    assert_eq!(found_in("ΟΔΟΣ οδος οδοσ", "οδός"), []);
    assert_eq!(
        found_in("ΟΔΟΣ οδος οδοσ", "οδος"),
        [0..4, 5..9, 10..14].map(ColumnSpan::from_indexes)
    );
    assert_eq!(
        found_in("İstanbul x", "i\u{307}stanbul"),
        [ColumnSpan::from_indexes(0..8)]
    );
    assert_eq!(found_in("İx", "x"), [ColumnSpan::from_indexes(1..2)]);
}

#[test]
fn canonically_equivalent_text_matches() {
    assert_eq!(
        found_in("un cafe\u{301}!", "CAFÉ"),
        [ColumnSpan::from_indexes(3..7)]
    );
    assert_eq!(
        found_in("un café!", "cafe\u{301}!"),
        [ColumnSpan::from_indexes(3..8)]
    );
    // The two marks are stored in the opposite order.
    assert_eq!(
        found_in("q\u{307}\u{323}", "q\u{323}\u{307}"),
        [ColumnSpan::from_indexes(0..1)]
    );
    assert_eq!(
        found_in("한글", "\u{1112}\u{1161}\u{11ab}"),
        [ColumnSpan::from_indexes(0..2)]
    );
}

#[test]
fn a_match_never_splits_a_character() {
    assert_eq!(
        found_in("cafe\u{301} cafe", "cafe"),
        [ColumnSpan::from_indexes(5..9)]
    );
    assert_eq!(found_in("ß s", "s"), [ColumnSpan::from_indexes(2..3)]);
    assert_eq!(found_in("👩‍👩‍👧 👩", "👩"), [ColumnSpan::from_indexes(3..5)]);
    assert_eq!(found_in("🇳🇴🇸🇪", "🇴🇸"), []);
    // A rejected candidate must not hide one that overlaps it.
    assert_eq!(found_in("sßs", "ss"), [ColumnSpan::from_indexes(1..2)]);
}

#[test]
fn a_character_split_between_spans_keeps_the_wrapped_columns() {
    // Wrapping measures each span alone, so the accent takes a cell of its own here.
    let lines = [context(&["cafe", "\u{301} ok"])];
    assert_eq!(
        found(&lines, "café"),
        [[fragment(
            LinePosition::START,
            ColumnSpan::from_indexes(0..5)
        )]]
    );
    assert_eq!(
        found(&lines, "ok"),
        [[fragment(
            LinePosition::START,
            ColumnSpan::from_indexes(6..8)
        )]]
    );
}

fn displayed(old: &str, new: &str) -> Vec<DiffLine> {
    build_diff_display_lines(&compute_file_diff("a.txt", old, new, false).lines)
}

/// Consecutive lines both versions have.
fn unchanged(lines: &[&str]) -> Vec<DiffLine> {
    LinePosition::all()
        .zip(lines)
        .map(|(position, text)| DiffLine {
            old_line_position: Some(position),
            new_line_position: Some(position),
            ..context(&[text])
        })
        .collect()
}

fn sides(lines: &[DiffLine], query: &str) -> Vec<Option<DiffSide>> {
    find_matches(lines, query)
        .iter()
        .map(|found| found.side)
        .collect()
}

/// `old();` and `gone();` become `new();` between shared lines.
fn edited_function() -> Vec<DiffLine> {
    displayed(
        "fn a() {\n  old();\n  gone();\n}\nend\n",
        "fn a() {\n  new();\n}\nend\n",
    )
}

#[test]
fn a_match_spanning_lines_reads_one_version_of_the_file() {
    let lines = edited_function();
    for (query, side, pieces) in [
        (
            "OLD();\n  gone",
            Some(DiffSide::Old),
            vec![
                fragment(LinePosition::from_index(1), ColumnSpan::from_indexes(2..8)),
                fragment(LinePosition::from_index(2), ColumnSpan::from_indexes(0..6)),
            ],
        ),
        (
            "{\n  new();\n}",
            Some(DiffSide::New),
            vec![
                fragment(LinePosition::START, ColumnSpan::from_indexes(7..8)),
                fragment(LinePosition::from_index(3), ColumnSpan::from_indexes(0..8)),
                fragment(LinePosition::from_index(4), ColumnSpan::from_indexes(0..1)),
            ],
        ),
        (
            "{\n  old",
            Some(DiffSide::Old),
            vec![
                fragment(LinePosition::START, ColumnSpan::from_indexes(7..8)),
                fragment(LinePosition::from_index(1), ColumnSpan::from_indexes(0..5)),
            ],
        ),
        (
            "gone();\n}",
            Some(DiffSide::Old),
            vec![
                fragment(LinePosition::from_index(2), ColumnSpan::from_indexes(2..9)),
                fragment(LinePosition::from_index(4), ColumnSpan::from_indexes(0..1)),
            ],
        ),
        (
            "}\nend",
            None,
            vec![
                fragment(LinePosition::from_index(4), ColumnSpan::from_indexes(0..1)),
                fragment(LinePosition::from_index(5), ColumnSpan::from_indexes(0..3)),
            ],
        ),
    ] {
        assert_eq!(found(&lines, query), [pieces], "{query:?}");
        assert_eq!(sides(&lines, query), [side], "{query:?}");
    }
    // Neighbours on screen, but never in the same version.
    assert_eq!(found(&lines, "gone();\n  new").len(), 0);
}

#[test]
fn matches_in_both_versions_keep_display_order_and_count_shared_text_once() {
    let lines = displayed("x\nx;\nx\n", "x\nx x;\nx\n");
    assert_eq!(
        found(&lines, "x"),
        [
            [fragment(
                LinePosition::START,
                ColumnSpan::from_indexes(0..1)
            )],
            [fragment(
                LinePosition::from_index(1),
                ColumnSpan::from_indexes(0..1)
            )],
            [fragment(
                LinePosition::from_index(2),
                ColumnSpan::from_indexes(0..1)
            )],
            [fragment(
                LinePosition::from_index(2),
                ColumnSpan::from_indexes(2..3)
            )],
            [fragment(
                LinePosition::from_index(3),
                ColumnSpan::from_indexes(0..1)
            )]
        ]
    );
    assert_eq!(
        sides(&lines, "x"),
        [
            None,
            Some(DiffSide::Old),
            Some(DiffSide::New),
            Some(DiffSide::New),
            None
        ]
    );
}

#[test]
fn a_match_never_joins_lines_across_collapsed_context() {
    let text: String = (0..40).map(|line| format!("line {line};\n")).collect();
    let lines = displayed(&text, &format!("first\n{text}last\n"));
    let collapsed = lines
        .iter()
        .position(|line| line.style == DiffSpanStyle::Separator)
        .unwrap();
    let [before, last, separator, next, after] =
        [-2, -1, 0, 1, 2].map(|offset| lines[collapsed.strict_add_signed(offset)].text());
    for query in [[&before, &last], [&next, &after]] {
        assert_eq!(
            found(&lines, &query.map(String::as_str).join("\n")).len(),
            1
        );
    }
    for query in [[&last, &next], [&last, &separator]] {
        assert_eq!(
            found(&lines, &query.map(String::as_str).join("\n")).len(),
            0
        );
    }
}

/// `b` and `c` become a conflict, which shows a label for each of its markers but the last.
fn conflicted() -> Vec<DiffLine> {
    displayed(
        "a\nb\nc\nd\n",
        "a\n<<<<<<< conflict 1 of 1\n+++++++ ours\nx\n+++++++ theirs\ny\n>>>>>>> conflict 1 of 1 ends\nd\n",
    )
}

#[test]
fn a_conflict_label_is_searched_apart_from_the_file() {
    let lines = conflicted();
    assert_eq!(sides(&lines, "Conflict 1 of 1"), [None]);
    assert_eq!(found(&lines, "Conflict 1 of 1\n").len(), 1);
    for query in ["a\nConflict", "Ours\nx"] {
        assert_eq!(found(&lines, query).len(), 0, "{query:?}");
    }
}

#[test]
fn lines_around_conflict_markers_join_only_in_the_version_without_them() {
    let lines = conflicted();
    for query in ["a\nb", "b\nc", "c\nd", "a\nb\nc\nd"] {
        assert_eq!(sides(&lines, query), [Some(DiffSide::Old)], "{query:?}");
    }
    for query in ["a\nx", "x\ny", "y\nd"] {
        assert_eq!(found(&lines, query).len(), 0, "{query:?}");
    }
}

#[test]
fn line_breaks_ignore_trailing_whitespace() {
    let lines = unchanged(&["let a;", "\u{3000}文\t ", "b"]);
    assert_eq!(
        found(&lines, "a; \t\n\u{3000}文\nb"),
        [[
            fragment(LinePosition::START, ColumnSpan::from_indexes(4..6)),
            fragment(LinePosition::from_index(1), ColumnSpan::from_indexes(0..4)),
            fragment(LinePosition::from_index(2), ColumnSpan::from_indexes(0..1))
        ]]
    );
    // A copied line often ends in its line break, even just before collapsed context.
    assert_eq!(
        found(&lines, "b\n"),
        [[fragment(
            LinePosition::from_index(2),
            ColumnSpan::from_indexes(0..1)
        )]]
    );
    assert_eq!(
        found(&lines[1..2], "文\t "),
        [[fragment(
            LinePosition::START,
            ColumnSpan::from_indexes(2..9)
        )]]
    );
}

#[test]
fn whitespace_after_the_last_pasted_line_also_matches_the_end_of_a_line() {
    let lines = unchanged(&["\tfoo();", "\tbar();  ", "", "\tfoo();", "\tbar(); baz();"]);
    assert_eq!(
        found(&lines, "foo();\n\tbar(); "),
        [
            [
                fragment(LinePosition::START, ColumnSpan::from_indexes(4..10)),
                fragment(LinePosition::from_index(1), ColumnSpan::from_indexes(0..10))
            ],
            [
                fragment(LinePosition::from_index(3), ColumnSpan::from_indexes(4..10)),
                fragment(LinePosition::from_index(4), ColumnSpan::from_indexes(0..11))
            ]
        ]
    );
    assert_eq!(
        found(&lines, "bar();\n\t"),
        [[fragment(
            LinePosition::from_index(1),
            ColumnSpan::from_indexes(4..10)
        )]]
    );
    assert_eq!(found(&lines, "bar();\n\nfoo").len(), 0);
}

#[test]
fn a_query_of_only_line_breaks_finds_nothing() {
    let lines = unchanged(&["a", "", "  b"]);
    for query in ["\n", "\n\n", " \n  "] {
        assert_eq!(found(&lines, query).len(), 0, "{query:?}");
    }
}

#[test]
fn blank_lines_take_part_in_a_match() {
    let lines = unchanged(&["a", "", "b"]);
    assert_eq!(
        found(&lines, "a\n\nb"),
        [[
            fragment(LinePosition::START, ColumnSpan::from_indexes(0..1)),
            fragment(LinePosition::from_index(1), ColumnSpan::from_indexes(0..0)),
            fragment(LinePosition::from_index(2), ColumnSpan::from_indexes(0..1))
        ]]
    );
    assert_eq!(found(&lines, "a\nb").len(), 0);
}
