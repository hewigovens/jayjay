use std::path::Path;
use std::sync::Arc;
#[cfg(test)]
use std::sync::Mutex;

use futures::StreamExt as _;
use jj_lib::commit::Commit;
use jj_lib::config::ConfigGetResultExt as _;
use jj_lib::fileset::{self, FilesetDiagnostics, FilesetParseContext};
use jj_lib::matchers::{EverythingMatcher, FilesMatcher, Matcher, NothingMatcher};
use jj_lib::merged_tree::MergedTree;
use jj_lib::merged_tree_builder::MergedTreeBuilder;
use jj_lib::object_id::ObjectId as _;
use jj_lib::op_store::OpStoreError;
use jj_lib::repo::{ReadonlyRepo, Repo as _};
use jj_lib::repo_path::RepoPathBuf;
use jj_lib::settings::{HumanByteSize, UserSettings};
use jj_lib::transaction::Transaction;
use jj_lib::working_copy::{SnapshotOptions, SnapshotStats};
use jj_lib::workspace::{LockedWorkspace, WorkingCopyFreshness, Workspace};

use super::Repo;
use super::support::{block_on, block_on_result, load_workspace_internal};
use super::working_copy_ignore::{WorkingCopyIgnoreMatcher, base_git_ignores};
use crate::types::*;

const WORKING_COPY_REFRESH_STACK_SIZE: usize = 8 * 1024 * 1024;

#[cfg(test)]
thread_local! {
    static BEFORE_PUBLISH: std::cell::Cell<Option<fn(&Path)>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
type LockHook = Box<dyn Fn(&std::path::Path) + Send + Sync>;
#[cfg(test)]
static BEFORE_WORKING_COPY_LOCK: Mutex<Option<LockHook>> = Mutex::new(None);

pub(super) struct WorkingCopySnapshot {
    pub(super) operation_id: Option<String>,
    pub(super) stats: SnapshotStats,
}

impl Repo {
    pub(crate) fn working_copy_commit(&self, repo: &ReadonlyRepo) -> JayResult<Commit> {
        let commit_id = repo
            .view()
            .get_wc_commit_id(self.workspace_name.as_ref())
            .ok_or_else(|| JayError::internal("workspace has no working-copy commit"))?;
        repo.store()
            .get_commit(commit_id)
            .map_err(|error| JayError::internal(format!("load working-copy commit: {error}")))
    }

    pub(crate) fn is_working_copy_commit(&self, repo: &ReadonlyRepo, commit: &Commit) -> bool {
        repo.view()
            .get_wc_commit_id(self.workspace_name.as_ref())
            .is_some_and(|id| id == commit.id())
    }

    pub(super) fn commit_transaction(&self, tx: Transaction, description: &str) -> JayResult<()> {
        self.commit_transaction_with_retry(tx, description, |_| Ok(None))
    }

    /// Rebuild once under the working-copy lock if another process advanced the workspace. Return None to refuse the write.
    pub(super) fn commit_transaction_with_retry(
        &self,
        tx: Transaction,
        description: &str,
        retry: impl FnOnce(&Arc<ReadonlyRepo>) -> JayResult<Option<Transaction>>,
    ) -> JayResult<()> {
        self.debug_assert_write_guarded();
        #[cfg(test)]
        if let Some(hook) = BEFORE_PUBLISH.take() {
            hook(&self.path);
        }
        let _git_lock = self.lock_git_import_export(tx.repo().store())?;
        let operation_id = self.publish_transaction(tx, description, retry)?;
        crate::operation_receipt::record(operation_id);
        Ok(())
    }

    /// The caller holds the Git import/export lock through publication and checkout.
    pub(super) fn publish_transaction(
        &self,
        tx: Transaction,
        description: &str,
        retry: impl FnOnce(&Arc<ReadonlyRepo>) -> JayResult<Option<Transaction>>,
    ) -> JayResult<String> {
        let context = "sync working copy after transaction";
        let mut workspace = load_workspace_internal(&self.path, context)?;
        let repo_loader = workspace.repo_loader().clone();
        // Hold the working-copy lock across publication and checkout so a snapshot cannot restore the pre-mutation files.
        let mut locked_ws = block_on_result(context, workspace.start_working_copy_mutation())?;
        let fresh = self.ensure_working_copy_fresh(&mut locked_ws, tx.base_repo().clone())?;
        // Publishing a transaction based on the pre-snapshot operation would fork the operation log.
        let mut tx = if fresh.op_id() == tx.base_repo().op_id() {
            tx
        } else {
            self.set_repo(fresh.clone());
            retry(&fresh)?
                .ok_or_else(|| JayError::refused(jayjay_i18n::repo::working_copy_changed_retry()))?
        };
        let old_commit = self.working_copy_commit(&fresh)?;
        self.keep_working_copy_mutable(&mut tx)?;
        self.sync_colocated_git(&mut tx)?;
        tx.set_workspace_name(&self.workspace_name);
        let new_repo = block_on_result("commit tx", tx.commit(description))?;
        let operation_id = new_repo.op_id().hex();
        self.set_repo(new_repo);
        let repo = block_on_result(
            context,
            repo_loader.load_at_head(Some(&self.workspace_name)),
        )?;
        let commit = self.working_copy_commit(&repo)?;
        if commit.id() != old_commit.id() {
            block_on_result(context, locked_ws.locked_wc().check_out(&commit))?;
        }
        block_on_result(context, locked_ws.finish(repo.op_id().clone()))?;
        self.set_repo(repo);
        Ok(operation_id)
    }

    /// The CLI's finalization step: when a mutation leaves `@` immutable (tracking a protected bookmark onto it, restoring an old view), start a fresh change on top so the next snapshot cannot rewrite the protected commit.
    fn keep_working_copy_mutable(&self, tx: &mut Transaction) -> JayResult<()> {
        let Some(wc_commit_id) = tx
            .repo()
            .view()
            .get_wc_commit_id(self.workspace_name.as_ref())
            .cloned()
        else {
            return Ok(());
        };
        let wc_commit = tx
            .repo()
            .store()
            .get_commit(&wc_commit_id)
            .map_err(|error| JayError::internal(format!("load working-copy commit: {error}")))?;
        if !self.is_commit_immutable_in(tx, &wc_commit)? {
            return Ok(());
        }
        let new_commit = block_on_result(
            "start a mutable working copy",
            tx.repo_mut()
                .new_commit(vec![wc_commit_id], wc_commit.tree())
                .write(),
        )?;
        tx.repo_mut()
            .set_wc_commit(self.workspace_name.clone(), new_commit.id().clone())
            .map_err(|error| JayError::internal(format!("move working copy: {error}")))?;
        Ok(())
    }

    /// The head operation after a snapshot; a remote poll compares it to skip reloads when nothing changed.
    pub fn snapshot_operation(&self) -> JayResult<String> {
        match self.refresh_working_copy() {
            Err(JayError::WorkingCopyStale) => self.reload()?,
            result => result?,
        }
        Ok(self.get_repo().op_id().hex())
    }

    pub fn refresh_working_copy(&self) -> JayResult<()> {
        self.snapshot_working_copy(None).map(drop)
    }

    /// Records disk edits as an app `action` operation, or as a plain snapshot when `None`.
    pub(super) fn snapshot_working_copy(
        &self,
        action: Option<&str>,
    ) -> JayResult<WorkingCopySnapshot> {
        let _write = self.write_guard()?;
        let started = std::time::Instant::now();
        // Swift cooperative executor threads have small stacks; jj descendant rebases can need substantially more while polling tree merges.
        std::thread::scope(|scope| {
            let worker = std::thread::Builder::new()
                .name("jayjay-wc-refresh".to_owned())
                .stack_size(WORKING_COPY_REFRESH_STACK_SIZE)
                .spawn_scoped(scope, || self.refresh_working_copy_inner(action))
                .map_err(|error| JayError::Internal {
                    message: format!("start working-copy refresh: {error}"),
                })?;
            match worker.join() {
                Ok(result) => result,
                Err(payload) => std::panic::resume_unwind(payload),
            }
        })
        .inspect(|_| {
            log::debug!(
                "working-copy snapshot in {}ms",
                started.elapsed().as_millis()
            )
        })
    }

    fn refresh_working_copy_inner(&self, action: Option<&str>) -> JayResult<WorkingCopySnapshot> {
        let mut workspace = load_workspace_internal(&self.path, "load workspace for snapshot")?;
        #[cfg(test)]
        if let Some(hook) = BEFORE_WORKING_COPY_LOCK.lock().unwrap().as_ref() {
            hook(&self.path);
        }
        let _git_lock = self.lock_git_import_export(workspace.repo_loader().store())?;
        self.import_git_head(&mut workspace)?;
        let (locked_ws, repo) =
            self.lock_fresh_working_copy(&mut workspace, "snapshot working copy")?;
        let snapshot = self.snapshot_locked_working_copy(locked_ws, repo, action)?;
        self.import_git_refs()?;
        Ok(snapshot)
    }

    /// Locks before loading the head: a snapshot that lands while we wait would otherwise be rewritten from a stale head, forking `@`.
    pub(super) fn lock_fresh_working_copy<'w>(
        &self,
        workspace: &'w mut Workspace,
        context: &str,
    ) -> JayResult<(LockedWorkspace<'w>, Arc<ReadonlyRepo>)> {
        let repo_loader = workspace.repo_loader().clone();
        let mut locked_ws = block_on_result(context, workspace.start_working_copy_mutation())?;
        let head = block_on_result(
            context,
            repo_loader.load_at_head(Some(&self.workspace_name)),
        )?;
        let repo = self.ensure_working_copy_fresh(&mut locked_ws, head)?;
        Ok((locked_ws, repo))
    }

    /// jj's staleness check: a working copy whose change another operation rewrote still holds the old files, and snapshotting them would revert that rewrite.
    fn ensure_working_copy_fresh(
        &self,
        locked_ws: &mut LockedWorkspace<'_>,
        repo: Arc<ReadonlyRepo>,
    ) -> JayResult<Arc<ReadonlyRepo>> {
        let wc_commit = self.working_copy_commit(&repo)?;
        let freshness = block_on(WorkingCopyFreshness::check_stale(
            locked_ws.locked_wc(),
            &wc_commit,
            &repo,
        ));
        match freshness {
            Ok(WorkingCopyFreshness::Fresh) => Ok(repo),
            Ok(WorkingCopyFreshness::Updated(operation)) => block_on_result(
                "load the working copy's operation",
                repo.reload_at(&operation),
            ),
            Ok(WorkingCopyFreshness::WorkingCopyStale | WorkingCopyFreshness::SiblingOperation)
            | Err(OpStoreError::ObjectNotFound { .. }) => Err(JayError::WorkingCopyStale),
            Err(error) => Err(JayError::internal(format!(
                "check working-copy freshness: {error}"
            ))),
        }
    }

    fn snapshot_locked_working_copy(
        &self,
        mut locked_ws: LockedWorkspace<'_>,
        repo: Arc<ReadonlyRepo>,
        action: Option<&str>,
    ) -> JayResult<WorkingCopySnapshot> {
        let before = repo.op_id().clone();
        let (repo, stats) = self.record_working_copy(&mut locked_ws, repo, action)?;
        let operation_id = (repo.op_id() != &before).then(|| repo.op_id().hex());
        block_on_result(
            "finish working-copy snapshot",
            locked_ws.finish(repo.op_id().clone()),
        )?;
        self.set_repo(repo);
        Ok(WorkingCopySnapshot {
            operation_id,
            stats,
        })
    }

    pub(super) fn record_working_copy(
        &self,
        locked_ws: &mut LockedWorkspace<'_>,
        repo: Arc<ReadonlyRepo>,
        action: Option<&str>,
    ) -> JayResult<(Arc<ReadonlyRepo>, SnapshotStats)> {
        let wc_commit = self.working_copy_commit(&repo)?;
        let (new_tree, stats) = self.snapshot_tree(&repo, locked_ws, "snapshot working copy")?;
        if new_tree.tree_ids_and_labels() == wc_commit.tree().tree_ids_and_labels() {
            return Ok((repo, stats));
        }
        self.sync_colocated_index(&repo, &wc_commit.tree(), &new_tree)?;
        let mut tx = repo.start_transaction();
        tx.set_is_snapshot(action.is_none());
        tx.set_workspace_name(&self.workspace_name);
        // An immutable `@` (a bookmark it carries became protected) keeps its tree; the edits become a new change on top, as the CLI snapshots them.
        if self.is_commit_immutable_in(&tx, &wc_commit)? {
            let new_commit = block_on_result(
                "snapshot onto a new change",
                tx.repo_mut()
                    .new_commit(vec![wc_commit.id().clone()], new_tree)
                    .write(),
            )?;
            tx.repo_mut()
                .set_wc_commit(self.workspace_name.clone(), new_commit.id().clone())
                .map_err(|error| JayError::internal(format!("move working copy: {error}")))?;
            self.sync_colocated_git(&mut tx)?;
        } else {
            self.rewrite_commit_tree(
                tx.repo_mut(),
                &wc_commit,
                new_tree,
                "rewrite working-copy commit",
            )?;
        }
        let rebase = tx.repo_mut().rebase_descendants();
        block_on_result("rebase descendants after snapshot", rebase)?;
        let repo = block_on_result(
            "commit snapshot operation",
            tx.commit(action.unwrap_or("snapshot working copy")),
        )?;
        Ok((repo, stats))
    }

    fn snapshot_tree(
        &self,
        repo: &Arc<ReadonlyRepo>,
        locked_ws: &mut LockedWorkspace<'_>,
        context: &str,
    ) -> JayResult<(MergedTree, SnapshotStats)> {
        let start_tracking_matcher = self.auto_track_matcher(repo)?;
        let options = SnapshotOptions {
            base_ignores: base_git_ignores(repo, &self.path)?,
            progress: None,
            start_tracking_matcher: &*start_tracking_matcher,
            force_tracking_matcher: &NothingMatcher,
            max_new_file_size: max_new_file_size(repo.settings())?,
        };
        block_on_result(context, locked_ws.locked_wc().snapshot(&options))
    }

    /// jj-lib has no default for `snapshot.auto-track`; the CLI's `all()` comes from jj-cli's config.
    fn auto_track_matcher(&self, repo: &ReadonlyRepo) -> JayResult<Box<dyn Matcher>> {
        let settings = repo.settings();
        let invalid = |error: &dyn std::fmt::Display| {
            JayError::internal(format!("Invalid snapshot.auto-track: {error}"))
        };
        let Some(pattern) = settings
            .get_string("snapshot.auto-track")
            .optional()
            .map_err(|error| invalid(&error))?
        else {
            return Ok(Box::new(EverythingMatcher));
        };
        let context = FilesetParseContext {
            aliases_map: &self.fileset_aliases_map(settings)?,
            path_converter: &self.path_converter(),
        };
        let expression = fileset::parse(&mut FilesetDiagnostics::new(), &pattern, &context)
            .map_err(|error| invalid(&error))?;
        Ok(expression.to_matcher())
    }

    /// `jj file untrack`: drop `paths` from the working-copy change and its on-disk state, leaving the files in place; a path that is not ignored would only be tracked again by the next snapshot, so it is refused.
    pub(crate) fn untrack_paths(&self, paths: &[RepoPathBuf]) -> JayResult<()> {
        self.debug_assert_write_guarded();
        let context = "untrack paths";
        let mut workspace = load_workspace_internal(&self.path, context)?;
        let _git_lock = self.lock_git_import_export(workspace.repo_loader().store())?;
        let (mut locked_ws, repo) = self.lock_fresh_working_copy(&mut workspace, context)?;
        let wc_commit = self.working_copy_commit(&repo)?;
        self.ensure_commit_mutable(&repo, &wc_commit, "@")?;
        let wc_tree = wc_commit.tree();
        let matcher = FilesMatcher::new(paths.iter().map(|path| path.as_ref()));
        let mut builder = MergedTreeBuilder::new(wc_tree.clone());
        for (path, _) in block_on(wc_tree.entries_matching(&matcher).collect::<Vec<_>>()) {
            builder.set_or_remove(path, None);
        }
        let new_tree = block_on_result(context, builder.write_tree())?;
        let mut tx = repo.start_transaction();
        let new_commit = block_on_result(context, async {
            tx.repo_mut()
                .rewrite_commit(&wc_commit)
                .await
                .set_tree(new_tree)
                .write()
                .await
        })?;
        block_on_result(context, locked_ws.locked_wc().reset(&new_commit))?;
        // A path the ignore rules do not actually cover comes straight back in this snapshot and is reported below.
        let (snapshot_tree, _) = self.snapshot_tree(&repo, &mut locked_ws, context)?;
        if snapshot_tree.tree_ids() != new_commit.tree_ids() {
            if let Some((path, _)) = block_on(snapshot_tree.entries_matching(&matcher).next()) {
                return Err(JayError::internal(format!(
                    "{} is not ignored, so the next snapshot would track it again",
                    path.as_internal_file_string()
                )));
            }
            // Concurrent edits landed in the validation snapshot; they stay in the change, since the snapshot already advanced the file monitor past them.
            block_on_result(context, async {
                tx.repo_mut()
                    .rewrite_commit(&new_commit)
                    .await
                    .set_tree(snapshot_tree)
                    .write()
                    .await
            })?;
        }
        block_on_result("rebase descendants", tx.repo_mut().rebase_descendants())?;
        self.sync_colocated_git(&mut tx)?;
        let new_repo = block_on_result(context, tx.commit(context))?;
        block_on_result(context, locked_ws.finish(new_repo.op_id().clone()))?;
        self.set_repo(new_repo);
        Ok(())
    }

    pub fn has_unignored_working_copy_paths(&self, paths: &[String]) -> JayResult<bool> {
        let repo = self.get_repo();
        if paths.iter().any(|path| is_git_internal(Path::new(path)))
            && self.git_head_moved(&repo)?
        {
            return Ok(true);
        }
        WorkingCopyIgnoreMatcher::new(&repo, self.workspace_name.as_ref(), &self.path)?
            .has_unignored_paths(paths)
    }

    /// Proxy for snapshot cost: `tree_state` size scales with file count without walking the tree.
    pub fn working_copy_is_large(&self) -> bool {
        const LARGE_TREE_STATE_BYTES: u64 = 8 * 1024 * 1024;
        self.path
            .join(".jj/working_copy/tree_state")
            .metadata()
            .map(|m| m.len() > LARGE_TREE_STATE_BYTES)
            .unwrap_or(false)
    }
}

fn is_git_internal(path: &Path) -> bool {
    path.components().any(|part| part.as_os_str() == ".git")
}

/// 0 lifts the limit; jj-lib has no default for `snapshot.max-new-file-size`, so unset means jj-cli's 1MiB.
fn max_new_file_size(settings: &UserSettings) -> JayResult<u64> {
    let size = settings
        .get_value_with("snapshot.max-new-file-size", HumanByteSize::try_from)
        .optional()
        .map_err(|error| {
            JayError::internal(format!("Invalid snapshot.max-new-file-size: {error}"))
        })?
        .map_or(1024 * 1024, |HumanByteSize(bytes)| bytes);
    Ok(if size == 0 { u64::MAX } else { size })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    use jj_lib::transaction::Transaction;
    use jj_test::{init_jj_repo, run_jj_in};

    use super::super::Repo;
    use super::super::support::{block_on_result, load_workspace_internal};
    use super::super::test_support::{assert_current_change, open_test_repo};
    use super::{BEFORE_PUBLISH, BEFORE_WORKING_COPY_LOCK};
    use crate::types::JayError;

    fn snapshot_external_edit(path: &Path) {
        fs::write(path.join("concurrent.txt"), "external edit\n").unwrap();
        run_jj_in(path, &["status"]);
    }

    #[track_caller]
    fn assert_snapshot(repo: &Repo, description: &str) {
        assert_current_change(repo, description);
        assert_eq!(
            repo.file_content("@", "concurrent.txt").unwrap(),
            "external edit\n"
        );
        assert_eq!(repo.get_repo().operation().parent_ids().len(), 1);
    }

    #[test]
    fn describe_follows_a_concurrent_status_snapshot() {
        let (_temp, repo) = open_test_repo();
        BEFORE_PUBLISH.set(Some(snapshot_external_edit));
        repo.describe("@", "new description").unwrap();
        assert_snapshot(&repo, "new description");

        let undo = repo.undo_state();
        assert_eq!(
            repo.undo(&undo.operation_id).unwrap().as_deref(),
            Some("describe")
        );
        assert_current_change(&repo, "initial change");
        assert_eq!(
            fs::read_to_string(repo.path().join("concurrent.txt")).unwrap(),
            "external edit\n"
        );
    }

    #[test]
    fn describe_does_not_overwrite_a_concurrent_description() {
        let (_temp, repo) = open_test_repo();
        BEFORE_PUBLISH.set(Some(|path| {
            run_jj_in(path, &["describe", "-m", "external description"]);
        }));
        assert!(matches!(
            repo.describe("@", "ours"),
            Err(JayError::Refused { .. })
        ));
        assert_current_change(&repo, "external description");
    }

    #[test]
    fn describe_keeps_the_selected_change_when_a_snapshot_rewrites_its_child() {
        let temp = init_jj_repo();
        let path = temp.path().join("repo");
        run_jj_in(&path, &["new", "-m", "child"]);
        let repo = Repo::open(&path).unwrap();
        BEFORE_PUBLISH.set(Some(snapshot_external_edit));
        repo.describe("@-", "edited parent").unwrap();

        assert_eq!(
            repo.log("@-").unwrap()[0].description.trim(),
            "edited parent"
        );
        assert_snapshot(&repo, "child");
    }

    #[test]
    fn prepared_transaction_cannot_publish_over_a_status_snapshot() {
        let (_temp, repo) = open_test_repo();
        BEFORE_PUBLISH.set(Some(snapshot_external_edit));
        assert!(matches!(
            repo.jj_commit("ours"),
            Err(JayError::Refused { .. })
        ));
        assert_snapshot(&repo, "initial change");
    }

    fn prepare_file_removal(repo: &Repo) -> Transaction {
        let base = repo.get_repo();
        let commit = repo
            .working_copy_commit(&base)
            .expect("working-copy commit");
        let tree = repo
            .load_parent_tree(&base, &commit, "parent tree")
            .expect("parent tree");
        let mut tx = base.start_transaction();
        repo.rewrite_commit_tree(tx.repo_mut(), &commit, tree, "remove file")
            .expect("rewrite");
        tx
    }

    #[test]
    fn transaction_waits_for_working_copy_lock_before_publishing() {
        let (_temp, repo) = open_test_repo();
        let path = repo.path();
        let base = repo.get_repo();
        let mut workspace = load_workspace_internal(path, "load workspace").expect("workspace");
        let loader = workspace.repo_loader().clone();
        let locked =
            block_on_result("lock", workspace.start_working_copy_mutation()).expect("lock");
        let (started_tx, started_rx) = mpsc::channel();
        let (finished_tx, finished_rx) = mpsc::channel();

        thread::scope(|scope| {
            let mutation = scope.spawn(|| {
                let tx = prepare_file_removal(&repo);
                started_tx.send(()).unwrap();
                let _write = repo.write_guard()?;
                let result = repo.commit_transaction_rebase(tx, "remove file");
                finished_tx.send(()).unwrap();
                result
            });
            started_rx
                .recv_timeout(Duration::from_secs(10))
                .expect("mutation started");
            let finished_while_locked = finished_rx.recv_timeout(Duration::from_secs(1)).is_ok();
            let head = block_on_result("read head", loader.load_at_head(None)).expect("head");
            block_on_result("unlock", locked.finish(base.op_id().clone())).expect("unlock");
            mutation.join().expect("mutation thread").expect("mutation");
            assert!(!finished_while_locked);
            assert_eq!(
                head.op_id(),
                base.op_id(),
                "transaction published before acquiring the working-copy lock"
            );
        });

        assert!(!path.join("hello.txt").exists());
        assert!(repo.show_summary("@").expect("summary").diff.is_empty());
    }

    #[test]
    fn refresh_keeps_a_snapshot_that_lands_while_it_waits_for_the_lock() {
        let (_temp, repo) = open_test_repo();
        let repo_path = repo.path();
        let mut workspace =
            load_workspace_internal(repo_path, "load workspace").expect("load workspace");
        let repo_loader = workspace.repo_loader().clone();
        let locked_ws = block_on_result("lock", workspace.start_working_copy_mutation())
            .expect("hold the working-copy lock");
        fs::write(repo_path.join("hello.txt"), "edited under the lock\n").expect("edit file");
        let (reached_lock_tx, reached_lock_rx) = mpsc::channel();
        let refreshing_path = repo.path().to_owned();
        *BEFORE_WORKING_COPY_LOCK.lock().unwrap() = Some(Box::new(move |path| {
            if path == refreshing_path {
                let _ = reached_lock_tx.send(());
            }
        }));

        thread::scope(|scope| {
            let refresh = scope.spawn(|| repo.refresh_working_copy());
            reached_lock_rx
                .recv_timeout(Duration::from_secs(10))
                .expect("refresh reaches the working-copy lock");
            let head = block_on_result(
                "load head",
                repo_loader.load_at_head(Some(&repo.workspace_name)),
            )
            .expect("load head");
            repo.snapshot_locked_working_copy(locked_ws, head, None)
                .expect("snapshot under the held lock");
            refresh
                .join()
                .expect("refresh thread")
                .expect("refresh once the lock is released");
        });

        *BEFORE_WORKING_COPY_LOCK.lock().unwrap() = None;

        // A refresh that read the head before locking commits a second op head; loading then merges them into an op with two parents.
        repo.reload().expect("reload");
        assert_eq!(
            repo.get_repo().operation().parent_ids().len(),
            1,
            "refresh committed against a stale head"
        );
    }

    fn repo_with_agent_workspace() -> (tempfile::TempDir, Repo, PathBuf) {
        let temp_dir = init_jj_repo();
        let path = temp_dir.path().join("repo");
        let agent = temp_dir.path().join("agent");
        run_jj_in(
            &path,
            &["workspace", "add", "-r", "@", agent.to_str().unwrap()],
        );
        (temp_dir, Repo::open(&path).unwrap(), agent)
    }

    #[test]
    fn a_rewrite_preserves_sibling_edits_before_and_during_the_transaction() {
        let (_temp_dir, repo, agent) = repo_with_agent_workspace();
        fs::write(agent.join("agent.txt"), "unsnapshotted\n").unwrap();
        let _write = repo.write_guard().unwrap();
        let tx = prepare_file_removal(&repo);

        fs::write(agent.join("late.txt"), "written mid-transaction\n").expect("write late edit");
        repo.commit_transaction_rebase(tx, "remove file")
            .expect("commit");

        assert!(
            !repo.path().join("hello.txt").exists(),
            "the mutating workspace checks out its rewrite"
        );
        for (file, content) in [
            ("agent.txt", "unsnapshotted\n"),
            ("late.txt", "written mid-transaction\n"),
            ("hello.txt", "hello from jayjay\n"),
        ] {
            assert_eq!(
                fs::read_to_string(agent.join(file)).unwrap(),
                content,
                "{file} in the agent workspace"
            );
        }
    }

    #[test]
    fn listing_and_describing_do_not_wait_for_a_sibling_lock() {
        let (_temp_dir, repo, agent) = repo_with_agent_workspace();
        let mut agent_workspace =
            load_workspace_internal(&agent, "load agent workspace").expect("agent workspace");
        let agent_lock =
            block_on_result("lock agent", agent_workspace.start_working_copy_mutation())
                .expect("hold the agent's working-copy lock");
        let (finished_tx, finished_rx) = mpsc::channel();

        thread::scope(|scope| {
            scope.spawn(|| {
                let result = repo
                    .workspace_list()
                    .and_then(|_| repo.describe("@", "agent busy"));
                finished_tx.send(result).unwrap();
            });
            let result = finished_rx.recv_timeout(Duration::from_secs(10));
            drop(agent_lock);
            result
                .expect("the mutation finishes while the agent holds its lock")
                .expect("describe");
        });
    }
}
