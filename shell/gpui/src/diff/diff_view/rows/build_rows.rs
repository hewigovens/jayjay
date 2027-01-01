use std::collections::HashMap;

use gpui::SharedString;
use jayjay_core::diff::{
    ColumnCount, ColumnPosition, DiffLine, DiffSide, LinePosition, TAB_SPACES, WrappedDiffLine,
    change_groups,
};
use jayjay_review::{NoteSide, NoteStatus, ReviewNoteStatus};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use super::diff_render_rows::{DiffRenderRow, DiffRenderRows, NoteDotKind};

/// `notes` must already be filtered to this file's path + identity.
pub fn build_diff_render_rows(
    wrapped: &[WrappedDiffLine],
    display_lines: &[DiffLine],
    notes: &[ReviewNoteStatus],
    cols: ColumnCount,
) -> DiffRenderRows {
    let by_line = notes_by_display_line(display_lines, notes);
    let mut rows = Vec::with_capacity(wrapped.len());
    let mut dots = HashMap::new();
    let mut note_indents = HashMap::new();

    for (ix, fragment) in wrapped.iter().enumerate() {
        rows.push(DiffRenderRow::Line(ix));
        // Only the wrap head anchors notes; continuation fragments carry no line number.
        if fragment.columns.start() != ColumnPosition::START {
            continue;
        }
        let Some(matches) = by_line.get(&fragment.line_position) else {
            continue;
        };
        if matches.iter().any(|m| m.status == NoteStatus::Current) {
            dots.insert(ix, NoteDotKind::Active);
        } else if matches.iter().any(|m| m.status == NoteStatus::Resolved) {
            dots.insert(ix, NoteDotKind::Resolved);
        }
        let indent_cols = display_lines
            .get(fragment.line_position.index() as usize)
            .map(leading_indent_cols)
            .unwrap_or_default();
        for note in matches
            .iter()
            .filter(|m| m.status == NoteStatus::Current && !m.note.resolved)
        {
            push_note_rows(&mut rows, &mut note_indents, note, cols, indent_cols);
        }
    }

    DiffRenderRows {
        rows,
        dots,
        note_indents,
    }
}

fn leading_indent_cols(line: &DiffLine) -> ColumnCount {
    line.text()
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .map(|c| {
            if c == '\t' {
                ColumnCount::from_len(TAB_SPACES.len())
            } else {
                ColumnCount::ONE
            }
        })
        .sum()
}

fn push_note_rows(
    rows: &mut Vec<DiffRenderRow>,
    note_indents: &mut HashMap<usize, ColumnCount>,
    note: &ReviewNoteStatus,
    cols: ColumnCount,
    indent_cols: ColumnCount,
) {
    // Narrow by the indent or the note text would overflow the diff's wrap column.
    let wrap_cols = cols.saturating_sub(indent_cols);
    let body_lines = wrap_note_body(&note.note.body, wrap_cols);
    let last_ix = body_lines.len().saturating_sub(1);
    let note_id: SharedString = note.note.id.clone().into();
    for (ix, text) in body_lines.into_iter().enumerate() {
        note_indents.insert(rows.len(), indent_cols);
        rows.push(DiffRenderRow::NoteText {
            note_id: note_id.clone(),
            text: text.into(),
            is_first: ix == 0,
            is_last: ix == last_ix,
        });
    }
}

/// A note's `(side, line)` is a file line number, not a display index.
fn notes_by_display_line<'a>(
    display_lines: &[DiffLine],
    notes: &'a [ReviewNoteStatus],
) -> HashMap<LinePosition, Vec<&'a ReviewNoteStatus>> {
    if notes.is_empty() {
        return HashMap::new();
    }
    let mut by_anchor: HashMap<(DiffSide, LinePosition), Vec<&ReviewNoteStatus>> = HashMap::new();
    for note in notes {
        let side = match note.note.side {
            NoteSide::Old => DiffSide::Old,
            NoteSide::New => DiffSide::New,
        };
        by_anchor
            .entry((side, note.note.line))
            .or_default()
            .push(note);
    }

    let mut result: HashMap<LinePosition, Vec<&ReviewNoteStatus>> = HashMap::new();
    for group in change_groups(display_lines) {
        for position in group.lines.lines() {
            let Some(line) = display_lines.get(position.index() as usize) else {
                continue;
            };
            let Some(key) = line.anchor_side_and_position() else {
                continue;
            };
            if let Some(matches) = by_anchor.get(&key) {
                result.insert(position, matches.clone());
            }
        }
    }
    result
}

/// Pre-wraps at the diff's `cols` in display cells: `uniform_list` rows are fixed-height and cannot reflow.
fn wrap_note_body(body: &str, cols: ColumnCount) -> Vec<String> {
    let cols = cols.max(ColumnCount::ONE);
    let mut out = Vec::new();
    for paragraph in body.split('\n') {
        let mut line = String::new();
        let mut width = ColumnCount::ZERO;
        for word in paragraph.split_whitespace() {
            let word_width = ColumnCount::from_len(word.width());
            let after_gap = if width.is_zero() {
                width
            } else {
                width.saturating_add(ColumnCount::ONE)
            };
            let after_word = after_gap.saturating_add(word_width);
            if after_word <= cols {
                if after_gap > width {
                    line.push(' ');
                }
                line.push_str(word);
                width = after_word;
                continue;
            }
            if !width.is_zero() {
                out.push(std::mem::take(&mut line));
                width = ColumnCount::ZERO;
            }
            // A word wider than the note, such as a CJK sentence without spaces, breaks between graphemes.
            for grapheme in word.graphemes(true) {
                let grapheme_width = ColumnCount::from_len(grapheme.width());
                if !width.is_zero() && width.saturating_add(grapheme_width) > cols {
                    out.push(std::mem::take(&mut line));
                    width = ColumnCount::ZERO;
                }
                line.push_str(grapheme);
                width = width.saturating_add(grapheme_width);
            }
        }
        out.push(line);
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}
