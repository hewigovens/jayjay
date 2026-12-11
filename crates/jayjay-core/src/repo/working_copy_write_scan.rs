use std::collections::HashSet;
use std::fs::{self, Metadata};
use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;

use jj_lib::backend::CommitId;
use jj_lib::gitignore::GitIgnoreFile;
use jj_lib::merged_tree::MergedTree;
use jj_lib::repo::{ReadonlyRepo, Repo as _};
use jj_lib::repo_path::{RepoPath, RepoPathBuf, RepoPathComponent};

use super::support::block_on_result;
use super::working_copy_ignore::{
    base_git_ignores, chain_ignore_file_at, path_component_is_internal,
};
use crate::types::*;

const NESTED_REPOSITORY_MARKERS: [&str; 2] = [".git", ".jj"];

/// Looks for working-copy files written since a time by reading the disk and the working-copy commit's tree; never snapshots.
pub(super) struct WorkingCopyWriteScan {
    since: SystemTime,
    tree: MergedTree,
}

impl WorkingCopyWriteScan {
    pub(super) fn new(
        repo: &ReadonlyRepo,
        commit_id: &CommitId,
        since: SystemTime,
    ) -> JayResult<Self> {
        let commit = repo
            .store()
            .get_commit(commit_id)
            .map_err(|error| JayError::internal(format!("load working-copy commit: {error}")))?;
        Ok(Self {
            since,
            tree: commit.tree(),
        })
    }

    pub(super) fn finds_write(&self, repo: &ReadonlyRepo, root: &Path) -> JayResult<bool> {
        let recent = fs::metadata(root).is_ok_and(|metadata| self.is_recent(&metadata));
        let ignores = chain_ignore_file_at(
            base_git_ignores(repo, root)?,
            RepoPath::root(),
            root.join(".gitignore"),
        )?;
        self.dir_has_write(RepoPath::root(), root, recent, Some(&ignores))
    }

    /// Mirrors the snapshot walk: skips nested repositories, sees only tracked entries inside ignored directories (`ignores` is `None` there), and stops at the first write.
    fn dir_has_write(
        &self,
        dir: &RepoPath,
        disk_dir: &Path,
        dir_recent: bool,
        ignores: Option<&Arc<GitIgnoreFile>>,
    ) -> JayResult<bool> {
        let Ok(entries) = fs::read_dir(disk_dir) else {
            return Ok(false);
        };
        let entries: Vec<_> = entries.flatten().collect();
        let is_nested_repository = !dir.is_root()
            && entries.iter().any(|entry| {
                NESTED_REPOSITORY_MARKERS
                    .iter()
                    .any(|marker| entry.file_name() == *marker)
            });
        if is_nested_repository {
            return Ok(false);
        }
        let mut names = HashSet::new();
        let mut subdirs = Vec::new();
        for entry in entries {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let Ok(component) = RepoPathComponent::new(&name) else {
                continue;
            };
            let path = dir.join(component);
            let internal = path_component_is_internal(&name);
            names.insert(name);
            if internal {
                continue;
            }
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            let file_type = metadata.file_type();
            if file_type.is_dir() {
                let disk_path = entry.path();
                let ignored = ignores.is_none_or(|ignores| ignores.matches_dir(&path));
                if !ignored || self.is_tracked(&path)? {
                    subdirs.push((path, disk_path, self.is_recent(&metadata), ignored));
                }
            } else if (file_type.is_file() || file_type.is_symlink())
                && self.is_recent(&metadata)
                && (ignores.is_some_and(|ignores| !ignores.matches_file(&path))
                    || self.is_tracked(&path)?)
            {
                return Ok(true);
            }
        }
        // A delete or rename leaves nothing to stat but bumps the directory that held the entry.
        if dir_recent && self.misses_tracked_child(dir, &names)? {
            return Ok(true);
        }
        for (path, disk_path, recent, ignored) in subdirs {
            let ignores = match ignores {
                Some(ignores) if !ignored => Some(chain_ignore_file_at(
                    ignores.clone(),
                    &path,
                    disk_path.join(".gitignore"),
                )?),
                _ => None,
            };
            if self.dir_has_write(&path, &disk_path, recent, ignores.as_ref())? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn is_recent(&self, metadata: &Metadata) -> bool {
        metadata
            .modified()
            .is_ok_and(|modified| modified >= self.since)
    }

    fn is_tracked(&self, path: &RepoPath) -> JayResult<bool> {
        let value = block_on_result("load working-copy tree path", self.tree.path_value(path))?;
        Ok(value.is_present())
    }

    fn misses_tracked_child(&self, dir: &RepoPath, names: &HashSet<String>) -> JayResult<bool> {
        let context = "load working-copy tree";
        for tree_id in self.tree.tree_ids().iter() {
            let root = block_on_result(
                context,
                self.tree.store().get_tree(RepoPathBuf::root(), tree_id),
            )?;
            let Some(tree) = block_on_result(context, root.sub_tree_recursive(dir))? else {
                continue;
            };
            if tree
                .entries_non_recursive()
                .any(|entry| !names.contains(entry.name().as_internal_str()))
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
