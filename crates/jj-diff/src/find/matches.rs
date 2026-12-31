use super::folded_line::{FoldedLine, fold};
use crate::types::{ColumnSpan, DiffLine, DiffSpanStyle, FilePosition, LinePosition};

/// One occurrence of a query on a display line, in the display columns wrapping and selection use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FindMatch {
    pub line: LinePosition,
    pub columns: ColumnSpan,
}

impl FindMatch {
    pub fn contains(&self, position: FilePosition) -> bool {
        self.line == position.line() && self.columns.contains(position.column())
    }

    /// Where to scroll to show the match.
    pub fn start(&self) -> FilePosition {
        FilePosition::new(self.line, self.columns.start())
    }
}

/// Every occurrence of `query` in `lines`, the output of `build_diff_display_lines`, in display order.
/// Case and canonically equivalent encodings are ignored, and a match covers whole user-perceived characters.
pub fn find_matches(lines: &[DiffLine], query: &str) -> Vec<FindMatch> {
    let query = fold(query);
    let mut matches = Vec::new();
    let Some(first) = query.chars().next() else {
        return matches;
    };
    for (line_position, line) in LinePosition::all().zip(lines) {
        if line.style == DiffSpanStyle::Separator {
            continue;
        }
        let line = FoldedLine::new(&line.spans);
        let mut from = 0;
        while let Some(found) = line.text[from..].find(&query) {
            let start = from + found;
            let end = start + query.len();
            from = match line.column_at(start).zip(line.column_at(end)) {
                Some((start, stop)) => {
                    matches.push(FindMatch {
                        line: line_position,
                        columns: ColumnSpan::between(start, stop),
                    });
                    end
                }
                // Starts or ends inside a character, but one overlapping it may not.
                None => start + first.len_utf8(),
            };
        }
    }
    matches
}
