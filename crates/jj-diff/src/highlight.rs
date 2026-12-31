use super::compute::compute_file_diff_full;
use super::highlights::apply_highlights;
use super::types::{DiffLine, DiffSpan, DiffSpanStyle, LineIndex, LinePosition};
use crate::syntax;

/// Standalone per-line highlight for blame/annotate — do not fold back into a diff-against-empty; that produced Added spans, collapsed context, and EOF markers in blame views.
pub fn highlight_file(path: &str, content: &str) -> Vec<Vec<DiffSpan>> {
    if content.is_empty() {
        return vec![];
    }
    let language = syntax::language_for(path, content);
    let highlights = syntax::highlight(content, language);
    let line_index = LineIndex::from_text(content);
    LinePosition::all()
        .map_while(|line| line_index.get(content, line))
        .map(|(byte_start, text)| {
            apply_highlights(text, byte_start, &highlights, DiffSpanStyle::Context)
        })
        .collect()
}

/// Syntax-highlight every line in `content` while retaining its Base-relative diff style.
/// Removed Base-only lines have no row in the returned source because `content` is the display basis.
pub fn highlight_file_against_base(path: &str, base: &str, content: &str) -> Vec<DiffLine> {
    compute_file_diff_full(path, base, content, false)
        .lines
        .into_iter()
        .filter(|line| line.new_line_position.is_some())
        .collect()
}
