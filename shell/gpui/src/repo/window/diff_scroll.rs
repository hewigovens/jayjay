use gpui::{App, Context, KeyDownEvent, ScrollStrategy, point, px};
use jayjay_core::diff::{DiffSpanStyle, build_diff_display_lines};

use super::RepoWindow;
use crate::app::fonts;
use crate::app::theme::theme;
use crate::diff::wrap::{
    sbs_line_to_row, visual_index_for_line, visual_index_for_sbs_row, wrap_cols_from_bounds,
};
use crate::diff::{DiffViewMode, SourceRows, row_index_for_line};

impl RepoWindow {
    pub(super) fn handle_diff_page_key(
        &mut self,
        ev: &KeyDownEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        if ev.keystroke.modifiers.modified() {
            return false;
        }
        let handle = if self.shows_diff_stack() {
            self.diff.stack.scroll.clone()
        } else if self.diff.markdown_bounds.get().is_some() {
            self.diff.markdown_scroll.clone()
        } else {
            self.scrolls.diff.0.borrow().base_handle.clone()
        };
        let offset = handle.offset();
        let bottom = -handle.max_offset().y;
        let page = handle.bounds().size.height;
        let y = match ev.keystroke.key.as_str() {
            "pageup" => offset.y + page,
            "pagedown" => offset.y - page,
            "home" => px(0.),
            "end" => bottom,
            _ => return false,
        };
        handle.set_offset(point(offset.x, y.clamp(bottom, px(0.))));
        cx.notify();
        true
    }

    /// The rows the selected file's diff shows, wrapped as its body wraps them.
    pub(super) fn shown_source_rows(&self, cx: &App) -> Option<SourceRows> {
        self.source_rows(self.vm.read(cx).effective_view_mode(cx), cx)
    }

    pub(super) fn source_rows(&self, mode: DiffViewMode, cx: &App) -> Option<SourceRows> {
        let vm = self.vm.read(cx);
        let diff = vm.shown.diff()?;
        let advance = fonts::mono_advance(cx, px(theme(cx).code_font_size()));
        let mut cache = self.diff.wrap_cache.borrow_mut();
        let label_cols = cache.moved_label_cols(diff, cx);
        Some(match mode {
            DiffViewMode::Unified => {
                let cols = wrap_cols_from_bounds(self.diff.unified_bounds.get(), advance);
                SourceRows::Unified(cache.unified(diff, cols, label_cols))
            }
            DiffViewMode::SideBySide => {
                let old_cols = wrap_cols_from_bounds(self.diff.sbs_old_bounds.get(), advance);
                let new_cols = wrap_cols_from_bounds(self.diff.sbs_new_bounds.get(), advance);
                SourceRows::SideBySide(cache.side_by_side(diff, old_cols, new_cols, label_cols))
            }
        })
    }

    pub(super) fn scroll_diff_to_line(&self, line_ix: usize, cx: &App) {
        let ix = match self.vm.read(cx).shown.diff() {
            // SBS pairs Removed/Added, so a display line maps to a row through that pairing.
            Some(diff) if self.vm.read(cx).effective_view_mode(cx) == DiffViewMode::SideBySide => {
                sbs_line_to_row(&build_diff_display_lines(&diff.lines))
                    .get(line_ix)
                    .map_or(line_ix, |row| *row as usize)
            }
            _ => line_ix,
        };
        self.scroll_diff_to_source_row(ix, cx);
    }

    /// `ix` is a display line, or a row of a side-by-side diff before wrapping.
    pub(super) fn scroll_diff_to_source_row(&self, ix: usize, cx: &App) {
        // Shared wrap helpers operate in u32; scroll_to_item takes usize.
        let item_ix = match self.shown_source_rows(cx) {
            Some(SourceRows::Unified(lines)) => {
                let w_ix = visual_index_for_line(&lines, ix as u32) as usize;
                // Route through the row list `unified_body` renders, or a note above the target shifts the scroll.
                self.diff_render_rows(cx)
                    .map_or(w_ix, |rendered| row_index_for_line(&rendered.rows, w_ix))
            }
            Some(SourceRows::SideBySide(rows)) => {
                visual_index_for_sbs_row(&rows, ix as u32) as usize
            }
            None => ix,
        };
        if self.scroll_diff_stack_to_row(item_ix, cx) {
            return;
        }
        self.scrolls
            .diff
            .scroll_to_item(item_ix, ScrollStrategy::Center);
    }

    /// `line_no` is where the other copy starts, on the side opposite a `from` row.
    pub(crate) fn reveal_moved_counterpart(
        &mut self,
        from: DiffSpanStyle,
        line_no: u32,
        cx: &mut Context<Self>,
    ) {
        let Some(diff) = self.vm.read(cx).shown.diff().cloned() else {
            return;
        };
        let target = build_diff_display_lines(&diff.lines)
            .iter()
            .position(|line| {
                if from == DiffSpanStyle::Removed {
                    line.style == DiffSpanStyle::Added && line.new_line_no == Some(line_no)
                } else {
                    line.style == DiffSpanStyle::Removed && line.old_line_no == Some(line_no)
                }
            });
        if let Some(line_ix) = target {
            self.scroll_diff_to_line(line_ix, cx);
            cx.notify();
        }
    }
}
