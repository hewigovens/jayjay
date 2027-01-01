use crate::types::{ColumnCount, ColumnPosition, ColumnSpan, DiffSpanStyle};

use super::super::GraphemeCell;
use super::super::chunks::{SpanChunk, side_chunks, spans_columns};
use super::fixtures::span;

#[test]
fn side_chunks_preserves_styles_when_spans_align_or_cross_boundaries() {
    // Aligned: span boundary == chunk boundary; each chunk owns one styled segment.
    let aligned = vec![
        span("abc", DiffSpanStyle::Unchanged),
        span("def", DiffSpanStyle::Added),
    ];
    let chunks = side_chunks(&aligned, ColumnCount::new(3));
    assert_eq!(chunks.len(), 2);
    assert_eq!(chunks[0].spans[0].text, "abc");
    assert_eq!(chunks[0].spans[0].style, DiffSpanStyle::Unchanged);
    assert_eq!(chunks[1].spans[0].text, "def");
    assert_eq!(chunks[1].spans[0].style, DiffSpanStyle::Added);

    // Crossing: one long span split into multiple chunks, style preserved on each.
    let crossing = vec![span("abcdefgh", DiffSpanStyle::Added)];
    let chunks = side_chunks(&crossing, ColumnCount::new(3));
    assert_eq!(chunks.len(), 3);
    assert_eq!(texts(&chunks), vec!["abc", "def", "gh"]);
    assert!(
        chunks
            .iter()
            .all(|c| c.spans[0].style == DiffSpanStyle::Added)
    );
}

#[test]
fn split_never_breaks_a_grapheme_cluster() {
    // "é" as base 'e' + combining acute is one cluster; a tight budget must not
    // split between the base char and its combining mark.
    let combining = "e\u{0301}f"; // é + f, four bytes, three scalars, two clusters
    let spans = vec![span(combining, DiffSpanStyle::Context)];
    assert_eq!(
        spans_columns(&spans),
        ColumnCount::new(2),
        "combining mark adds no display width"
    );
    assert_eq!(
        texts(&side_chunks(&spans, ColumnCount::ONE)),
        vec!["e\u{0301}", "f"]
    );
}

#[test]
fn wide_glyphs_take_two_cells_and_move_whole_to_the_next_chunk_at_the_edge() {
    let spans = vec![span("你好世", DiffSpanStyle::Context)];
    assert_eq!(spans_columns(&spans), ColumnCount::new(6));

    let chunks = side_chunks(&spans, ColumnCount::new(3));
    assert_eq!(texts(&chunks), vec!["你", "好", "世"]);
    assert_eq!(
        chunks.iter().map(|c| c.columns).collect::<Vec<_>>(),
        [0..2, 2..4, 4..6].map(ColumnSpan::from_indexes)
    );
}

#[test]
fn ascii_spans_share_chunks_with_wide_glyphs_and_keep_crlf_whole() {
    let spans = vec![
        span("ab", DiffSpanStyle::Context),
        span("你", DiffSpanStyle::Added),
        span("cdefg", DiffSpanStyle::Context),
    ];
    let chunks = side_chunks(&spans, ColumnCount::new(3));
    assert_eq!(texts(&chunks), vec!["ab", "你c", "def", "g"]);
    assert_eq!(
        chunks.iter().map(|c| c.columns).collect::<Vec<_>>(),
        [0..2, 2..5, 5..8, 8..9].map(ColumnSpan::from_indexes)
    );

    let crlf = vec![span("a\r\nb", DiffSpanStyle::Context)];
    assert_eq!(spans_columns(&crlf), ColumnCount::new(3));
    assert_eq!(
        texts(&side_chunks(&crlf, ColumnCount::ONE)),
        vec!["a", "\r\n", "b"]
    );
}

fn texts(chunks: &[SpanChunk]) -> Vec<String> {
    chunks
        .iter()
        .map(|c| c.spans.iter().map(|s| s.text.as_str()).collect())
        .collect()
}

#[test]
fn grapheme_cells_fill_consecutive_columns_from_the_start() {
    let start = ColumnPosition::from_index(3);
    let columns: Vec<_> = GraphemeCell::all_in("e\u{301}\t漢", start)
        .map(|cell| (cell.text, cell.columns))
        .collect();
    assert_eq!(
        columns,
        [("e\u{301}", 3..4), ("\t", 4..8), ("漢", 8..10)]
            .map(|(text, columns)| (text, ColumnSpan::from_indexes(columns)))
    );
}
