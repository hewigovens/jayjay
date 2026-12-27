use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use futures::StreamExt as _;
use jj_lib::commit::Commit;
use jj_lib::local_working_copy::LocalWorkingCopy;
use jj_lib::matchers::EverythingMatcher;
use jj_lib::op_store::{OpStoreError, OperationId};
use jj_lib::ref_name::WorkspaceName;
use jj_lib::repo::ReadonlyRepo;
use jj_lib::repo::Repo as _;
use jj_lib::working_copy::WorkingCopy as _;
use jj_lib::workspace::{DefaultWorkspaceLoaderFactory, WorkspaceLoaderFactory as _};
use pollster::FutureExt as _;

use super::super::Repo;
use super::super::support::{
    block_on, block_on_result, canonicalize, load_repo_at_head, load_workspace_internal,
    short_change_id,
};
use super::super::working_copy_write_scan::WorkingCopyWriteScan;
use crate::repositories::normalize_repository_path;
use crate::types::*;

/// Local workspace roots with writes at or after `since`, in the spelling used by `jj workspace list`.
/// Reads disk and a single operation without snapshotting or reconciling concurrent operations.
/// Workspaces with missing roots or unreadable trees are skipped.
pub fn workspaces_written_since(path: &Path, since: SystemTime) -> JayResult<Vec<PathBuf>> {
    // jj resolves recorded workspace roots relative to the store path used to open it.
    let canonical = dunce::canonicalize(path);
    let workspace = Repo::open_at_single_op_head(canonical.as_deref().unwrap_or(path))?
        .ok_or_else(|| {
            JayError::internal(
                "concurrent operations are not reconciled yet; run any jj command, then retry",
            )
        })?;
    let repo = workspace.get_repo();
    let mut roots = Vec::new();
    for (name, commit_id) in repo.view().wc_commit_ids() {
        let recorded = workspace.recorded_workspace_root(name);
        let Some(root) = recorded
            .or_else(|| (*name == workspace.workspace_name).then(|| workspace.path.clone()))
        else {
            continue;
        };
        let written = root.is_dir()
            && WorkingCopyWriteScan::new(&repo, commit_id, since)
                .and_then(|scan| scan.finds_write(&repo, &root))
                .unwrap_or(false);
        if written {
            roots.push(root);
        }
    }
    Ok(roots)
}

impl Repo {
    /// Reads the current operation so workspaces added elsewhere show up without a full refresh; never snapshots a working copy.
    pub fn workspace_list(&self) -> JayResult<Vec<WorkspaceInfo>> {
        let repo = block_on_result(
            "load workspaces",
            self.get_repo()
                .loader()
                .load_at_head(Some(&self.workspace_name)),
        )?;
        self.workspace_list_at(&repo)
    }

    pub(crate) fn workspace_list_at(
        &self,
        repo: &Arc<ReadonlyRepo>,
    ) -> JayResult<Vec<WorkspaceInfo>> {
        let mut workspaces = Vec::new();
        for (name, commit_id) in repo.view().wc_commit_ids() {
            let Ok(commit) = repo.store().get_commit(commit_id) else {
                continue;
            };
            let files_changed = self.workspace_files_changed(repo, name, &commit)?;
            let is_current = name.as_str() == self.workspace_name.as_str();
            let (path, is_path_resolved) = if is_current {
                (self.path.clone(), true)
            } else {
                let recorded = self.recorded_workspace_root(name);
                match recorded.as_deref().and_then(existing_dir) {
                    Some(root) => (root, true),
                    None => (recorded.unwrap_or_default(), false),
                }
            };
            let change_id = short_change_id(repo.as_ref(), &commit);
            let divergent_versions_revset = (Self::change_version(repo, &commit)?
                == ChangeVersion::Divergent)
                .then(|| format!("change_id({})", change_id.id));
            workspaces.push(WorkspaceInfo {
                name: name.as_str().to_owned(),
                path: path.to_string_lossy().into_owned(),
                is_path_resolved,
                pinnable_path: if is_path_resolved {
                    normalize_repository_path(&path)
                        .into_os_string()
                        .into_string()
                        .ok()
                } else {
                    None
                },
                is_current,
                change_id,
                divergent_versions_revset,
                description: commit.description().lines().next().unwrap_or("").to_owned(),
                timestamp: commit.committer().timestamp.timestamp.0,
                has_conflict: commit.has_conflict(),
                files_changed,
                is_stale: is_path_resolved
                    && self.working_copy_is_stale(repo, name, &path, &commit),
            });
        }
        workspaces.sort_by_cached_key(WorkspaceInfo::recency_key);
        Ok(workspaces)
    }

    // Compare checkout metadata without taking another workspace's working-copy lock or reading its file index.
    fn working_copy_is_stale(
        &self,
        repo: &ReadonlyRepo,
        name: &WorkspaceName,
        root: &Path,
        commit: &Commit,
    ) -> bool {
        let Some(checked_out) = self.checked_out_operation(repo, name, root) else {
            return false;
        };
        if checked_out == *repo.op_id() {
            return false;
        }
        let operation = match block_on(repo.loader().load_operation(&checked_out)) {
            Ok(operation) => operation,
            Err(OpStoreError::ObjectNotFound { .. }) => return true,
            Err(_) => return false,
        };
        let Ok(view) = block_on(operation.view()) else {
            return false;
        };
        let Some(previous) = view.get_wc_commit_id(name) else {
            return false;
        };
        previous != commit.id()
            && repo.store().get_commit(previous).is_ok_and(|old| {
                old.tree().tree_ids_and_labels() != commit.tree().tree_ids_and_labels()
            })
    }

    // Every refresh runs this per workspace, so it reuses the loaded store instead of loading the checkout's config and repository.
    fn checked_out_operation(
        &self,
        repo: &ReadonlyRepo,
        name: &WorkspaceName,
        root: &Path,
    ) -> Option<OperationId> {
        let loader = DefaultWorkspaceLoaderFactory.create(root).ok()?;
        if dunce::canonicalize(loader.repo_path()).ok()? != self.repo_path {
            return None;
        }
        let working_copy = LocalWorkingCopy::load(
            repo.store().clone(),
            root.to_path_buf(),
            root.join(".jj/working_copy"),
            repo.settings(),
        )
        .ok()?;
        (working_copy.workspace_name() == name).then(|| working_copy.operation_id().clone())
    }

    fn workspace_files_changed(
        &self,
        repo: &Arc<ReadonlyRepo>,
        name: &WorkspaceName,
        commit: &Commit,
    ) -> JayResult<u32> {
        if let Some((cached, files_changed)) = self
            .workspace_files_changed_cache
            .read()
            .unwrap()
            .get(name.as_str())
            && cached == commit.id()
        {
            return Ok(*files_changed);
        }
        let parent_tree = self.load_parent_tree(repo, commit, "load parent tree")?;
        let files_changed = parent_tree
            .diff(&commit.tree(), &EverythingMatcher)
            .count()
            .block_on() as u32;
        self.workspace_files_changed_cache.write().unwrap().insert(
            name.as_str().to_owned(),
            (commit.id().clone(), files_changed),
        );
        Ok(files_changed)
    }
    pub(crate) fn workspace_parent(&self) -> PathBuf {
        let path = canonicalize(&self.path);
        path.parent().unwrap_or(&path).to_path_buf()
    }

    pub(super) fn recorded_workspace_root(&self, name: &WorkspaceName) -> Option<PathBuf> {
        let relative = self
            .get_repo()
            .loader()
            .workspace_store()
            .get_workspace_path(name)
            .ok()??;
        Some(lexically_normalized(&self.repo_path.join(relative)))
    }

    /// Reads a fresh head; the in-memory view still shows a workspace another process forgot.
    pub fn workspace_presence(&self) -> WorkspacePresence {
        let context = "check workspace presence";
        let repo = load_workspace_internal(&self.path, context)
            .and_then(|workspace| load_repo_at_head(&workspace, context));
        let Ok(repo) = repo else {
            // Gone only once the checkout itself is gone.
            return if self.path.join(".jj").exists() {
                WorkspacePresence::Unknown
            } else {
                WorkspacePresence::Gone
            };
        };
        let name = self.workspace_name.as_ref();
        if repo.view().get_wc_commit_id(name).is_none() {
            return WorkspacePresence::Gone;
        }
        // The view still maps a re-added name; only the recorded root says this checkout owns it.
        let Some(recorded) = self.recorded_workspace_root(name) else {
            return WorkspacePresence::Exists;
        };
        match (existing_dir(&recorded), existing_dir(&self.path)) {
            (Some(recorded), Some(own)) if recorded == own => WorkspacePresence::Exists,
            (Some(_), Some(_)) => WorkspacePresence::Gone,
            _ => WorkspacePresence::Unknown,
        }
    }
}

fn lexically_normalized(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}

/// dunce: no Windows verbatim prefix, so paths compare equal to what jj stores.
pub(super) fn existing_dir(path: &Path) -> Option<PathBuf> {
    dunce::canonicalize(path).ok().filter(|path| path.is_dir())
}
