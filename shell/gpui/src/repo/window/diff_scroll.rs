use gpui::{App, Context, KeyDownEvent, ScrollStrategy, point, px};
use jayjay_core::diff::{
    DiffSide, DiffSpanStyle, FilePosition, LinePosition, build_diff_display_lines,
};

use super::RepoWindow;
use crate::app::fonts;
use crate::app::theme::theme;
use crate::diff::DiffViewMode;
use crate::diff::row_index_for_line;
use crate::diff::wrap::{
    sbs_line_to_row, visual_index_for_line, visual_index_for_sbs_row, wrap_cols_from_bounds,
};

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

    /// Shows a position in the display lines, which may be on a row its line wraps to.
    pub(super) fn scroll_diff_to(&self, position: FilePosition, cx: &App) {
        let vm = self.vm.read(cx);
        let advance = fonts::mono_advance(cx, px(theme(cx).code_font_size()));
        let display_line = position.line();
        let item_ix = vm
            .shown
            .diff()
            .map(|diff| {
                let view_mode = vm.effective_view_mode(cx);
                let label_cols = self.diff.wrap_cache.borrow_mut().moved_label_cols(diff, cx);
                if view_mode == DiffViewMode::Unified {
                    let cols = wrap_cols_from_bounds(self.diff.unified_bounds.get(), advance);
                    let wrapped = self
                        .diff
                        .wrap_cache
                        .borrow_mut()
                        .unified(diff, cols, label_cols);
                    let w_ix = visual_index_for_line(&wrapped, position);
                    // Route through the row list `unified_body` renders, or a note above the target shifts the scroll.
                    self.diff_render_rows(cx)
                        .map(|rendered| row_index_for_line(&rendered.rows, w_ix))
                        .unwrap_or(w_ix)
                } else {
                    // SBS pairs Removed/Added and may wrap each side, so translate the line through pairing first, then through wrap.
                    let index = display_line.index() as usize;
                    let position = match sbs_line_to_row(&diff.lines).get(index) {
                        Some(&row) => position.with_line(row),
                        None => position,
                    };
                    let display_lines = self.diff.wrap_cache.borrow_mut().display_lines(diff);
                    let side = match display_lines.get(index) {
                        Some(line) if line.style == DiffSpanStyle::Removed => DiffSide::Old,
                        _ => DiffSide::New,
                    };
                    let old_cols = wrap_cols_from_bounds(self.diff.sbs_old_bounds.get(), advance);
                    let new_cols = wrap_cols_from_bounds(self.diff.sbs_new_bounds.get(), advance);
                    let wrapped = self
                        .diff
                        .wrap_cache
                        .borrow_mut()
                        .side_by_side(diff, old_cols, new_cols, label_cols);
                    visual_index_for_sbs_row(&wrapped, position, side)
                }
            })
            .unwrap_or(display_line.index() as usize);
        if self.scroll_diff_stack_to_row(item_ix, cx) {
            return;
        }
        self.scrolls
            .diff
            .scroll_to_item(item_ix, ScrollStrategy::Center);
    }

    /// `line_position` is where the other copy starts, on the side opposite a `from` row.
    pub(crate) fn reveal_moved_counterpart(
        &mut self,
        from: DiffSpanStyle,
        line_position: LinePosition,
        cx: &mut Context<Self>,
    ) {
        let Some(diff) = self.vm.read(cx).shown.diff().cloned() else {
            return;
        };
        let target = build_diff_display_lines(&diff.lines)
            .iter()
            .position(|line| {
                if from == DiffSpanStyle::Removed {
                    line.style == DiffSpanStyle::Added
                        && line.new_line_position == Some(line_position)
                } else {
                    line.style == DiffSpanStyle::Removed
                        && line.old_line_position == Some(line_position)
                }
            });
        if let Some(index) = target {
            self.scroll_diff_to(FilePosition::from_indexes(index as u32, 0), cx);
            cx.notify();
        }
    }
}
