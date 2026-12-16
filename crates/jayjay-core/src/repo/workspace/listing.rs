use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use futures::StreamExt as _;
use jj_lib::commit::Commit;
use jj_lib::matchers::EverythingMatcher;
use jj_lib::ref_name::WorkspaceName;
use jj_lib::repo::ReadonlyRepo;
use jj_lib::repo::Repo as _;
use pollster::FutureExt as _;

use super::super::Repo;
use super::super::support::{
    block_on_result, canonicalize, load_repo_at_head, load_workspace_internal, short_change_id,
};
use super::super::working_copy_write_scan::WorkingCopyWriteScan;
use crate::repositories::normalize_repository_path;
use crate::types::*;

impl Repo {
    /// Reads the current operation so workspaces added elsewhere show up without a full refresh; never snapshots a working copy.
    pub fn workspace_list(&self) -> JayResult<Vec<WorkspaceInfo>> {
        let repo = block_on_result(
            "load workspaces",
            self.get_repo()
                .loader()
                .load_at_head(Some(&self.workspace_name)),
        )?;
        let mut workspaces = Vec::new();
        for (name, commit_id) in repo.view().wc_commit_ids() {
            let Ok(commit) = repo.store().get_commit(commit_id) else {
                continue;
            };
            let files_changed = self.workspace_files_changed(&repo, name, &commit)?;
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
                change_id: short_change_id(&*repo, &commit),
                description: commit.description().lines().next().unwrap_or("").to_owned(),
                timestamp: commit.committer().timestamp.timestamp.0,
                has_conflict: commit.has_conflict(),
                files_changed,
            });
        }
        workspaces.sort_by_cached_key(WorkspaceInfo::recency_key);
        Ok(workspaces)
    }

    /// Roots spelled as jj records them so callers can match `jj workspace list`; reads the loaded view and the disk, never snapshots.
    pub fn workspaces_written_since(&self, since: SystemTime) -> Vec<String> {
        let repo = self.get_repo();
        let mut roots = Vec::new();
        for (name, commit_id) in repo.view().wc_commit_ids() {
            let recorded = self.recorded_workspace_root(name);
            let Some(root) =
                recorded.or_else(|| (*name == self.workspace_name).then(|| self.path.clone()))
            else {
                continue;
            };
            let written = root.is_dir()
                && WorkingCopyWriteScan::new(&repo, commit_id, since)
                    .and_then(|scan| scan.finds_write(&repo, &root))
                    .unwrap_or(false);
            if written {
                roots.push(root.to_string_lossy().into_owned());
            }
        }
        roots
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
