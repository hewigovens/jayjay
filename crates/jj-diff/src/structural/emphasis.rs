use std::collections::HashSet;
use std::ops::Range;
#[cfg(not(target_family = "wasm"))]
use std::{sync::Mutex, thread};

use tree_sitter::Language;

use super::alignment::Alignment;
use super::reflow::Reflow;
use super::side::{Instant, Side, analysis_deadline};
use super::tree::{Atom, is_string_or_comment};
use crate::render_highlights::{SideHighlights, apply_side_highlights};
use crate::syntax;
use crate::types::{ConflictLineKind, DiffLine, DiffSpanStyle, FileDiff, LineIndex};
use crate::word_diff::emphasize;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Mark {
    Unchanged,
    Changed,
    KeepWord,
}

pub(super) type Emphasis = Vec<(usize, Vec<Mark>)>;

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
        let analyze = || {
            if eligible {
                self.syntax_emphasis(old, new)
            } else {
                None
            }
        };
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
        let ((before, after), edits) = compute();
        apply_side_highlights(&mut self.lines, &before, &after);
        if let Some((edits, reflow)) = edits {
            for index in reflow.rows {
                self.lines[index].reflowed = true;
            }
            for (index, moved) in reflow.moved {
                self.lines[index].moved = Some(moved);
            }
            // Rewrites clear both word masks. A single empty side can be a pure insertion or deletion.
            let mut rewrite = false;
            for (index, mask) in edits {
                if self.lines[index].style == DiffSpanStyle::Removed {
                    rewrite = self.lines.get(index..index + 2).is_some_and(|pair| {
                        pair[1].style == DiffSpanStyle::Added
                            && pair
                                .iter()
                                .all(|row| row.spans.iter().all(|span| span.style != row.style))
                    });
                }
                let rewrite = rewrite && mask.contains(&Mark::Changed);
                let line = &mut self.lines[index];
                line.spans = emphasize(&line.spans, line.style, |pos, style| match mask[pos] {
                    Mark::Unchanged => false,
                    Mark::Changed => true,
                    Mark::KeepWord => rewrite || style == line.style,
                });
            }
        }
    }

    /// A lone edited line keeps its word diff, so skip parsing for it.
    fn may_be_rewritten(&self) -> bool {
        let changed = |style| self.lines.iter().filter(move |l| l.style == style).count();
        let (removed, added) = (
            changed(DiffSpanStyle::Removed),
            changed(DiffSpanStyle::Added),
        );
        removed > 0 && added > 0 && removed + added > 2
    }

    /// Emphasis for every row, and the rows whose code is unchanged.
    fn syntax_emphasis(&self, old: &str, new: &str) -> Option<(Emphasis, Reflow)> {
        let grammar = syntax::grammar(&self.language)?;
        let deadline = analysis_deadline(old, new)?;
        let check = || (Instant::now() < deadline).then_some(());
        let old = Side::parse(old, Some(&grammar), &self.language, &check)?;
        let new = Side::parse(new, Some(&grammar), &self.language, &check)?;
        let (anchors, moved) = old.matches(&new, self);
        let mut removed = vec![Mark::Unchanged; old.text.len()];
        let mut added = vec![Mark::Unchanged; new.text.len()];
        let mut edits = Vec::new();
        let mut offset = 0;
        for run in self.lines.split(|line| !line.is_changed()) {
            let start_row = offset;
            offset += run.len() + 1;
            if !eligible(run) {
                continue;
            }
            check()?;
            let Some(a) = old.range(run, DiffSpanStyle::Removed) else {
                continue;
            };
            let Some(b) = new.range(run, DiffSpanStyle::Added) else {
                continue;
            };
            let old_start = run.iter().find_map(|line| line.old_line_no)? as usize;
            let new_start = run.iter().find_map(|line| line.new_line_no)? as usize;
            let aligned =
                |a, b| old.lines.line_at(a) + new_start == new.lines.line_at(b) + old_start;
            let mut alignment = Alignment::new([&old, &new], [a, b], &anchors, deadline);
            let mut word_rows = vec![false; run.len()];
            for (index, pair) in run.windows(2).enumerate() {
                if let Some(x) = old.range(&pair[..1], DiffSpanStyle::Removed)
                    && let Some(y) = new.range(&pair[1..], DiffSpanStyle::Added)
                {
                    check()?;
                    if alignment.keep_rows_together([x, y], deadline) {
                        word_rows[index..index + 2].fill(true);
                    }
                }
            }
            let kept = [alignment.kept_lines(0), alignment.kept_lines(1)];
            let mut replaced = [HashSet::new(), HashSet::new()];
            for [deleted, inserted] in alignment.edits() {
                if !deleted.is_empty() && !inserted.is_empty() {
                    let lines = [
                        [old.line_of(deleted.start), old.line_of(deleted.end - 1)],
                        [new.line_of(inserted.start), new.line_of(inserted.end - 1)],
                    ];
                    let visible = [0, 1].map(|s| {
                        lines[s]
                            .iter()
                            .any(|line| kept[s].binary_search(line).is_ok())
                    });
                    for s in [0, 1] {
                        if visible[1 - s] && !visible[s] {
                            replaced[s].insert(lines[s][0]);
                        }
                    }
                }
                mark_edit(
                    &old.tree.atoms[deleted],
                    &new.tree.atoms[inserted],
                    &mut removed,
                    &mut added,
                    &grammar,
                    aligned,
                );
            }
            let mut masks = Vec::with_capacity(run.len());
            for line in run {
                let (source, changed, replaced) = if line.style == DiffSpanStyle::Removed {
                    (&old, &removed, &replaced[0])
                } else {
                    (&new, &added, &replaced[1])
                };
                let pos = source.position(line)?;
                let text = line.text();
                if !source.text.get(pos..)?.starts_with(&text) {
                    return None;
                }
                masks.push(RowMask {
                    marks: changed[pos..pos + text.len()].to_vec(),
                    replaced: replaced.contains(&source.lines.line_at(pos)),
                    text,
                });
            }
            let mut first = 0;
            while first < run.len() {
                let word = word_rows[first];
                let len = word_rows[first..]
                    .iter()
                    .take_while(|w| **w == word)
                    .count();
                let rows = first..first + len;
                first = rows.end;
                if word || is_rewrite(&run[rows.clone()], &masks[rows.clone()]) {
                    continue;
                }
                for index in rows {
                    let mask = &mut masks[index];
                    let (changed, total) = mask.changed();
                    // The row color already says a whole line is new or gone.
                    if !mask.replaced && changed == total {
                        mask.marks.fill(Mark::Unchanged);
                    }
                    edits.push((start_row + index, std::mem::take(&mut mask.marks)));
                }
            }
        }
        let mut reflow = self.reflow([&old, &new], &anchors, moved, deadline);
        if !reflow.edits.is_empty() {
            let rows: HashSet<usize> = reflow.edits.iter().map(|(row, _)| *row).collect();
            edits.retain(|(row, _)| !rows.contains(row));
            edits.append(&mut reflow.edits);
            edits.sort_unstable_by_key(|(row, _)| *row);
        }
        // A timed-out comparison must leave the original word diff intact.
        check()?;
        Some((edits, reflow))
    }
}

struct RowMask {
    text: String,
    marks: Vec<Mark>,
    replaced: bool,
}

impl RowMask {
    /// Changed and total bytes, whitespace aside.
    fn changed(&self) -> (usize, usize) {
        self.text
            .bytes()
            .zip(&self.marks)
            .filter(|(byte, _)| !byte.is_ascii_whitespace())
            .fold((0, 0), |(changed, total), (_, mark)| {
                (changed + usize::from(*mark == Mark::Changed), total + 1)
            })
    }
}

/// Rewritten lines share stray names and punctuation. Emphasis helps only where both sides keep most of what their surviving lines hold.
fn is_rewrite(run: &[DiffLine], masks: &[RowMask]) -> bool {
    [DiffSpanStyle::Removed, DiffSpanStyle::Added]
        .into_iter()
        .any(|side| {
            let (changed, total) = run
                .iter()
                .zip(masks)
                .filter(|(line, _)| line.style == side)
                .map(|(_, mask)| mask.changed())
                .filter(|(changed, total)| changed != total)
                .fold((0, 0), |sum, row| (sum.0 + row.0, sum.1 + row.1));
            changed * 4 > total
        })
}

fn mark_changed(atoms: &[Atom], mask: &mut [Mark]) {
    for atom in atoms {
        mask[atom.range.clone()].fill(Mark::Changed);
    }
}

fn mark_edit(
    deleted: &[Atom],
    inserted: &[Atom],
    removed: &mut [Mark],
    added: &mut [Mark],
    grammar: &Language,
    aligned: impl Fn(usize, usize) -> bool,
) {
    mark_changed(deleted, removed);
    mark_changed(inserted, added);
    if deleted.is_empty() || inserted.is_empty() {
        return;
    }

    // Only paired rows have a word mask. Reflow can move a replacement onto an unpaired row.
    let prose = |atom: &&Atom| {
        grammar
            .node_kind_for_id(atom.kind)
            .is_some_and(is_string_or_comment)
    };
    for (x, y) in deleted
        .iter()
        .filter(prose)
        .zip(inserted.iter().filter(prose))
    {
        if x.kind == y.kind
            && aligned(x.range.start, y.range.start)
            && aligned(x.range.end - 1, y.range.end - 1)
        {
            removed[x.range.clone()].fill(Mark::KeepWord);
            added[y.range.clone()].fill(Mark::KeepWord);
        }
    }
}

fn eligible(run: &[DiffLine]) -> bool {
    run.len() > 2
        && run.iter().any(|l| l.style == DiffSpanStyle::Removed)
        && run.iter().any(|l| l.style == DiffSpanStyle::Added)
        && run
            .iter()
            .all(|l| l.conflict_kind == ConflictLineKind::None)
}

impl Side<'_> {
    pub(super) fn position(&self, line: &DiffLine) -> Option<usize> {
        Some(
            self.lines
                .get(self.text, line.old_line_no.or(line.new_line_no)?)?
                .0,
        )
    }

    // Skip runs that cut through an atomic string or comment.
    fn range(&self, run: &[DiffLine], style: DiffSpanStyle) -> Option<Range<usize>> {
        let mut lines = run.iter().filter(|l| l.style == style);
        let first = lines.next()?;
        let last = lines.next_back().unwrap_or(first);
        let start = self.position(first)?;
        let end = self.position(last)? + last.spans.iter().map(|s| s.text.len()).sum::<usize>();
        let atoms = &self.tree.atoms;
        let a = atoms.partition_point(|t| t.range.end <= start);
        let b = atoms.partition_point(|t| t.range.start < end);
        (a < b && atoms[a].range.start >= start && atoms[b - 1].range.end <= end).then_some(a..b)
    }
}
