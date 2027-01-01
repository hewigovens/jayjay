use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::types::{ColumnCount, ColumnSpan, DiffLine, DiffSpan};

/// One bucket of a wrapped line: its display columns and the spans in it.
#[derive(Default)]
pub(super) struct SpanChunk {
    pub(super) columns: ColumnSpan,
    pub(super) spans: Vec<DiffSpan>,
}

pub const TAB_SPACES: &str = "    ";

/// Display-cell width of a grapheme cluster; width-1 floor keeps control/zero-width
/// clusters addressable by the cell-based selection geometry.
pub(super) fn grapheme_width(g: &str) -> ColumnCount {
    if g == "\t" {
        return ColumnCount::from_len(TAB_SPACES.len());
    }
    ColumnCount::from_len(UnicodeWidthStr::width(g)).max(ColumnCount::ONE)
}

/// Display-cell width of a string, counting CJK/emoji as two cells.
fn text_columns(text: &str) -> ColumnCount {
    if is_single_cell_ascii(text) {
        return ColumnCount::from_len(text.len());
    }
    text.graphemes(true).map(grapheme_width).sum()
}

/// ASCII graphemes are one byte and one cell each, except CRLF and tab.
fn is_single_cell_ascii(text: &str) -> bool {
    text.is_ascii() && !text.contains("\r\n") && !text.contains('\t')
}

pub(super) fn line_columns(line: &DiffLine) -> ColumnCount {
    spans_columns(&line.spans)
}

pub(super) fn spans_columns(spans: &[DiffSpan]) -> ColumnCount {
    spans.iter().map(|span| text_columns(&span.text)).sum()
}

/// Bucket `spans` into `cols`-wide (display-cell) chunks in one pass.
/// Never splits inside a grapheme cluster; a wide glyph that would straddle a
/// chunk edge moves wholly into the next chunk.
pub(super) fn side_chunks(spans: &[DiffSpan], cols: ColumnCount) -> Vec<SpanChunk> {
    side_chunks_after_first(spans, cols, cols)
}

pub(super) fn side_chunks_after_first(
    spans: &[DiffSpan],
    first_cols: ColumnCount,
    cols: ColumnCount,
) -> Vec<SpanChunk> {
    let mut writer = ChunkWriter::new(first_cols.max(ColumnCount::ONE), cols.max(ColumnCount::ONE));
    for span in spans {
        if is_single_cell_ascii(&span.text) {
            let mut rest = span.text.as_str();
            while !rest.is_empty() {
                let room = writer.room();
                if room.is_zero() {
                    writer.break_chunk(span);
                    continue;
                }
                let (head, tail) = rest.split_at(room.to_usize().min(rest.len()));
                writer.push(head, ColumnCount::from_len(head.len()));
                rest = tail;
            }
        } else {
            for g in span.text.graphemes(true) {
                let w = grapheme_width(g);
                if !writer.fits(w) {
                    writer.break_chunk(span);
                }
                writer.push(g, w);
            }
        }
        writer.flush(span);
    }
    writer.finish()
}

/// Fills a chunk with `spans` until its `columns` reach `cols`; `buf` holds the current span's text not yet flushed.
struct ChunkWriter {
    first_cols: ColumnCount,
    cols: ColumnCount,
    chunks: Vec<SpanChunk>,
    columns: ColumnSpan,
    spans: Vec<DiffSpan>,
    buf: String,
}

impl ChunkWriter {
    fn new(first_cols: ColumnCount, cols: ColumnCount) -> Self {
        Self {
            first_cols,
            cols,
            chunks: Vec::new(),
            columns: ColumnSpan::default(),
            spans: Vec::new(),
            buf: String::new(),
        }
    }

    fn room(&self) -> ColumnCount {
        let cols = if self.chunks.is_empty() {
            self.first_cols
        } else {
            self.cols
        };
        cols.saturating_sub(self.columns.count())
    }

    /// An empty chunk takes any glyph, so one wider than `cols` still gets its own row.
    fn fits(&self, width: ColumnCount) -> bool {
        self.columns.is_empty() || width <= self.room()
    }

    fn push(&mut self, text: &str, width: ColumnCount) {
        self.buf.push_str(text);
        self.columns = self
            .columns
            .checked_extend(width)
            .expect("no column has this index");
    }

    fn break_chunk(&mut self, source: &DiffSpan) {
        self.flush(source);
        self.push_chunk();
    }

    fn push_chunk(&mut self) {
        let end = self.columns.end();
        self.chunks.push(SpanChunk {
            columns: std::mem::replace(&mut self.columns, ColumnSpan::between(end, end)),
            spans: std::mem::take(&mut self.spans),
        });
    }

    /// Append `buf` (if non-empty) as a span carrying `source`'s style to the current chunk.
    fn flush(&mut self, source: &DiffSpan) {
        if self.buf.is_empty() {
            return;
        }
        self.spans.push(DiffSpan {
            text: std::mem::take(&mut self.buf),
            style: source.style,
            token: source.token,
            tooltip: source.tooltip.clone(),
        });
    }

    fn finish(mut self) -> Vec<SpanChunk> {
        self.push_chunk();
        self.chunks
    }
}
