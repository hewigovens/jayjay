use std::collections::HashSet;

use super::Emphasis;
use super::mark::EditMarks;
use super::row_mask::RowMask;
use crate::structural::alignment::Alignment;
use crate::structural::anchors::Match;
use crate::structural::side::{Instant, Side};
use crate::types::{ConflictLineKind, DiffLine, DiffSpanStyle, LinePosition, LineSpan};

pub(super) struct ChangedRun<'a> {
    rows: &'a [DiffLine],
    span: LineSpan,
    sides: [&'a Side<'a>; 2],
    alignment: Alignment<'a>,
    keeps_word_diff: Vec<bool>,
}

impl<'a> ChangedRun<'a> {
    pub(super) fn is_eligible(rows: &[DiffLine]) -> bool {
        rows.len() > 2
            && rows.iter().any(|l| l.style == DiffSpanStyle::Removed)
            && rows.iter().any(|l| l.style == DiffSpanStyle::Added)
            && rows
                .iter()
                .all(|l| l.conflict_kind == ConflictLineKind::None)
    }

    pub(super) fn new(
        rows: &'a [DiffLine],
        span: LineSpan,
        sides: [&'a Side<'a>; 2],
        anchors: &[Match],
        deadline: Instant,
    ) -> Option<Self> {
        let [old, new] = sides;
        let atoms = [
            old.atoms_in(rows, DiffSpanStyle::Removed)?,
            new.atoms_in(rows, DiffSpanStyle::Added)?,
        ];
        let mut alignment = Alignment::new(sides, atoms, anchors, deadline);
        let mut keeps_word_diff = vec![false; rows.len()];
        for (index, pair) in rows.windows(2).enumerate() {
            if let Some(removed) = old.atoms_in(&pair[..1], DiffSpanStyle::Removed)
                && let Some(added) = new.atoms_in(&pair[1..], DiffSpanStyle::Added)
                && Instant::now() < deadline
                && alignment.keep_rows_together([removed, added], deadline)
            {
                keeps_word_diff[index..index + 2].fill(true);
            }
        }
        Some(Self {
            rows,
            span,
            sides,
            alignment,
            keeps_word_diff,
        })
    }

    pub(super) fn emphasis(&self, marks: &mut EditMarks<'_>) -> Option<Emphasis> {
        let [old, new] = self.sides;
        let old_start = self.rows.iter().find_map(|line| line.old_line_position)?;
        let new_start = self.rows.iter().find_map(|line| line.new_line_position)?;
        for edit in self.alignment.edits() {
            marks.mark_edit(edit, |a, b| {
                old.lines.line_at(a).index() + new_start.index()
                    == new.lines.line_at(b).index() + old_start.index()
            });
        }
        let mut masks = self.span.lines().zip(self.row_masks(marks)?);
        let mut rest = self.rows;
        let mut emphasis = Vec::new();
        for chunk in self.keeps_word_diff.chunk_by(|a, b| a == b) {
            let (rows, after) = rest.split_at(chunk.len());
            rest = after;
            let (positions, masks): (Vec<_>, Vec<_>) = masks.by_ref().take(chunk.len()).unzip();
            if !chunk[0] && !RowMask::are_rewritten(&masks, rows) {
                emphasis.extend(
                    positions
                        .into_iter()
                        .zip(masks.into_iter().map(RowMask::into_marks)),
                );
            }
        }
        Some(emphasis)
    }

    fn row_masks(&self, marks: &EditMarks<'_>) -> Option<Vec<RowMask>> {
        let replaced = self.replaced_lines();
        self.rows
            .iter()
            .map(|line| {
                let s = usize::from(line.style != DiffSpanStyle::Removed);
                let side = self.sides[s];
                let start = side.position(line)?;
                let text = line.text();
                side.text.get(start..)?.starts_with(&text).then(|| RowMask {
                    marks: marks.of(s, start..start + text.len()).to_vec(),
                    replaced: replaced[s].contains(&side.lines.line_at(start)),
                    text,
                })
            })
            .collect()
    }

    /// Lines that keep nothing themselves but replace part of a line that does.
    fn replaced_lines(&self) -> [HashSet<LinePosition>; 2] {
        let kept = [0, 1].map(|s| self.alignment.kept_lines(s));
        let mut replaced = [HashSet::new(), HashSet::new()];
        for edit in self.alignment.edits() {
            if edit.iter().any(|atoms| atoms.is_empty()) {
                continue;
            }
            let lines = [0, 1]
                .map(|s| [edit[s].start, edit[s].end - 1].map(|atom| self.sides[s].line_of(atom)));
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
        replaced
    }
}
