use std::collections::HashSet;

use super::changed_run::ChangedRun;
use super::mark::EditMarks;
use crate::structural::reflow::Reflow;
use crate::structural::side::{Instant, Side, analysis_deadline};
use crate::syntax;
use crate::types::{FileDiff, LineCount, LinePosition, LineSpan};

impl FileDiff {
    pub(super) fn syntax_emphasis(&self, old: &str, new: &str) -> Option<Reflow> {
        let grammar = syntax::grammar(&self.language)?;
        let deadline = analysis_deadline(old, new)?;
        let check = || (Instant::now() < deadline).then_some(());
        let old = Side::parse(old, Some(&grammar), &self.language, &check)?;
        let new = Side::parse(new, Some(&grammar), &self.language, &check)?;
        let sides = [&old, &new];
        let (anchors, moved) = old.matches(&new, self);
        let mut marks = EditMarks::new(sides, &grammar);
        let mut edits = Vec::new();
        let mut next_row = LinePosition::START;
        for rows in self.lines.split(|line| !line.is_changed()) {
            let span = LineSpan::new(next_row, LineCount::from_len(rows.len()))?;
            next_row = next_row.checked_add(span.count())?.next()?;
            if !ChangedRun::is_eligible(rows) {
                continue;
            }
            check()?;
            if let Some(run) = ChangedRun::new(rows, span, sides, &anchors, deadline) {
                edits.append(&mut run.emphasis(&mut marks)?);
            }
        }
        let mut reflow = self.reflow(sides, &anchors, moved, deadline);
        let replaced: HashSet<LinePosition> = reflow.edits.iter().map(|(row, _)| *row).collect();
        edits.retain(|(row, _)| !replaced.contains(row));
        reflow.edits.append(&mut edits);
        reflow.edits.sort_unstable_by_key(|(row, _)| *row);
        // A timed-out comparison must leave the original word diff intact.
        check()?;
        Some(reflow)
    }
}
