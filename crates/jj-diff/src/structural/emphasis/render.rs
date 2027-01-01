#[cfg(not(target_family = "wasm"))]
use std::{sync::Mutex, thread};

use super::Mark;
use crate::render_highlights::{SideHighlights, apply_side_highlights};
#[cfg(not(target_family = "wasm"))]
use crate::structural::side::{Side, analysis_deadline};
use crate::syntax;
use crate::types::{DiffSpanStyle, FileDiff, LineCount, LineIndex};
use crate::word_diff::emphasize;

impl FileDiff {
    pub(crate) fn render_syntax(
        &mut self,
        old: &str,
        new: &str,
        old_index: &LineIndex,
        new_index: &LineIndex,
    ) {
        let highlights = || {
            (
                SideHighlights::full(old, old_index, &self.language),
                SideHighlights::full(new, new_index, &self.language),
            )
        };
        let eligible = self.may_be_rewritten() && syntax::grammar(&self.language).is_some();
        let analyze = || eligible.then(|| self.syntax_emphasis(old, new)).flatten();
        // The highlighter owns its private parser. Overlap cold parses, with at most one extra worker across all windows.
        #[cfg(not(target_family = "wasm"))]
        let compute = || {
            static WORKER: Mutex<()> = Mutex::new(());
            if eligible
                && analysis_deadline(old, new).is_some()
                && (!Side::cached(new, &self.language) || !Side::cached(old, &self.language))
                && let Ok(_guard) = WORKER.try_lock()
            {
                return thread::scope(|scope| {
                    if let Ok(task) = thread::Builder::new().spawn_scoped(scope, analyze) {
                        return (highlights(), task.join().expect("syntax analysis panicked"));
                    }
                    (highlights(), analyze())
                });
            }
            (highlights(), analyze())
        };
        #[cfg(target_family = "wasm")]
        let compute = || (highlights(), analyze());
        let ((before, after), analysis) = compute();
        apply_side_highlights(&mut self.lines, &before, &after);
        let Some(analysis) = analysis else {
            return;
        };
        for position in analysis.rows {
            self.lines[position.index() as usize].reflowed = true;
        }
        for (position, moved) in analysis.moved {
            self.lines[position.index() as usize].moved = Some(moved);
        }
        let mut rewrite = false;
        for (position, marks) in analysis.edits {
            let index = position.index() as usize;
            if self.lines[index].style == DiffSpanStyle::Removed {
                rewrite = self.is_word_diff_rewrite(index);
            }
            let rewrite = rewrite && marks.contains(&Mark::Changed);
            let line = &mut self.lines[index];
            line.spans = emphasize(&line.spans, line.style, |pos, style| match marks[pos] {
                Mark::Unchanged => false,
                Mark::Changed => true,
                Mark::KeepWord => rewrite || style == line.style,
            });
        }
    }

    /// A lone edited line keeps its word diff, so skip parsing for it.
    fn may_be_rewritten(&self) -> bool {
        let changed =
            |style| LineCount::from_len(self.lines.iter().filter(|l| l.style == style).count());
        let (removed, added) = (
            changed(DiffSpanStyle::Removed),
            changed(DiffSpanStyle::Added),
        );
        !removed.is_zero() && !added.is_zero() && removed.saturating_add(added) > LineCount::new(2)
    }

    /// The word diff clears both rows of a pair it finds rewritten; one empty row can be a pure insertion or deletion.
    fn is_word_diff_rewrite(&self, removed: usize) -> bool {
        self.lines.get(removed..removed + 2).is_some_and(|pair| {
            pair[1].style == DiffSpanStyle::Added
                && pair
                    .iter()
                    .all(|row| row.spans.iter().all(|span| span.style != row.style))
        })
    }
}
