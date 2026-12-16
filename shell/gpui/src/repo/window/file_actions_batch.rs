use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gpui::{App, Context, Pixels, Point};
use jayjay_core::{ChangeInfo, DiffHunk};
use jayjay_review::{ReviewFileRollup, ReviewFileSnapshot};

use super::RepoWindow;
use super::dag_drag::{DagDrag, MoveFilesPayload};
use super::file_actions::SelectedFilesRequest;
use super::move_picker::MovePickerSource;
use crate::diff::file_status;
use crate::repo::window::context_menu::{ContextAction, ContextMenuItem};
use crate::ui::icons::glyph;

pub enum FileBatchAction {
    /// Each file carries its path, identity, and optional reconciled snapshot; an empty identity can be unmarked but never marked (SwiftUI skips those on mark).
    SetReviewed {
        change_id: String,
        reviewed: bool,
        files: Vec<(String, String, Option<ReviewFileSnapshot>)>,
    },
    Split(Arc<SelectedFilesRequest>),
    Commit(Arc<SelectedFilesRequest>),
    MoveToWorkingCopy(Arc<SelectedFilesRequest>),
    MoveIntoChange(Arc<MoveFilesPayload>),
    /// `rev` is always the selected change (the restore target); `from` names one parent of a merge as the content source and must never be passed as the rev, or the parent itself gets rewritten.
    Restore {
        rev: String,
        from: Option<String>,
        paths: Vec<String>,
    },
    Delete {
        paths: Vec<String>,
    },
    IgnoreAndUntrack {
        paths: Vec<String>,
    },
}

impl RepoWindow {
    /// Batch section of the file context menu, gated per action like SwiftUI's; compare mode gets none because an interdiff's files are not the change's files.
    pub(super) fn batch_file_menu_items(&self, paths: &[String], cx: &App) -> Vec<ContextMenuItem> {
        let vm = self.vm.read(cx);
        let Some(change) = vm.selected_change_for_file_ops() else {
            return Vec::new();
        };
        if paths.is_empty() {
            return Vec::new();
        }
        let hunks = hunks_for_paths(vm.files.as_deref().map(Vec::as_slice), paths);
        if hunks.iter().any(|hunk| file_status::is_submodule(hunk)) {
            return Vec::new();
        }
        let changed_paths: Vec<String> = paths
            .iter()
            .flat_map(|path| match hunks.iter().find(|hunk| &hunk.path == path) {
                Some(hunk) => hunk.changed_paths().map(str::to_owned).collect(),
                None => vec![path.clone()],
            })
            .collect();
        let mut items = Vec::new();
        if self.shows_review_marks(cx)
            && hunks.len() == paths.len()
            && hunks.iter().all(|hunk| !hunk.review_identity.is_empty())
        {
            items.push(self.review_toggle_item(paths, change, &hunks, vm));
        }
        if !change.is_immutable {
            let request = Arc::new(SelectedFilesRequest {
                rev: change.selection_revision().to_owned(),
                paths: changed_paths.clone(),
            });
            items.push(ContextMenuItem::new(
                jayjay_i18n::menu::split_files(paths.len()),
                glyph::GIT_BRANCH,
                batch(FileBatchAction::Split(request.clone())),
            ));
            if change.is_working_copy {
                items.push(ContextMenuItem::new(
                    jayjay_i18n::menu::commit_files(paths.len()),
                    glyph::CHECK,
                    batch(FileBatchAction::Commit(request)),
                ));
            } else {
                items.push(ContextMenuItem::new(
                    jayjay_i18n::menu::move_files_to_working_copy(paths.len()),
                    glyph::ARROW_DOWN,
                    batch(FileBatchAction::MoveToWorkingCopy(request)),
                ));
            }
            items.push(ContextMenuItem::new(
                jayjay_i18n::menu::move_files_into_change(paths.len()),
                glyph::ARROW_CIRCLE_RIGHT,
                batch(FileBatchAction::MoveIntoChange(Arc::new(
                    MoveFilesPayload {
                        source_commit_id: change.commit_id.id.clone(),
                        source_rev: change.selection_revision().to_owned(),
                        paths: changed_paths.clone(),
                        file_count: paths.len(),
                        single_name: (paths.len() == 1)
                            .then(|| MoveFilesPayload::basename(&paths[0])),
                    },
                ))),
            ));
        }
        // Restore rewrites the selected change, so immutable changes must not offer it (same gate as the change menu's Abandon); the remaining actions touch only the disk, .gitignore/@, or the review layer.
        if !change.is_immutable {
            items.extend(restore_items(change, paths, &changed_paths));
        }
        if change.is_working_copy {
            items.push(ContextMenuItem::new(
                jayjay_i18n::menu::delete_files_from_disk(paths.len()),
                glyph::X_CIRCLE,
                batch(FileBatchAction::Delete {
                    paths: paths.to_vec(),
                }),
            ));
        }
        items.push(ContextMenuItem::new(
            jayjay_i18n::menu::ignore_untrack_files(paths.len()),
            glyph::EYE_OFF,
            batch(FileBatchAction::IgnoreAndUntrack {
                paths: paths.to_vec(),
            }),
        ));
        items
    }

    pub(crate) fn open_folder_context_menu(
        &mut self,
        folder: &str,
        anchor: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let items = self.build_folder_context_menu(folder, cx);
        self.open_context_menu(anchor, items, cx);
    }

    /// A folder's menu marks the listed files under it together.
    pub fn build_folder_context_menu(&self, folder: &str, cx: &App) -> Vec<ContextMenuItem> {
        let (show_review, change_id) = self.review_file_context(cx);
        let vm = self.vm.read(cx);
        let Some(change) = vm
            .selected_change_for_file_ops()
            .filter(|_| show_review && self.shows_review_marks(cx))
        else {
            return Vec::new();
        };
        let files = vm.files.as_deref().map(Vec::as_slice).unwrap_or_default();
        let prefix = format!("{folder}/");
        let hunks: Vec<&DiffHunk> = self
            .visible_indices(files, change_id.as_deref(), show_review, cx)
            .into_iter()
            .map(|ix| &files[ix])
            .filter(|hunk| hunk.path.starts_with(&prefix) && !hunk.review_identity.is_empty())
            .collect();
        if hunks.is_empty() {
            return Vec::new();
        }
        let paths: Vec<String> = hunks.iter().map(|hunk| hunk.path.clone()).collect();
        vec![self.review_toggle_item(&paths, change, &hunks, vm)]
    }

    /// SwiftUI parity: the toggle marks every selected file reviewed unless all of them already are, in which case it unmarks them all.
    fn review_toggle_item(
        &self,
        paths: &[String],
        change: &ChangeInfo,
        hunks: &[&DiffHunk],
        vm: &crate::repo::view_model::RepoViewModel,
    ) -> ContextMenuItem {
        let (all_reviewed, action) = self.set_reviewed_action(paths, change, hunks, vm);
        let label = if all_reviewed {
            jayjay_i18n::menu::mark_files_unreviewed(paths.len())
        } else {
            jayjay_i18n::menu::mark_files_reviewed(paths.len())
        };
        ContextMenuItem::new(
            label,
            if all_reviewed {
                glyph::EYE_OFF
            } else {
                glyph::EYE
            },
            batch(action),
        )
    }

    fn set_reviewed_action(
        &self,
        paths: &[String],
        change: &ChangeInfo,
        hunks: &[&DiffHunk],
        vm: &crate::repo::view_model::RepoViewModel,
    ) -> (bool, FileBatchAction) {
        let change_id = change.change_id.id.clone();
        let by_path: HashMap<_, _> = hunks.iter().map(|hunk| (&hunk.path, *hunk)).collect();
        let files = paths
            .iter()
            .map(|path| {
                let hunk = by_path.get(path);
                (
                    path.clone(),
                    hunk.map(|hunk| hunk.review_identity.clone())
                        .unwrap_or_default(),
                    hunk.and_then(|hunk| super::review::review_snapshot_for_hunk(vm, hunk)),
                )
            })
            .collect();
        let rollups = self.review_rollups_with_vm(&change_id, hunks.iter().copied(), vm);
        let all_reviewed = paths
            .iter()
            .all(|path| rollups.get(path) == Some(&ReviewFileRollup::Reviewed));
        (
            all_reviewed,
            FileBatchAction::SetReviewed {
                change_id,
                reviewed: !all_reviewed,
                files,
            },
        )
    }

    /// Space in the file column: a multi-selection toggles every selected row together; otherwise the single selected file.
    pub fn toggle_reviewed_for_selected_files(&mut self, cx: &mut Context<Self>) {
        let paths = self.multi_selected_file_paths(cx);
        if paths.len() < 2 {
            self.toggle_reviewed_for_selected_file(cx);
            return;
        }
        let action = {
            let vm = self.vm.read(cx);
            let Some(change) = vm.selected_change_for_file_ops() else {
                return;
            };
            if !self.shows_review_marks(cx) {
                return;
            }
            let hunks = hunks_for_paths(vm.files.as_deref().map(Vec::as_slice), &paths);
            if hunks.iter().any(|hunk| file_status::is_submodule(hunk)) {
                return;
            }
            if hunks.iter().all(|hunk| hunk.review_identity.is_empty()) {
                return;
            }
            self.set_reviewed_action(&paths, change, &hunks, vm).1
        };
        let start = self.review_advance_start(cx);
        self.run_file_batch_action(Arc::new(action), cx);
        self.advance_past_reviewed(start, &paths, cx);
    }

    pub(crate) fn run_file_batch_action(
        &mut self,
        action: Arc<FileBatchAction>,
        cx: &mut Context<Self>,
    ) {
        match action.as_ref() {
            FileBatchAction::SetReviewed {
                change_id,
                reviewed,
                files,
            } => {
                let files = files.iter().map(|(path, identity, snapshot)| {
                    (path.as_str(), identity.as_str(), snapshot.as_ref())
                });
                self.review_store.borrow_mut().set_files_reviewed(
                    change_id,
                    files.clone(),
                    *reviewed,
                );
                for (path, ..) in files {
                    self.diff.stack.collapsed.set(path, *reviewed);
                }
                cx.notify();
            }
            FileBatchAction::Split(request) => self.open_split_files_modal(request.clone(), cx),
            FileBatchAction::Commit(request) => self.commit_selected_files(request.clone(), cx),
            FileBatchAction::MoveToWorkingCopy(request) => self
                .vm
                .update(cx, |vm, cx| {
                    vm.move_files_to_working_copy(request.rev.clone(), request.paths.clone(), cx)
                })
                .detach(),
            FileBatchAction::MoveIntoChange(payload) => {
                self.open_move_picker(MovePickerSource::Files(payload.clone()), cx)
            }
            // No review-store cleanup after restore: marks and notes key on content identity, so a restored file's stale mark can never match again (SwiftUI likewise does nothing).
            FileBatchAction::Restore { rev, from, paths } => {
                let message = jayjay_i18n::repo::restored_files(paths.len());
                let task = self.vm.update(cx, |vm, cx| {
                    vm.restore_files(rev.clone(), from.clone(), paths.clone(), cx)
                });
                self.notify_rewrite(task, move |_| message, cx);
            }
            FileBatchAction::Delete { paths } => {
                let message = jayjay_i18n::repo::deleted_files(paths.len());
                let task = self
                    .vm
                    .update(cx, |vm, cx| vm.delete_files(paths.clone(), cx));
                self.notify_rewrite(task, move |_| message, cx);
            }
            FileBatchAction::IgnoreAndUntrack { paths } => self
                .vm
                .update(cx, |vm, cx| vm.ignore_and_untrack(paths.clone(), cx))
                .detach(),
        }
    }

    pub(crate) fn move_files_into_change(
        &mut self,
        payload: &MoveFilesPayload,
        destination: &ChangeInfo,
        cx: &mut Context<Self>,
    ) {
        if !self.move_ends_shown(&payload.source_commit_id, destination, cx) {
            self.show_error(
                jayjay_i18n::repo::move_cancelled_the_changes_were_rewritten(),
                cx,
            );
            return;
        }
        let dest_label = DagDrag::label_for_change(destination);
        let message = match payload.single_name.as_deref() {
            Some(name) => jayjay_i18n::repo::moved_file_into(name, &dest_label),
            None => jayjay_i18n::repo::moved_files_into(payload.file_count, &dest_label),
        };
        let into = destination.selection_revision().to_owned();
        let task = self.vm.update(cx, |vm, cx| {
            vm.move_files(payload.source_rev.clone(), into, payload.paths.clone(), cx)
        });
        self.notify_rewrite(task, move |_| message, cx);
    }

    /// A move acts on what was rendered, so a source or destination rewritten since must cancel it.
    pub(crate) fn move_ends_shown(
        &self,
        source_commit_id: &str,
        destination: &ChangeInfo,
        cx: &App,
    ) -> bool {
        let changes = &self.vm.read(cx).graph.changes;
        [source_commit_id, destination.commit_id.id.as_str()]
            .into_iter()
            .all(|id| changes.iter().any(|change| change.commit_id.id == id))
    }
}

/// A merge change cannot restore from the ambiguous auto-merged parents; SwiftUI's parent submenu is flattened into one item per parent, with the parent as the restore SOURCE and the selected change staying the rewrite target (SwiftUI passes the parent as the rev, which wrongly rewrites the parent — a bug we deliberately do not mirror).
/// `paths` are the selected cards for the label; `changed_paths` adds each rename's source so the restore undoes the whole move.
fn restore_items(
    change: &ChangeInfo,
    paths: &[String],
    changed_paths: &[String],
) -> Vec<ContextMenuItem> {
    let rev = change.selection_revision().to_owned();
    if change.parents.len() > 1 {
        return change
            .parents
            .iter()
            .enumerate()
            .map(|(ix, parent)| {
                let short: String = parent.chars().take(8).collect();
                ContextMenuItem::new(
                    jayjay_i18n::menu::restore_files_to_numbered_parent(
                        paths.len(),
                        &(ix + 1).to_string(),
                        &short,
                    ),
                    glyph::HISTORY,
                    batch(FileBatchAction::Restore {
                        rev: rev.clone(),
                        from: Some(parent.clone()),
                        paths: changed_paths.to_vec(),
                    }),
                )
            })
            .collect();
    }
    vec![ContextMenuItem::new(
        jayjay_i18n::menu::restore_files_to_parent(paths.len()),
        glyph::HISTORY,
        batch(FileBatchAction::Restore {
            rev,
            from: None,
            paths: changed_paths.to_vec(),
        }),
    )]
}

pub(crate) fn hunks_for_paths<'a>(
    files: Option<&'a [DiffHunk]>,
    paths: &[String],
) -> Vec<&'a DiffHunk> {
    let path_set: HashSet<&str> = paths.iter().map(String::as_str).collect();
    files
        .unwrap_or_default()
        .iter()
        .filter(|hunk| path_set.contains(hunk.path.as_str()))
        .collect()
}

pub(super) fn batch(action: FileBatchAction) -> ContextAction {
    ContextAction::FileBatch(Arc::new(action))
}
