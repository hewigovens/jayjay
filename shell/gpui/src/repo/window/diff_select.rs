use gpui::Context;
use jayjay_core::diff::side_by_side::build_side_by_side_rows;
use jayjay_core::diff::{FilePosition, LinePosition, build_diff_display_lines};

use super::RepoWindow;
use crate::diff::{DiffSelection, GutterLineSelection, SbsSide, word_at};

impl RepoWindow {
    pub fn start_diff_selection(
        &mut self,
        position: FilePosition,
        side: SbsSide,
        cx: &mut Context<Self>,
    ) {
        self.diff.gutter_selection = None;
        self.diff.selection = Some(DiffSelection::start(position, side));
        cx.notify();
    }

    pub(crate) fn extend_diff_selection(
        &mut self,
        position: FilePosition,
        side: SbsSide,
        cx: &mut Context<Self>,
    ) {
        let Some(sel) = self.diff.selection.as_mut() else {
            return;
        };
        if !sel.dragging || sel.side != side {
            return;
        }
        if sel.focus == position {
            return;
        }
        sel.extend(position);
        cx.notify();
    }

    pub(crate) fn finish_diff_selection(&mut self, cx: &mut Context<Self>) {
        let Some(sel) = self.diff.selection.as_mut() else {
            return;
        };
        sel.dragging = false;
        cx.notify();
    }

    pub(crate) fn select_word(
        &mut self,
        position: FilePosition,
        side: SbsSide,
        cx: &mut Context<Self>,
    ) {
        let line_text = self.diff_line_text(position.line(), side, cx);
        let Some(text) = line_text else { return };
        let word = word_at(&text, position.column());
        self.diff.gutter_selection = None;
        self.diff.selection = Some(DiffSelection::word(position.line(), word, side));
        cx.notify();
    }

    pub fn start_gutter_selection(
        &mut self,
        path: String,
        line: LinePosition,
        cx: &mut Context<Self>,
    ) {
        self.diff.selection = None;
        self.diff.gutter_selection = Some(GutterLineSelection::start(path, line));
        cx.notify();
    }

    pub fn shift_extend_gutter_selection(
        &mut self,
        path: String,
        line: LinePosition,
        cx: &mut Context<Self>,
    ) {
        self.diff.selection = None;
        match self.diff.gutter_selection.as_mut() {
            Some(sel) if sel.path == path => sel.extend(line),
            _ => self.diff.gutter_selection = Some(GutterLineSelection::start(path, line)),
        }
        cx.notify();
    }

    pub fn extend_gutter_selection(
        &mut self,
        path: &str,
        line: LinePosition,
        cx: &mut Context<Self>,
    ) {
        let Some(sel) = self.diff.gutter_selection.as_mut() else {
            return;
        };
        if sel.path != path || sel.focus == line {
            return;
        }
        sel.extend(line);
        cx.notify();
    }

    pub(crate) fn copy_diff_selection(&mut self, cx: &mut Context<Self>) {
        let Some(sel) = self.diff.selection else {
            return;
        };
        let text = self.diff_selection_text(&sel, cx);
        if let Some(text) = text
            && !text.is_empty()
        {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        }
    }

    fn diff_line_text(
        &self,
        line: LinePosition,
        side: SbsSide,
        cx: &Context<Self>,
    ) -> Option<String> {
        let fd = self.vm.read(cx).shown.diff()?;
        match side {
            SbsSide::Unified => {
                let display_lines = build_diff_display_lines(&fd.lines);
                let line = display_lines.get(line.index() as usize)?;
                Some(line.spans.iter().map(|s| s.text.as_str()).collect())
            }
            SbsSide::Old | SbsSide::New => {
                let rows = build_side_by_side_rows(&fd.lines);
                let row = rows.get(line.index() as usize)?;
                let spans = if matches!(side, SbsSide::Old) {
                    &row.old.spans
                } else {
                    &row.new.spans
                };
                Some(spans.iter().map(|s| s.text.as_str()).collect())
            }
        }
    }

    fn diff_selection_text(&self, sel: &DiffSelection, cx: &Context<Self>) -> Option<String> {
        let fd = self.vm.read(cx).shown.diff()?;
        let mut out: Vec<String> = Vec::new();
        match sel.side {
            SbsSide::Unified => {
                let display_lines = build_diff_display_lines(&fd.lines);
                for position in sel.line_span().lines() {
                    let Some(line) = display_lines.get(position.index() as usize) else {
                        continue;
                    };
                    let text: String = line.spans.iter().map(|s| s.text.as_str()).collect();
                    out.extend(sel.selected_text(position, &text));
                }
            }
            SbsSide::Old | SbsSide::New => {
                let rows = build_side_by_side_rows(&fd.lines);
                for position in sel.line_span().lines() {
                    let Some(row) = rows.get(position.index() as usize) else {
                        continue;
                    };
                    let spans = if matches!(sel.side, SbsSide::Old) {
                        &row.old.spans
                    } else {
                        &row.new.spans
                    };
                    let text: String = spans.iter().map(|s| s.text.as_str()).collect();
                    out.extend(sel.selected_text(position, &text));
                }
            }
        }
        Some(out.join("\n"))
    }
}
