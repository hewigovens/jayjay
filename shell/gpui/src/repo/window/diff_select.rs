use gpui::{App, Context};
use jayjay_core::diff::build_diff_display_lines;
use jayjay_core::diff::side_by_side::build_side_by_side_rows;

use super::{DiffPointer, RepoWindow};
use crate::diff::{DiffSelection, GutterLineSelection, SbsSide, word_at};

impl RepoWindow {
    pub fn start_diff_selection(
        &mut self,
        line_ix: usize,
        col: usize,
        side: SbsSide,
        cx: &mut Context<Self>,
    ) {
        self.diff.gutter_selection = None;
        self.diff.selection = Some(DiffSelection::start(line_ix, col, side));
        cx.notify();
    }

    pub(crate) fn extend_diff_selection(
        &mut self,
        line_ix: usize,
        col: usize,
        side: SbsSide,
        cx: &mut Context<Self>,
    ) {
        let Some(sel) = self.diff.selection.as_mut() else {
            return;
        };
        if !sel.dragging || sel.side != side {
            return;
        }
        if sel.focus_line == line_ix && sel.focus_col == col {
            return;
        }
        sel.extend(line_ix, col);
        cx.notify();
    }

    pub(crate) fn finish_diff_selection(&mut self, cx: &mut Context<Self>) {
        let Some(sel) = self.diff.selection.as_mut() else {
            return;
        };
        sel.dragging = false;
        cx.notify();
    }

    pub(crate) fn select_word(&mut self, pointer: &DiffPointer, cx: &mut Context<Self>) {
        let word = word_at(&pointer.rows.text(pointer.at), pointer.col);
        self.diff.gutter_selection = None;
        self.diff.selection = Some(DiffSelection::word(pointer.at.ix, word, pointer.at.side));
        cx.notify();
    }

    pub fn start_gutter_selection(&mut self, path: String, line_ix: usize, cx: &mut Context<Self>) {
        self.diff.selection = None;
        self.diff.gutter_selection = Some(GutterLineSelection::start(path, line_ix));
        cx.notify();
    }

    pub fn shift_extend_gutter_selection(
        &mut self,
        path: String,
        line_ix: usize,
        cx: &mut Context<Self>,
    ) {
        self.diff.selection = None;
        match self.diff.gutter_selection.as_mut() {
            Some(sel) if sel.path == path => sel.extend(line_ix),
            _ => self.diff.gutter_selection = Some(GutterLineSelection::start(path, line_ix)),
        }
        cx.notify();
    }

    pub fn extend_gutter_selection(&mut self, path: &str, line_ix: usize, cx: &mut Context<Self>) {
        let Some(sel) = self.diff.gutter_selection.as_mut() else {
            return;
        };
        if sel.path != path || sel.focus_line_ix == line_ix {
            return;
        }
        sel.extend(line_ix);
        cx.notify();
    }

    pub fn selected_diff_text(&self, cx: &App) -> Option<String> {
        let text = self.diff_selection_text(self.diff.selection.as_ref()?, cx)?;
        (!text.is_empty()).then_some(text)
    }

    pub(crate) fn copy_diff_selection(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = self.selected_diff_text(cx) {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        }
    }

    fn diff_selection_text(&self, sel: &DiffSelection, cx: &App) -> Option<String> {
        let fd = self.vm.read(cx).shown.diff()?;
        let mut out: Vec<String> = Vec::new();
        match sel.side {
            SbsSide::Unified => {
                let display_lines = build_diff_display_lines(&fd.lines);
                for ix in sel.line_range() {
                    let Some(line) = display_lines.get(ix) else {
                        continue;
                    };
                    let text: String = line.spans.iter().map(|s| s.text.as_str()).collect();
                    out.extend(sel.selected_text(ix, &text));
                }
            }
            SbsSide::Old | SbsSide::New => {
                let rows = build_side_by_side_rows(&fd.lines);
                for ix in sel.line_range() {
                    let Some(row) = rows.get(ix) else { continue };
                    let spans = if matches!(sel.side, SbsSide::Old) {
                        &row.old.spans
                    } else {
                        &row.new.spans
                    };
                    let text: String = spans.iter().map(|s| s.text.as_str()).collect();
                    out.extend(sel.selected_text(ix, &text));
                }
            }
        }
        Some(out.join("\n"))
    }
}
