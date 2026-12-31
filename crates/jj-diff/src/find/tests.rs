use super::*;
use crate::types::{
    ColumnCount, ColumnSpan, ConflictLineKind, DiffLine, DiffSpan, DiffSpanStyle, LinePosition,
};
use crate::{SyntaxToken, compute_file_diff, wrap_diff_lines};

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

fn found(line: LinePosition, columns: ColumnSpan) -> FindMatch {
    FindMatch { line, columns }
}

fn found_in(text: &str, query: &str) -> Vec<ColumnSpan> {
    find_matches(&[context(&[text])], query)
        .iter()
        .map(|found| found.columns)
        .collect()
}

#[test]
fn a_match_crosses_syntax_and_word_spans() {
    let diff = compute_file_diff("a.rs", "", "fn charge(bytes: u64) {}\n", false);
    assert!(diff.lines[0].spans.len() > 3);
    assert_eq!(
        find_matches(&diff.lines, "charge("),
        [found(LinePosition::START, ColumnSpan::from_indexes(3..10))]
    );
    assert_eq!(
        find_matches(&diff.lines, "FN Charge(bytes:"),
        [found(LinePosition::START, ColumnSpan::from_indexes(0..16))]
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
        find_matches(&lines, "lines"),
        [found(
            LinePosition::from_index(1),
            ColumnSpan::from_indexes(0..5)
        )]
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
        find_matches(&lines, "end"),
        [found(LinePosition::START, columns)]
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
        find_matches(&lines, "café"),
        [found(LinePosition::START, ColumnSpan::from_indexes(0..5))]
    );
    assert_eq!(
        find_matches(&lines, "ok"),
        [found(LinePosition::START, ColumnSpan::from_indexes(6..8))]
    );
}
