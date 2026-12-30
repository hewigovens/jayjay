use gpui::{App, Context, point, px};

use super::plan::StackBody;
use crate::repo::window::RepoWindow;

impl RepoWindow {
    pub(crate) fn shows_diff_stack(&self) -> bool {
        self.diff.stack.plan.is_some()
    }

    pub(crate) fn shows_all_file_diffs(&self, cx: &App) -> bool {
        crate::app::config::current(cx).diff.show_all_file_diffs && !self.diff.stack.solo
    }

    /// Whether Escape would bring the stack back.
    pub(crate) fn shows_file_alone(&self, cx: &App) -> bool {
        self.diff.stack.solo && self.stackable_files(cx).is_some()
    }

    pub(crate) fn show_all_file_diffs(&mut self, cx: &mut Context<Self>) {
        self.diff.stack.solo = false;
        cx.notify();
    }

    pub(crate) fn toggle_show_all_file_diffs(&mut self, cx: &mut Context<Self>) {
        let shows_all = self.shows_all_file_diffs(cx);
        crate::app::config::update(cx, |config| config.diff.show_all_file_diffs = !shows_all);
        self.show_all_file_diffs(cx);
    }

    pub(crate) fn show_stacked_file_alone(&mut self, hunk_ix: usize, cx: &mut Context<Self>) {
        self.diff.stack.solo = true;
        self.select_file(hunk_ix, cx);
        cx.notify();
    }

    pub(crate) fn retry_stacked_diffs(&mut self, cx: &mut Context<Self>) {
        self.vm.update(cx, |vm, cx| vm.retry_failed_diffs(cx));
    }

    pub(crate) fn toggle_stacked_file_collapse(&mut self, path: &str, cx: &mut Context<Self>) {
        self.diff.stack.collapsed.toggle(path);
        cx.notify();
    }

    pub(crate) fn expand_all_stacked_files(&mut self, cx: &mut Context<Self>) {
        self.diff.stack.collapsed.expand_all();
        cx.notify();
    }

    pub(crate) fn collapse_all_stacked_files(&mut self, cx: &mut Context<Self>) {
        let Some(plan) = &self.diff.stack.plan else {
            return;
        };
        let paths: Vec<String> = plan
            .order
            .iter()
            .map(|ix| plan.files[*ix].path.clone())
            .collect();
        self.diff.stack.collapsed.collapse_all(paths);
        cx.notify();
    }

    /// A click inside a stacked file makes it the selected one, so what follows acts on it without leaving the stack.
    pub(crate) fn activate_stacked_file(&mut self, hunk_ix: usize, cx: &mut Context<Self>) {
        if self.vm.read(cx).selected_file_ix == Some(hunk_ix) {
            return;
        }
        self.collapse_file_multi_select(hunk_ix, cx);
        self.reset_diff_panel_for_new_file(cx);
        let vm = self.vm.clone();
        vm.update(cx, |vm, cx| vm.select_file(hunk_ix, cx));
    }

    /// Whether the selected file's rows are built, so that a row of it can be scrolled to; brings the file into view to build them otherwise. True without a stack.
    pub(crate) fn scroll_stack_to_selected_file(&self, cx: &App) -> bool {
        let Some(plan) = &self.diff.stack.plan else {
            return true;
        };
        let selected = self.vm.read(cx).selected_file_ix;
        let is_built = plan.blocks.iter().any(|block| {
            Some(block.hunk_ix) == selected && matches!(block.body, StackBody::Rows { .. })
        });
        if !is_built && let Some(block) = plan.order.iter().position(|ix| Some(*ix) == selected) {
            let scroll = &self.diff.stack.scroll;
            scroll.set_offset(point(scroll.offset().x, px(-plan.layout.top(block))));
        }
        is_built
    }

    pub(crate) fn scroll_diff_stack_to_row(&self, row: usize, cx: &App) -> bool {
        let Some(top) = self.stack_row_top(row, cx) else {
            return false;
        };
        let scroll = &self.diff.stack.scroll;
        let viewport = f32::from(scroll.bounds().size.height);
        scroll.set_offset(point(scroll.offset().x, px(-(top - viewport / 2.).max(0.))));
        true
    }
}
