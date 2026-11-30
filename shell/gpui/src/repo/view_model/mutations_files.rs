//! Batch file mutations dispatched from the file-column context menu: restore to parent, delete from disk, ignore & untrack.

use gpui::Context;
use jayjay_core::JayResult;

use super::{RepoViewModel, Rewrite};

impl RepoViewModel {
    /// Discard `paths` in `rev` back to a parent's content: `from` picks which parent on a merge (`jj restore --from`), `None` uses the auto-merged parent tree.
    pub(crate) fn restore_files(
        &mut self,
        rev: String,
        from: Option<String>,
        paths: Vec<String>,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<Rewrite<()>>> {
        self.repo_rewrite_task(
            cx,
            move |repo| repo.restore_files(&rev, from.as_deref(), &paths),
            |vm, _, cx| vm.refresh(false, cx),
        )
    }

    pub(crate) fn restore_version(
        &mut self,
        rev: String,
        version: String,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<()>> {
        self.repo_write_task(
            cx,
            move |repo| repo.restore_version(&rev, &version),
            |vm, cx| vm.refresh(false, cx),
        )
    }

    /// Delete working-copy files from disk; jj picks the deletions up on the snapshot the refresh triggers.
    pub(crate) fn delete_files(
        &mut self,
        paths: Vec<String>,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<Rewrite<()>>> {
        self.repo_rewrite_task(
            cx,
            move |repo| repo.delete_files(&paths),
            |vm, _, cx| vm.refresh(false, cx),
        )
    }

    /// Append `paths` to `.gitignore` and `jj file untrack` them.
    pub(crate) fn ignore_and_untrack(
        &mut self,
        paths: Vec<String>,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<()>> {
        self.repo_write_task(
            cx,
            move |repo| repo.ignore_and_untrack(&paths),
            |vm, cx| vm.refresh(false, cx),
        )
    }

    pub(crate) fn move_files_to_working_copy(
        &mut self,
        rev: String,
        paths: Vec<String>,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<()>> {
        self.repo_write_task(
            cx,
            move |repo| repo.move_to_working_copy(&rev, &paths),
            |vm, cx| vm.refresh_selecting_revision(None, cx),
        )
    }

    pub(crate) fn move_files(
        &mut self,
        from: String,
        into: String,
        paths: Vec<String>,
        cx: &mut Context<Self>,
    ) -> gpui::Task<JayResult<Rewrite<()>>> {
        self.repo_rewrite_task(
            cx,
            move |repo| repo.move_files(&from, &into, &paths),
            |vm, _, cx| vm.refresh(false, cx),
        )
    }
}
