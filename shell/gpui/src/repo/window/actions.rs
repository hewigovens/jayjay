use gpui::{Context, Modifiers, ScrollStrategy, SharedString, point, px};
use jayjay_core::dag::SelectionClick;

use super::{ActivePane, RepoWindow, Toast};
use crate::ui::selection::click_from_modifiers;
use crate::windows::bookmark_manager::BookmarkManagerView;
use crate::windows::overview::OverviewView;

impl RepoWindow {
    pub fn handle_change_row_click(
        &mut self,
        ix: usize,
        modifiers: Modifiers,
        cx: &mut Context<Self>,
    ) {
        match click_from_modifiers(&modifiers, cx) {
            SelectionClick::Replace => self.select_change(ix, cx),
            click => self.update_change_selection(ix, click, cx),
        }
    }

    pub fn select_change(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.lane_end_blink = None;
        self.prepare_change_selection(cx);
        self.file_column.multi_select.clear();
        if self.vm.read(cx).selected != Some(ix) {
            self.reset_diff_panel_for_new_file(cx);
        } else {
            self.diff.selection = None;
        }
        let vm = self.vm.clone();
        vm.update(cx, |vm, cx| vm.select_change(ix, cx));
    }

    fn update_change_selection(
        &mut self,
        ix: usize,
        click: SelectionClick,
        cx: &mut Context<Self>,
    ) {
        self.prepare_change_selection(cx);
        self.file_column.multi_select.clear();
        self.reset_diff_panel_for_new_file(cx);
        self.vm
            .update(cx, |vm, cx| vm.update_change_selection(ix, click, cx));
    }

    fn prepare_change_selection(&mut self, cx: &mut Context<Self>) {
        if self.diff_edit_active() {
            self.exit_diff_edit(cx);
        }
        if self.conflict_editor.active || self.conflict_editor.preparing {
            self.exit_conflict_editor(cx);
        }
        self.active_pane = if self.layout.sidebar_hidden {
            ActivePane::FileColumn
        } else {
            ActivePane::Sidebar
        };
        self.focused_control = None;
        self.find.matches.clear();
        self.find.current = 0;
    }

    pub(crate) fn reveal_change_id(&mut self, change_id: &str, cx: &mut Context<Self>) {
        self.show_sidebar(cx);
        let ix = {
            let vm = self.vm.read(cx);
            vm.graph.changes.iter().position(|change| {
                // A divergent revision is addressed by commit id; other callers pass a change id or its prefix.
                change.commit_id.id == change_id || change.change_id.starts_with(change_id)
            })
        };
        if let Some(ix) = ix {
            self.scrolls
                .changes
                .scroll_to_item(ix, ScrollStrategy::Center);
            self.select_change(ix, cx);
        }
    }

    pub(crate) fn open_bookmark_manager(&mut self, cx: &mut Context<Self>) {
        BookmarkManagerView::open(cx.entity(), self.vm.clone(), cx);
    }

    pub(crate) fn open_overview(&mut self, cx: &mut Context<Self>) {
        if self.vm.read(cx).repo.is_none() {
            self.show_toast(jayjay_i18n::repo::repository_not_open(), cx);
            return;
        }
        OverviewView::open(cx.entity(), self.vm.clone(), cx);
    }

    pub fn select_file(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.collapse_file_multi_select(ix, cx);
        self.focus_file(ix, cx);
    }

    pub(crate) fn focus_file(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.conflict_editor.active || self.conflict_editor.preparing {
            self.exit_conflict_editor(cx);
        }
        self.active_pane = ActivePane::FileColumn;
        self.focused_control = None;
        if self.vm.read(cx).selected_file_ix == Some(ix) {
            cx.notify();
            return;
        }

        self.reset_diff_panel_for_new_file(cx);
        let vm = self.vm.clone();
        vm.update(cx, |vm, cx| vm.select_file(ix, cx));
    }

    pub(super) fn reset_diff_panel_for_new_file(&mut self, cx: &mut Context<Self>) {
        self.diff.selection = None;
        self.diff.gutter_selection = None;
        self.diff.rich_preview = None;
        self.vm
            .update(cx, |vm, _| vm.projection_mode_override = None);
        self.reset_context_expansion();
        let base = self.scrolls.diff.0.borrow().base_handle.clone();
        let offset = base.offset();
        base.set_offset(point(offset.x, px(0.)));
        self.scrolls
            .diff
            .scroll_to_item_strict(0, ScrollStrategy::Top);
        self.diff.markdown_scroll.set_offset(point(px(0.), px(0.)));
        self.diff.markdown_images.borrow_mut().clear();
        self.diff.markdown_expanded.clear();
    }

    pub(crate) fn toggle_markdown_collapsed(
        &mut self,
        key: (usize, Option<usize>),
        cx: &mut Context<Self>,
    ) {
        let Some(document) = self.vm.read(cx).shown.markdown_preview.clone() else {
            return;
        };
        self.diff.markdown_expanded.toggle(&document, key);
        cx.notify();
    }

    pub fn edit_selected_description(&mut self, cx: &mut Context<Self>) {
        let Some(change) = self.vm.read(cx).selected_change().cloned() else {
            return;
        };
        if change.is_immutable {
            self.show_toast(jayjay_i18n::repo::immutable_change_cannot_be_edited(), cx);
            return;
        }
        if !change.edits_description_in_header() {
            return;
        }
        self.open_edit_description(
            change.selection_revision().to_owned(),
            change.description.clone(),
            cx,
        );
    }

    pub(crate) fn toggle_annotate(&mut self, cx: &mut Context<Self>) {
        let vm = self.vm.clone();
        vm.update(cx, |vm, cx| vm.toggle_annotate(cx));
    }

    pub(crate) fn load_more(&mut self, cx: &mut Context<Self>) {
        let vm = self.vm.clone();
        vm.update(cx, |vm, cx| vm.load_more(cx));
    }

    pub(crate) fn mark_copied(&mut self, id: SharedString, cx: &mut Context<Self>) {
        self.feedback.recently_copied = Some(id.clone());
        cx.notify();
        let id_for_clear = id;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(1500))
                .await;
            let _ = this.update(cx, move |view, cx| {
                if view.feedback.recently_copied.as_ref() == Some(&id_for_clear) {
                    view.feedback.recently_copied = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn show_error(&mut self, error: impl std::fmt::Display, cx: &mut Context<Self>) {
        self.vm.update(cx, |vm, cx| {
            vm.present_error(error);
            cx.notify();
        });
    }

    pub(crate) fn show_toast(&mut self, message: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.present_toast(message.into(), None, cx);
    }

    pub(crate) fn present_toast(
        &mut self,
        message: SharedString,
        undo_operation_id: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let seconds = jayjay_core::toast::duration_seconds(&message, undo_operation_id.is_some());
        let duration = std::time::Duration::from_secs_f64(seconds);
        self.feedback.toast = Some(Toast {
            message,
            undo_operation_id,
        });
        self.feedback.toast_dismiss = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(duration).await;
            let _ = this.update(cx, |view, cx| {
                view.feedback.toast = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub fn toggle_dir(&mut self, path: String, cx: &mut Context<Self>) {
        if !self.collapsed_dirs.remove(&path) {
            self.collapsed_dirs.insert(path);
        }
        cx.notify();
    }
}
