use std::ops::Range;

use super::folded_line::{FoldedLine, fold};
use super::joined_lines::JoinedLines;
use crate::types::{ColumnSpan, DiffLine, DiffSide, DiffSpanStyle, FilePosition, LinePosition};

/// The part of a match on one display line, in the display columns wrapping and selection use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FindFragment {
    pub line: LinePosition,
    pub columns: ColumnSpan,
}

/// One occurrence of a query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindMatch {
    /// The version of the file it occurs in, or `None` when it occurs in both or in a conflict label.
    pub side: Option<DiffSide>,
    /// One per line, in display order. A blank line has an empty one.
    pub fragments: Vec<FindFragment>,
}

impl FindMatch {
    pub fn contains(&self, position: FilePosition) -> bool {
        let last = self.fragments.len() - 1;
        self.fragments.iter().enumerate().any(|(ix, part)| {
            // Every line but the last also has its line break in the match.
            let is_line_break = ix < last && part.columns.end() == position.column();
            part.line == position.line()
                && (is_line_break || part.columns.contains(position.column()))
        })
    }

    /// Where to scroll to show the match.
    pub fn start(&self) -> FilePosition {
        let first = self.fragments[0];
        FilePosition::new(first.line, first.columns.start())
    }
}

/// Every occurrence of `query` in `lines`, the output of `build_diff_display_lines`, in display order.
///
/// Case and canonically equivalent encodings are ignored, and a match covers whole user-perceived characters.
/// A query with line breaks matches lines that follow each other in the old or the new file, whatever whitespace they end in.
/// Each version is searched on its own, and a match both have at the same place is returned once.
pub fn find_matches(lines: &[DiffLine], query: &str) -> Vec<FindMatch> {
    let Some(query) = Query::new(query) else {
        return Vec::new();
    };
    let lines: Vec<_> = LinePosition::all()
        .zip(lines)
        .filter(|(_, line)| line.style != DiffSpanStyle::Separator)
        .map(|(shown_at, line)| SearchedLine {
            shown_at,
            line,
            folded: query.fold_line(line),
        })
        .collect();
    let mut matches = query.matches_in_labels(&lines);
    matches.extend(query.matches_in(&lines, DiffSide::Old));
    matches.extend(query.matches_in(&lines, DiffSide::New));
    matches.sort_by(|a, b| a.fragments.cmp(&b.fragments));
    matches.dedup_by(|new, old| {
        let shared = new.fragments == old.fragments;
        if shared {
            old.side = None;
        }
        shared
    });
    matches
}

struct SearchedLine<'a> {
    /// Its place in the display lines.
    shown_at: LinePosition,
    line: &'a DiffLine,
    folded: FoldedLine,
}

struct Query {
    text: String,
    first: char,
    /// Whitespace after `text` in a query with line breaks, which the end of a line also matches.
    trailing: String,
}

impl Query {
    /// `None` when there is nothing to look for or to show.
    fn new(query: &str) -> Option<Self> {
        let mut text = String::with_capacity(query.len());
        for line in fold(query).split_inclusive('\n') {
            match line.strip_suffix('\n') {
                Some(line) => {
                    text.push_str(line.trim_end());
                    text.push('\n');
                }
                None => text.push_str(line),
            }
        }
        let mut trailing = String::new();
        if let Some(last_break) = text.rfind('\n') {
            let last_line = last_break + 1;
            trailing = text.split_off(last_line + text[last_line..].trim_end().len());
            if text.trim_end().is_empty() {
                return None;
            }
        }
        Some(Self {
            first: text.chars().next()?,
            text,
            trailing,
        })
    }

    /// The ways a match in `version` can end: with the trailing whitespace, or without it at the end of a line.
    fn endings<'a>(&self, version: &'a str) -> Vec<Ending<'a>> {
        let mut endings = vec![Ending::new(version, &self.text, &self.trailing, "")];
        if !self.trailing.is_empty() {
            endings.push(Ending::new(version, &self.text, "", "\n"));
        }
        endings
    }

    fn fold_line(&self, line: &DiffLine) -> FoldedLine {
        let mut line = FoldedLine::new(&line.spans);
        if self.has_line_breaks() {
            line.trim_end();
        }
        line
    }

    fn has_line_breaks(&self) -> bool {
        self.text.contains('\n')
    }

    /// Matches in the `side` version of the file, whose neighbouring lines need not be neighbours on screen.
    fn matches_in(&self, lines: &[SearchedLine<'_>], side: DiffSide) -> Vec<FindMatch> {
        let version: Vec<_> = lines
            .iter()
            .filter_map(|line| Some((line.line.position_in(side)?, line)))
            .collect();
        version
            .chunk_by(|(position, _), (next, _)| position.next() == Some(*next))
            .flat_map(|block| {
                let lines = block.iter().map(|(_, line)| (line.shown_at, &line.folded));
                self.occurrences(&lines.collect())
            })
            .map(|fragments| FindMatch {
                side: Some(side),
                fragments,
            })
            .collect()
    }

    /// Matches in conflict labels, which are in neither version of the file.
    fn matches_in_labels(&self, lines: &[SearchedLine<'_>]) -> Vec<FindMatch> {
        let is_label =
            |line: &DiffLine| line.old_line_position.is_none() && line.new_line_position.is_none();
        lines
            .iter()
            .filter(|line| is_label(line.line))
            .flat_map(|line| {
                self.occurrences(&[(line.shown_at, &line.folded)].into_iter().collect())
            })
            .map(|fragments| FindMatch {
                side: None,
                fragments,
            })
            .collect()
    }

    /// The fragments of each non-overlapping occurrence.
    fn occurrences(&self, version: &JoinedLines<'_>) -> Vec<Vec<FindFragment>> {
        let mut occurrences = Vec::new();
        let mut from = 0;
        let mut endings = self.endings(&version.text);
        while let Some(found) = endings
            .iter_mut()
            .filter_map(|ending| ending.next_from(from))
            .min_by_key(|found| found.start)
        {
            let (start, end) = (found.start, found.end);
            from = match version.fragments(found) {
                Some(fragments) => {
                    occurrences.push(fragments);
                    end
                }
                // Not a match, but one overlapping it may be.
                None => start + self.first.len_utf8(),
            };
        }
        occurrences
    }
}

struct Ending<'a> {
    version: &'a str,
    /// The match and what has to follow it.
    needle: String,
    match_len: usize,
    /// Kept until the search passes it, because finding a distant one again for every candidate of the other ending is slow.
    next: Option<usize>,
}

impl<'a> Ending<'a> {
    fn new(version: &'a str, text: &str, trailing: &str, followed_by: &str) -> Self {
        let mut ending = Self {
            version,
            needle: [text, trailing, followed_by].concat(),
            match_len: text.len() + trailing.len(),
            next: None,
        };
        ending.next = ending.find(0);
        ending
    }

    fn find(&self, from: usize) -> Option<usize> {
        let rest = &self.version[from..];
        let found = rest.find(&self.needle).or_else(|| {
            // Nothing follows a line break that ends the version.
            let at_end = rest.strip_suffix(&self.needle[..self.match_len])?;
            Some(at_end.len())
        })?;
        Some(from + found)
    }

    fn next_from(&mut self, from: usize) -> Option<Range<usize>> {
        if self.next.is_some_and(|next| next < from) {
            self.next = self.find(from);
        }
        self.next.map(|start| start..start + self.match_len)
    }
}
