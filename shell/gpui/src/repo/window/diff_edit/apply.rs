use gpui::{App, Context};
use jayjay_core::diff::LineCount;
use jayjay_core::{ChangeInfo, DiffEditDestination};

use super::state::hunk_supports_diff_edit;
use super::view::DiffEditSnapshot;
use crate::repo::view_model::mutations::DiffEditApplyRequest;
use crate::repo::window::RepoWindow;
use crate::repo::window::dag_drag::DagDrag;
use crate::repo::window::move_picker::MovePickerSource;

impl RepoWindow {
    pub fn diff_edit_has_selection(&self) -> bool {
        self.diff_edit.session.has_selection()
    }

    pub(super) fn diff_edit_selection_text(&self) -> String {
        self.diff_edit.session.summary_text()
    }

    pub(super) fn diff_edit_should_deselect(&self) -> bool {
        self.diff_edit.session.should_deselect()
    }

    pub fn diff_edit_snapshot(&self) -> DiffEditSnapshot {
        let working_copy = self.diff_edit.working_copy;
        let summary = self.diff_edit.session.summary();
        let destinations = if working_copy {
            vec![
                DiffEditDestination::NewParent,
                DiffEditDestination::RemoveFromSource,
            ]
        } else {
            vec![
                DiffEditDestination::NewChild,
                DiffEditDestination::NewParallel,
                DiffEditDestination::MoveToWorkingCopy,
                DiffEditDestination::RemoveFromSource,
            ]
        };
        DiffEditSnapshot {
            active: self.diff_edit.active,
            working_copy,
            description: self.diff_edit.message.clone(),
            destinations,
            selected_files: summary.files as usize,
            selected_lines: summary.lines,
        }
    }

    pub fn set_diff_edit_message(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.diff_edit.message = message.into();
        cx.notify();
    }

    /// (change-id subtitle, current message, session) for the description modal; None while inactive.
    pub(crate) fn diff_edit_description_context(&self) -> Option<(String, String, u64)> {
        if !self.diff_edit.active {
            return None;
        }
        let subtitle = self
            .diff_edit
            .change_id
            .as_deref()
            .unwrap_or_default()
            .chars()
            .take(12)
            .collect::<String>();
        Some((
            subtitle,
            self.diff_edit.message.clone(),
            self.diff_edit.epoch,
        ))
    }

    pub(crate) fn apply_diff_edit_description(&mut self, epoch: u64, text: String) {
        if self.diff_edit.active && self.diff_edit.epoch == epoch {
            self.diff_edit.message = text;
        }
    }

    pub fn start_diff_edit_apply(
        &mut self,
        destination: DiffEditDestination,
        cx: &mut Context<Self>,
    ) {
        if !self.diff_edit_ready_to_move(cx) {
            return;
        }
        if destination == DiffEditDestination::RemoveFromSource
            && !self.diff_edit_inverse_files_ready(cx)
        {
            self.show_toast(jayjay_i18n::repo::wait_for_all_editable_files_to(), cx);
            return;
        }
        let message = self.diff_edit.message.clone();
        self.apply_diff_edit(destination, message, cx);
    }

    fn diff_edit_inverse_files_ready(&self, cx: &Context<Self>) -> bool {
        self.vm.read(cx).files.as_ref().is_some_and(|hunks| {
            hunks
                .iter()
                .filter(|hunk| hunk_supports_diff_edit(hunk))
                .all(|hunk| {
                    self.diff_edit.session.is_loaded(&hunk.path)
                        || self.diff_edit.known_unsupported.contains_key(&hunk.path)
                })
        })
    }

    fn apply_diff_edit(
        &mut self,
        destination: DiffEditDestination,
        message: String,
        cx: &mut Context<Self>,
    ) {
        let Some(request) = self.build_diff_edit_request(destination, message, cx) else {
            self.show_toast(jayjay_i18n::repo::select_at_least_one_file_hunk(), cx);
            return;
        };
        self.vm
            .update(cx, |vm, cx| vm.apply_diff_edit(request, cx))
            .detach();
        self.exit_diff_edit(cx);
    }

    pub(super) fn diff_edit_drag(&self, cx: &App) -> Option<DagDrag> {
        if !self.diff_edit.active {
            return None;
        }
        let change = self
            .vm
            .read(cx)
            .selected_change_for_file_ops()
            .filter(|change| !change.is_immutable)?;
        let line_count = self.diff_edit.session.summary().lines;
        (!line_count.is_zero()).then(|| DagDrag::DiffSelection {
            source_commit_id: change.commit_id.id.clone(),
            line_count,
        })
    }

    pub(crate) fn open_move_diff_edit_picker(&mut self, cx: &mut Context<Self>) {
        if !self.diff_edit_ready_to_move(cx) {
            return;
        }
        let Some(DagDrag::DiffSelection {
            source_commit_id,
            line_count,
        }) = self.diff_edit_drag(cx)
        else {
            return;
        };
        self.open_move_picker(
            MovePickerSource::DiffSelection {
                source_commit_id,
                line_count,
            },
            cx,
        );
    }

    /// `source_commit_id` and `line_count` are what the drag or picker showed; a selection or source that changed since cancels the move.
    pub(crate) fn move_diff_edit_selection_into(
        &mut self,
        source_commit_id: &str,
        line_count: LineCount,
        destination: &ChangeInfo,
        cx: &mut Context<Self>,
    ) {
        if !self.diff_edit_ready_to_move(cx) {
            return;
        }
        let selection_unchanged = self.diff_edit.session.summary().lines == line_count
            && self
                .vm
                .read(cx)
                .selected_change_for_file_ops()
                .is_some_and(|change| change.commit_id.id == source_commit_id);
        if !selection_unchanged || !self.move_ends_shown(source_commit_id, destination, cx) {
            self.show_error(
                jayjay_i18n::repo::move_cancelled_the_changes_were_rewritten(),
                cx,
            );
            return;
        }
        let Some(request) =
            self.build_diff_edit_request(DiffEditDestination::MoveToWorkingCopy, String::new(), cx)
        else {
            self.show_toast(jayjay_i18n::repo::select_at_least_one_file_hunk(), cx);
            return;
        };
        let dest_label = DagDrag::label_for_change(destination);
        let into = destination.selection_revision().to_owned();
        let message = jayjay_i18n::repo::moved_lines_into(line_count.get(), &dest_label);
        let task = self.vm.update(cx, |vm, cx| {
            vm.move_diff_selection(
                request.rev,
                into,
                request.selections,
                request.ignore_whitespace,
                Some(request.restore_path),
                cx,
            )
        });
        self.notify_rewrite(task, move |_| message, cx);
        self.exit_diff_edit(cx);
    }

    fn diff_edit_ready_to_move(&mut self, cx: &mut Context<Self>) -> bool {
        if self.diff_edit.session.is_selecting_all() {
            self.show_toast(jayjay_i18n::repo::wait_for_select_all_to_finish(), cx);
            return false;
        }
        if !self.diff_edit_has_selection() {
            self.show_toast(jayjay_i18n::repo::select_at_least_one_file_hunk(), cx);
            return false;
        }
        true
    }

    fn build_diff_edit_request(
        &self,
        destination: DiffEditDestination,
        message: String,
        cx: &Context<Self>,
    ) -> Option<DiffEditApplyRequest> {
        let vm = self.vm.read(cx);
        let change = vm.selected_change_for_file_ops()?;
        if self.diff_edit.change_id.as_deref() != Some(change.change_id.id.as_str()) {
            return None;
        }
        let paths: Vec<String> = vm
            .files
            .as_ref()?
            .iter()
            .filter(|hunk| hunk_supports_diff_edit(hunk))
            .map(|hunk| hunk.path.clone())
            .collect();
        let selections = self.diff_edit.session.selections(&paths, destination);
        if selections.is_empty() {
            return None;
        }
        Some(DiffEditApplyRequest {
            rev: change.selection_revision().to_owned(),
            destination,
            selections,
            message,
            ignore_whitespace: vm.ignore_whitespace,
            restore_path: vm.selected_hunk()?.path.clone(),
        })
    }
}
