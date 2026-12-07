use gpui::Context;
use jayjay_core::{
    DiffEditDestination, DiffEditFileSelection, FetchResult, InsertPosition, JayResult, Repo,
    StackedPrResult, SubmitStackLayer, SyncToken, init_jj_git_repo,
};

use std::path::Path;
use std::sync::Arc;

use super::{RepoViewModel, Rewrite};
use crate::app::{config, fetch_times};

pub struct DiffEditApplyRequest {
    pub rev: String,
    pub destination: DiffEditDestination,
    pub selections: Vec<DiffEditFileSelection>,
    pub message: String,
    pub ignore_whitespace: bool,
    pub restore_path: String,
}

impl RepoViewModel {
    pub(crate) fn submit_stack(
        &mut self,
        provider: Arc<dyn crate::repo::StackedPrProvider>,
        layers: Vec<SubmitStackLayer>,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<StackedPrResult>> {
        self.repo_result_task(
            cx,
            move |repo| provider.submit(&repo, layers),
            |vm, _result, cx| vm.refresh(false, cx),
        )
    }

    pub fn describe_change(
        &mut self,
        rev: String,
        message: String,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<()>> {
        self.repo_write_task(
            cx,
            move |repo| repo.describe(&rev, &message),
            |vm, cx| vm.refresh(false, cx),
        )
    }

    /// `None` while another commit is in flight.
    pub fn commit_working_copy(
        &mut self,
        message: String,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Task<JayResult<()>>> {
        if self.committing {
            return None;
        }
        self.committing = true;
        let commit = self.repo_write_task(
            cx,
            move |repo| repo.jj_commit(&message),
            |vm, cx| vm.refresh_selecting_revision(None, cx),
        );
        Some(cx.spawn(async move |this, cx| {
            let result = commit.await;
            let _ = this.update(cx, |vm, cx| {
                vm.committing = false;
                cx.notify();
            });
            result
        }))
    }

    /// Split `paths` out of `rev` into a new change described by `message` (`jj split`; on @ this is also `jj commit FILESETS`); `parallel` makes the split parts siblings sharing `rev`'s parents instead of parent/child. The remainder keeps the rest under a fresh change id.
    pub(crate) fn split_files(
        &mut self,
        rev: String,
        paths: Vec<String>,
        message: String,
        parallel: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<()>> {
        self.repo_write_task(
            cx,
            move |repo| repo.split(&rev, &paths, &message, parallel),
            // The remainder is the new @; drop the old selection so the refresh lands on the working copy.
            |vm, cx| vm.refresh_selecting_revision(None, cx),
        )
    }

    pub(crate) fn new_change_on_top(
        &mut self,
        parent: String,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<()>> {
        self.repo_write_task(
            cx,
            move |repo| repo.new_change(&parent, ""),
            |vm, cx| vm.refresh_selecting_revision(None, cx),
        )
    }

    pub(crate) fn insert_change(
        &mut self,
        rev: String,
        position: InsertPosition,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<()>> {
        self.repo_write_task(
            cx,
            move |repo| repo.new_change_inserted(&rev, position, ""),
            |vm, cx| vm.refresh_selecting_revision(None, cx),
        )
    }

    pub(crate) fn abandon_change(
        &mut self,
        rev: String,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<Rewrite<()>>> {
        self.repo_rewrite_task(
            cx,
            move |repo| repo.abandon(&rev),
            |vm, _, cx| vm.refresh_selecting_revision(None, cx),
        )
    }

    /// `selection` is built from content retained at diff-display time (see `ComputedDiff`/`LoadedDiff`) — must not re-read the file here, since the working copy may have moved on.
    pub(crate) fn abandon_selected_diff_lines(
        &mut self,
        rev: String,
        selection: DiffEditFileSelection,
        ignore_whitespace: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<()>> {
        // The refresh below reloads the file list from scratch; without this, `select_change` would default back to index 0 instead of the file the user was just working in.
        let path = selection.path.clone();
        self.repo_write_task(
            cx,
            move |repo| {
                repo.apply_diff_selection(
                    &rev,
                    DiffEditDestination::RemoveFromSource,
                    &[selection],
                    "",
                    ignore_whitespace,
                )
            },
            move |vm, cx| {
                vm.pending_file_selection = Some(path);
                vm.refresh(false, cx);
            },
        )
    }

    pub(crate) fn apply_diff_edit(
        &mut self,
        request: DiffEditApplyRequest,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<()>> {
        let restore_path = request.restore_path;
        self.repo_write_task(
            cx,
            move |repo| {
                repo.apply_diff_selection(
                    &request.rev,
                    request.destination,
                    &request.selections,
                    &request.message,
                    request.ignore_whitespace,
                )
            },
            move |vm, cx| {
                vm.pending_file_selection = Some(restore_path);
                vm.refresh(false, cx);
            },
        )
    }

    pub(crate) fn move_diff_selection(
        &mut self,
        from: String,
        into: String,
        selections: Vec<DiffEditFileSelection>,
        ignore_whitespace: bool,
        restore_path: Option<String>,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<Rewrite<()>>> {
        self.repo_rewrite_task(
            cx,
            move |repo| repo.move_diff_selection(&from, &into, &selections, ignore_whitespace),
            move |vm, _, cx| {
                vm.pending_file_selection = restore_path;
                vm.refresh(false, cx);
            },
        )
    }

    pub fn create_bookmark(
        &mut self,
        name: String,
        rev: String,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<()>> {
        self.repo_write_task(
            cx,
            move |repo| repo.create_bookmark(&name, &rev),
            |vm, cx| vm.refresh(false, cx),
        )
    }

    pub(crate) fn bookmark_write(
        &mut self,
        write: impl FnOnce(Arc<Repo>) -> JayResult<()> + Send + 'static,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<()>> {
        self.repo_write_task(cx, write, |vm, cx| vm.refresh(false, cx))
    }

    pub(crate) fn delete_bookmark(
        &mut self,
        name: String,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<Rewrite<()>>> {
        self.repo_rewrite_task(
            cx,
            move |repo| repo.delete_bookmark(&name),
            |vm, _, cx| vm.refresh(false, cx),
        )
    }

    pub(crate) fn rename_bookmark(
        &mut self,
        old_name: String,
        new_name: String,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<()>> {
        self.repo_write_task(
            cx,
            move |repo| repo.rename_bookmark(&old_name, &new_name),
            |vm, cx| vm.refresh(false, cx),
        )
    }

    /// Move an existing bookmark onto an arbitrary revision (drag-and-drop target).
    pub fn move_bookmark(
        &mut self,
        name: String,
        to_rev: String,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<()>> {
        self.repo_write_task(
            cx,
            move |repo| repo.move_bookmark(&name, &to_rev),
            |vm, cx| vm.refresh(false, cx),
        )
    }

    pub(crate) fn remove_bookmark_from_rev(
        &mut self,
        name: String,
        rev: String,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<Rewrite<()>>> {
        self.repo_rewrite_task(
            cx,
            move |repo| repo.remove_bookmark_from_rev(&name, &rev),
            |vm, _, cx| vm.refresh(false, cx),
        )
    }

    pub(crate) fn create_tag(
        &mut self,
        name: String,
        rev: String,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<()>> {
        self.repo_write_task(
            cx,
            move |repo| repo.create_tag(&name, &rev),
            |vm, cx| vm.refresh(false, cx),
        )
    }

    pub(crate) fn delete_tag(
        &mut self,
        name: String,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<Rewrite<()>>> {
        self.repo_rewrite_task(
            cx,
            move |repo| repo.delete_tag(&name),
            |vm, _, cx| vm.refresh(false, cx),
        )
    }

    pub(crate) fn delete_tag_and_push(
        &mut self,
        name: String,
        sync: SyncToken,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<String>> {
        self.repo_result_task_without_indicator(
            cx,
            move |repo| repo.delete_tag_and_push(&name, &sync),
            |vm, _message, cx| vm.refresh(false, cx),
        )
    }

    pub(crate) fn push_tag(
        &mut self,
        name: String,
        sync: SyncToken,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<String>> {
        self.repo_result_task_without_indicator(
            cx,
            move |repo| repo.git_push_tag(&name, &sync),
            |vm, _message, cx| vm.refresh(false, cx),
        )
    }

    pub(crate) fn push_bookmark(
        &mut self,
        name: String,
        sync: SyncToken,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<String>> {
        self.repo_result_task_without_indicator(
            cx,
            move |repo| repo.git_push(&name, &sync),
            |vm, _message, cx| vm.refresh(false, cx),
        )
    }

    pub(crate) fn git_fetch(
        &mut self,
        sync: SyncToken,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<FetchResult>> {
        self.repo_result_task_without_indicator(
            cx,
            move |repo| repo.git_fetch(&sync),
            |vm, _result, cx| {
                let root = Path::new(vm.repo_root_path.as_ref());
                fetch_times::update(cx, |store| store.record(root));
                vm.refresh(false, cx);
            },
        )
    }

    /// Core throttles the check, so every window activation may call this.
    pub(crate) fn check_remote_updates(&mut self, cx: &mut Context<Self>) {
        if !config::current(cx).features.check_remote_updates {
            return;
        }
        let Some(repo) = self.repo.clone() else {
            return;
        };
        Self::background_update(
            cx,
            async move { repo.check_remote_updates(&repo.sync_token()) },
            |vm, updates, cx| {
                if let Ok(updates) = updates {
                    vm.remote_updates = updates;
                    cx.notify();
                }
            },
        );
    }

    pub(crate) fn upload_change(
        &mut self,
        rev: String,
        sync: SyncToken,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<String>> {
        self.repo_result_task_without_indicator(
            cx,
            move |repo| repo.upload(&rev, &sync),
            |vm, _message, cx| vm.refresh(false, cx),
        )
    }

    pub(crate) fn update_from_gerrit(
        &mut self,
        rev: String,
        sync: SyncToken,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<String>> {
        self.repo_result_task_without_indicator(
            cx,
            move |repo| repo.update_from_gerrit(&rev, &sync),
            |vm, _message, cx| vm.refresh(false, cx),
        )
    }

    pub(crate) fn git_pull_bookmark(
        &mut self,
        name: String,
        sync: SyncToken,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<FetchResult>> {
        self.repo_result_task_without_indicator(
            cx,
            move |repo| repo.git_pull_bookmark(&name, &sync),
            |vm, _result, cx| vm.refresh(false, cx),
        )
    }

    pub(crate) fn forget_stale_bookmarks(
        &mut self,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<Rewrite<u32>>> {
        self.repo_rewrite_task(
            cx,
            move |repo| repo.forget_stale_bookmarks(),
            |vm, _count, cx| vm.refresh(false, cx),
        )
    }

    /// `expected_root` lets core refuse a stale row whose name now belongs to a workspace at another path.
    pub(crate) fn workspace_forget(
        &mut self,
        name: String,
        expected_root: Option<String>,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<()>> {
        self.repo_write_task(
            cx,
            move |repo| repo.workspace_forget(&name, expected_root.as_deref()),
            |vm, cx| vm.refresh(false, cx),
        )
    }

    /// Resolves to core's warning when the workspace was forgotten but its directory survived.
    pub(crate) fn workspace_forget_and_delete(
        &mut self,
        name: String,
        path: String,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<Option<String>>> {
        self.repo_result_task(
            cx,
            move |repo| repo.workspace_forget_and_delete(&name, &path),
            |vm, _, cx| vm.refresh(false, cx),
        )
    }

    pub(crate) fn update_stale_workspace(
        &mut self,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<()>> {
        self.repo_write_task(
            cx,
            |repo| repo.update_stale_workspace(),
            |vm, cx| vm.refresh(false, cx),
        )
    }

    pub(crate) fn workspace_add(
        &mut self,
        dest: String,
        name: String,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<String>> {
        self.repo_result_task(
            cx,
            move |repo| repo.workspace_add(&dest, &name, ""),
            |vm, _output, cx| vm.refresh(false, cx),
        )
    }

    pub fn initialize_repo(&mut self, cx: &mut Context<Self>) -> gpui::Task<JayResult<()>> {
        let path = std::path::PathBuf::from(self.repo_path.as_ref());
        self.clear_error();
        self.begin_refreshing(cx);

        Self::core_result_task(
            cx,
            {
                let path = path.clone();
                async move { init_jj_git_repo(&path) }
            },
            move |vm, result, cx| match result {
                Ok(()) => {
                    // Open off the main thread; the window arms its FS watcher once the repo lands.
                    *vm = RepoViewModel::opening(path);
                    vm.open_async(cx);
                    cx.notify();
                    Ok(())
                }
                Err(error) => {
                    log::warn!("jj git init failed: {error}");
                    vm.finish_repo_task(cx);
                    vm.present_error(&error);
                    cx.notify();
                    Err(error)
                }
            },
        )
    }
}
