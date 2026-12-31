use std::collections::HashMap;

use super::moved_lines::MovedLines;
use crate::types::{DiffLine, DiffSpanStyle, FileDiff, LineCount, LinePosition, LineSpan};

const MIN_ROWS_APART: LineCount = LineCount::new(3);
const MIN_SHARED_TEXT: usize = 8;

impl FileDiff {
    pub fn detect_moves(&mut self, old: &str, new: &str) {
        if !self.may_have_moves() {
            return;
        }
        let Some(found) = MovedLines::find(self, old, new) else {
            return;
        };
        let moves = self.moves_between_hunks(&found);
        for line in self.lines.iter_mut().filter(|line| line.is_changed()) {
            // Syntax-aware rendering may have linked the row already.
            line.moved = moves
                .iter()
                .find_map(|block| block.row(line))
                .or(line.moved);
        }
    }

    /// A move needs a removed and an added row with the same tokens in different hunks; checking their text first skips parsing nearly every file.
    pub(super) fn may_have_moves(&self) -> bool {
        let mut removed: HashMap<String, (usize, usize)> = HashMap::new();
        let mut added = Vec::new();
        for (hunk, _, line) in self.changed_rows() {
            let text: String = line
                .spans
                .iter()
                .flat_map(|span| span.text.chars())
                .filter(|c| !c.is_whitespace())
                .collect();
            if text.len() < MIN_SHARED_TEXT {
                continue;
            }
            if line.style == DiffSpanStyle::Removed {
                removed.entry(text).or_insert((hunk, hunk)).1 = hunk;
            } else {
                added.push((text, hunk));
            }
        }
        added.iter().any(|(text, hunk)| {
            removed
                .get(text)
                .is_some_and(|&(first, last)| first != *hunk || last != *hunk)
        })
    }

    /// The new line of each old line that the displayed diff keeps.
    pub(super) fn kept_rows(&self, old_lines: LineCount) -> Vec<Option<LinePosition>> {
        let mut rows = vec![None; old_lines.to_usize()];
        for line in &self.lines {
            if let Some(region) = line.context_region {
                let start = region.old_start_line.index() as usize;
                let Some(new_lines) = LineSpan::new(region.new_start_line, region.line_count)
                else {
                    continue;
                };
                for (row, new) in rows.iter_mut().skip(start).zip(new_lines.lines()) {
                    *row = Some(new);
                }
            } else if let (DiffSpanStyle::Context, Some(old), Some(new)) =
                (line.style, line.old_line_position, line.new_line_position)
                && let Some(row) = rows.get_mut(old.index() as usize)
            {
                *row = Some(new);
            }
        }
        rows
    }

    /// Changed lines as (hunk, position in the diff, line).
    fn changed_rows(&self) -> impl Iterator<Item = (usize, LinePosition, &DiffLine)> {
        let hunks = self
            .lines
            .chunk_by(|a, b| a.is_changed() == b.is_changed())
            .enumerate()
            .flat_map(|(hunk, lines)| std::iter::repeat_n(hunk, lines.len()));
        LinePosition::all()
            .zip(&self.lines)
            .zip(hunks)
            .filter_map(|((position, line), hunk)| {
                line.is_changed().then_some((hunk, position, line))
            })
    }

    /// A nearby reorder is already in view, and the line diff may pair a moved block's closing brace as context.
    pub(super) fn moves_between_hunks(&self, moved: &[MovedLines]) -> Vec<MovedLines> {
        let (mut removed, mut added) = (HashMap::new(), HashMap::new());
        for (hunk, row, line) in self.changed_rows() {
            match (line.style, line.old_line_position, line.new_line_position) {
                (DiffSpanStyle::Removed, Some(old), _) => removed.insert(old, (hunk, row)),
                (DiffSpanStyle::Added, _, Some(new)) => added.insert(new, (hunk, row)),
                _ => None,
            };
        }
        let trimmed = |rows: &HashMap<LinePosition, (usize, LinePosition)>, span: LineSpan| {
            let mut lines = span.lines().filter(|line| rows.contains_key(line));
            let first = lines.next()?;
            let last = lines.next_back().unwrap_or(first);
            let (hunk, first_row) = rows[&first];
            let span = LineSpan::through(first, last);
            let same_hunk = span
                .lines()
                .all(|line| rows.get(&line).is_some_and(|&(h, _)| h == hunk));
            same_hunk.then_some((span, hunk, LineSpan::through(first_row, rows[&last].1)))
        };
        moved
            .iter()
            .filter_map(|block| {
                let (old_lines, old_hunk, old_rows) = trimmed(&removed, block.old_lines)?;
                let (new_lines, new_hunk, new_rows) = trimmed(&added, block.new_lines)?;
                let (above, below) = if old_rows.start() < new_rows.start() {
                    (old_rows, new_rows)
                } else {
                    (new_rows, old_rows)
                };
                let rows_apart =
                    LineCount::from_len(below.indexes().start.saturating_sub(above.indexes().end));
                (old_hunk != new_hunk && rows_apart >= MIN_ROWS_APART).then_some(MovedLines {
                    atoms: block.atoms.clone(),
                    old_lines,
                    new_lines,
                })
            })
            .collect()
    }
}
