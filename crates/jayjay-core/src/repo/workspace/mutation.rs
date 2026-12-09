use std::path::{Path, PathBuf};
use std::sync::Arc;

use jj_lib::commit::Commit;
use jj_lib::config::ConfigGetResultExt as _;
use jj_lib::git::{GitSubprocessOptions, get_git_backend, unlink_worktree};
use jj_lib::local_working_copy::LocalWorkingCopyFactory;
use jj_lib::ref_name::{WorkspaceName, WorkspaceNameBuf};
use jj_lib::repo::{ReadonlyRepo, Repo as _};
use jj_lib::rewrite::merge_commit_trees;
use jj_lib::workspace::Workspace;

use super::super::Repo;
use super::super::support::{block_on_result, canonicalize, load_workspace_internal};
use super::super::workspace_path::is_valid_workspace_name;
use super::listing::existing_dir;
use crate::types::*;

impl Repo {
    pub(crate) fn workspace_add_sibling(&self, name: &str, rev: &str) -> JayResult<String> {
        let dest = self.workspace_parent().join(name);
        let dest = dest.to_string_lossy().into_owned();
        self.workspace_add(&dest, name, rev)?;
        Ok(dest)
    }

    /// `jj workspace add`: a new checkout of this repo at `dest` whose working copy starts on `rev`, or on `revsets.workspace-add` when `rev` is empty.
    pub fn workspace_add(&self, dest: &str, name: &str, rev: &str) -> JayResult<String> {
        let _write = self.write_guard()?;
        if !name.is_empty() && !is_valid_workspace_name(name) {
            return Err(JayError::Internal {
                message: format!("invalid workspace name: {name}"),
            });
        }
        let dest = self.path.join(dest);
        let name = if name.is_empty() {
            dest.file_name()
                .and_then(|name| name.to_str())
                .ok_or_else(|| JayError::internal("workspace destination has no name"))?
        } else {
            name
        };
        let workspace_name = WorkspaceNameBuf::from(name);

        self.refresh_working_copy()?;
        let repo = self.get_repo();
        if repo.view().get_wc_commit_id(&workspace_name).is_some() {
            return Err(JayError::internal(format!(
                "workspace named '{name}' already exists"
            )));
        }
        let parents = if rev.is_empty() {
            self.default_workspace_parents(&repo)?
        } else {
            vec![self.resolve_current_commit(&repo, rev)?]
        };
        if !dest.exists() {
            std::fs::create_dir(&dest).map_err(|error| {
                JayError::internal(format!("create {}: {error}", dest.display()))
            })?;
        } else if dest
            .read_dir()
            .map_or(true, |mut entries| entries.next().is_some())
        {
            return Err(JayError::internal(
                "destination path exists and is not an empty directory",
            ));
        }

        let (mut workspace, repo) = block_on_result(
            "create workspace",
            Workspace::init_workspace_with_existing_repo(
                &dest,
                &self.repo_path,
                &repo,
                &LocalWorkingCopyFactory {},
                workspace_name.clone(),
                Some(&self.workspace_name),
            ),
        )?;
        let sparse_patterns = load_workspace_internal(&self.path, "read sparse patterns")?
            .working_copy()
            .sparse_patterns()
            .map_err(JayError::internal)?
            .to_vec();
        let mut tx = repo.start_transaction();
        let tree = block_on_result(
            "merge parent trees",
            merge_commit_trees(tx.repo(), &parents),
        )?;
        let parent_ids = parents.iter().map(|parent| parent.id().clone()).collect();
        let wc_commit = block_on_result(
            "create working-copy commit",
            tx.repo_mut().new_commit(parent_ids, tree).write(),
        )?;
        block_on_result(
            "edit working copy",
            tx.repo_mut().edit(workspace_name.clone(), &wc_commit),
        )?;
        block_on_result("rebase descendants", tx.repo_mut().rebase_descendants())?;
        let new_repo = block_on_result(
            "commit workspace",
            tx.commit(format!(
                "create initial working-copy commit in workspace {}",
                workspace_name.as_symbol()
            )),
        )?;
        let context = "check out new workspace";
        let mut locked_ws = block_on_result(context, workspace.start_working_copy_mutation())?;
        block_on_result(
            context,
            locked_ws.locked_wc().set_sparse_patterns(sparse_patterns),
        )?;
        block_on_result(context, locked_ws.locked_wc().check_out(&wc_commit))?;
        block_on_result(context, locked_ws.finish(new_repo.op_id().clone()))?;
        self.set_repo(new_repo);
        Ok(format!("Created workspace in \"{}\"", dest.display()))
    }

    /// jj's default is the closest immutable ancestors of `@`, so the workspaces share no mutable commit that one could rewrite under the other.
    fn default_workspace_parents(&self, repo: &Arc<ReadonlyRepo>) -> JayResult<Vec<Commit>> {
        let revset = repo
            .settings()
            .get_string("revsets.workspace-add")
            .optional()
            .map_err(JayError::internal)?
            .unwrap_or_else(|| "heads(::@ & immutable())".to_owned());
        let ids = self.revset_commits(repo, &revset)?;
        if ids.is_empty() {
            return Err(JayError::RevNotFound { rev: revset });
        }
        ids.iter()
            .map(|id| repo.store().get_commit(id).map_err(JayError::internal))
            .collect()
    }

    /// `expected_root` prevents a stale workspace row from forgetting a replacement with the same name.
    pub fn workspace_forget(&self, name: &str, expected_root: Option<&str>) -> JayResult<()> {
        let _write = self.write_guard()?;
        self.ensure_workspace_is_not_current(name)?;
        let root = if let Some(expected_root) = expected_root {
            Some(self.verify_workspace_root(name, expected_root)?)
        } else {
            self.recorded_workspace_root(WorkspaceName::new(name))
        };
        self.forget_workspace_name(name)?;
        if let Some(root) = root {
            self.unlink_workspace_git_worktree(name, &root);
        }
        Ok(())
    }

    pub(super) fn ensure_workspace_is_not_current(&self, name: &str) -> JayResult<()> {
        if name == self.workspace_name.as_str() {
            return Err(JayError::Internal {
                message: "cannot forget the current workspace".to_owned(),
            });
        }
        Ok(())
    }

    pub(crate) fn workspace_holds_store(&self, root: &Path) -> bool {
        !root.as_os_str().is_empty() && self.repo_path.starts_with(canonicalize(root))
    }

    pub(crate) fn ensure_workspace_does_not_hold_store(
        &self,
        name: &str,
        root: &Path,
    ) -> JayResult<()> {
        if self.workspace_holds_store(root) {
            return Err(JayError::internal(format!(
                "workspace {name} holds the repository store and cannot be deleted"
            )));
        }
        Ok(())
    }

    /// `jj workspace forget`: drop the workspace's working-copy commit from the view and its saved root, leaving its files alone.
    pub(super) fn forget_workspace_name(&self, name: &str) -> JayResult<()> {
        let workspace_name = WorkspaceName::new(name);
        self.refresh_working_copy()?;
        if self
            .get_repo()
            .view()
            .get_wc_commit_id(workspace_name)
            .is_none()
        {
            return Err(JayError::internal(format!("no such workspace: {name}")));
        }
        // The saved root goes first, as in the CLI: a workspace left in the view without a root is a state the app already handles, the reverse is not.
        self.get_repo()
            .loader()
            .workspace_store()
            .forget(&[workspace_name])
            .map_err(|error| JayError::internal(format!("forget workspace root: {error}")))?;
        self.with_repo_transaction(
            &format!("forget workspace {}", workspace_name.as_symbol()),
            true,
            |_, repo_mut| {
                block_on_result(
                    "forget workspace",
                    repo_mut.remove_workspace(workspace_name),
                )
            },
        )
    }

    pub(super) fn unlink_workspace_git_worktree(&self, name: &str, root: &Path) {
        if self.verify_workspace_checkout(name, root).is_err() {
            return;
        }
        let repo = self.get_repo();
        if !get_git_backend(repo.store())
            .is_ok_and(|backend| backend.open_git_repo_at_workdir(root).is_ok())
        {
            return;
        }
        let result = GitSubprocessOptions::from_settings(repo.settings())
            .map_err(JayError::internal)
            .and_then(|mut options| {
                let command = super::super::environment::command(&options.executable_path);
                options.executable_path = command.get_program().into();
                options
                    .environment
                    .extend(command.get_envs().filter_map(|(key, value)| {
                        value.map(|value| (key.to_owned(), value.to_owned()))
                    }));
                unlink_worktree(repo.store(), options, root).map_err(JayError::internal)
            });
        if let Err(error) = result {
            eprintln!(
                "[jayjay] Workspace {name} was forgotten, but Git worktree cleanup failed: {error}"
            );
        }
    }

    pub(super) fn verify_workspace_root(
        &self,
        name: &str,
        expected_root: &str,
    ) -> JayResult<PathBuf> {
        let mismatch = |why: &str| JayError::Internal {
            message: format!("workspace {name} at {expected_root} {why}; refresh and try again"),
        };
        let expected =
            existing_dir(Path::new(expected_root)).ok_or_else(|| mismatch("is not a directory"))?;
        if let Some(recorded) = self.recorded_workspace_root(WorkspaceName::new(name))
            && existing_dir(&recorded).as_ref() != Some(&expected)
        {
            return Err(mismatch("moved"));
        }
        self.verify_workspace_checkout(name, &expected)
            .map_err(|error| mismatch(&format!("is not a jj workspace: {error}")))?;
        Ok(expected)
    }

    pub(super) fn verify_workspace_checkout(&self, name: &str, root: &Path) -> JayResult<()> {
        let target = load_workspace_internal(root, "verify workspace root")?;
        let same_repo =
            dunce::canonicalize(target.repo_path()).ok().as_ref() == Some(&self.repo_path);
        if target.workspace_name().as_str() != name || !same_repo {
            return Err(JayError::internal(format!(
                "workspace {name} at {} no longer belongs to this repository",
                root.display()
            )));
        }
        Ok(())
    }
}
