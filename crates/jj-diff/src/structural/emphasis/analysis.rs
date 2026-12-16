use std::collections::HashSet;

use super::changed_run::ChangedRun;
use super::mark::EditMarks;
use crate::structural::reflow::Reflow;
use crate::structural::side::{Instant, Side, analysis_deadline};
use crate::syntax;
use crate::types::FileDiff;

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
        let mut next_row = 0;
        for rows in self.lines.split(|line| !line.is_changed()) {
            let first_row = next_row;
            next_row += rows.len() + 1;
            if !ChangedRun::is_eligible(rows) {
                continue;
            }
            check()?;
            if let Some(run) = ChangedRun::new(rows, sides, &anchors, deadline) {
                let emphasis = run.emphasis(&mut marks)?;
                edits.extend(emphasis.into_iter().map(|(row, m)| (first_row + row, m)));
            }
        }
        let mut reflow = self.reflow(sides, &anchors, moved, deadline);
        let replaced: HashSet<usize> = reflow.edits.iter().map(|(row, _)| *row).collect();
        edits.retain(|(row, _)| !replaced.contains(row));
        reflow.edits.append(&mut edits);
        reflow.edits.sort_unstable_by_key(|(row, _)| *row);
        // A timed-out comparison must leave the original word diff intact.
        check()?;
        Some(reflow)
    }
}
