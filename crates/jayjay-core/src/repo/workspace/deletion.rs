use std::fs;
use std::path::PathBuf;

use jj_lib::repo::Repo as _;

use super::super::Repo;
use super::super::support::block_on_result;
use crate::filesystem::io_error;
use crate::types::*;

impl Repo {
    /// Moves the verified checkout aside before forgetting, so later path reuse cannot redirect deletion.
    pub fn workspace_forget_and_delete(
        &self,
        name: &str,
        expected_root: &str,
    ) -> JayResult<Option<String>> {
        let staged = {
            let _write = self.write_guard()?;
            self.ensure_workspace_is_not_current(name)?;
            let staged = self.stage_workspace_for_deletion(name, expected_root)?;
            if let Err(error) = self.forget_workspace_name(name) {
                return Err(staged.restore_or_recovery_error(error));
            }
            self.unlink_workspace_git_worktree(name, &staged.root);
            staged
        };

        Ok(staged.delete(self, name).err().map(|error| {
            format!(
                "Workspace {name} was forgotten, but its directory could not be deleted. It remains at:\n{}\n{error}",
                staged.root.display()
            )
        }))
    }

    fn snapshot_before_deletion(&self, target: &Repo) -> JayResult<()> {
        let repo = self.get_repo();
        // Save the descendant first so rebasing it cannot strand its pending edits.
        let rebases_current = block_on_result(
            "check workspace ancestry",
            repo.index().is_ancestor(
                target.working_copy_commit(&repo)?.id(),
                self.working_copy_commit(&repo)?.id(),
            ),
        )?;
        if rebases_current {
            self.refresh_working_copy()?;
        }
        let snapshot = target
            .snapshot_working_copy(None)
            .map_err(|error| match error {
                JayError::WorkingCopyStale => JayError::refused(format!(
                    "workspace {} is stale. Update it before deleting it",
                    target.workspace_name.as_str()
                )),
                other => other,
            })?;
        if rebases_current && snapshot.operation_id.is_some() {
            self.update_stale_workspace()?;
        }
        let stats = snapshot.stats;
        if let Some(path) = stats.untracked_paths.keys().next() {
            return Err(JayError::refused(format!(
                "cannot delete workspace: jj left {} untracked",
                path.as_internal_file_string()
            )));
        }
        if let Some((dir, file)) = stats.invalid_utf8_paths.first() {
            return Err(JayError::refused(format!(
                "cannot delete workspace: jj skipped a path with a non-UTF-8 file name: {}",
                target
                    .path
                    .join(dir.as_internal_file_string())
                    .join(file)
                    .display()
            )));
        }
        Ok(())
    }

    fn stage_workspace_for_deletion(
        &self,
        name: &str,
        expected_root: &str,
    ) -> JayResult<StagedWorkspace> {
        let original_root = self.verify_workspace_root(name, expected_root)?;
        self.ensure_workspace_does_not_hold_store(name, &original_root)?;
        // jj resolves workspace-scoped snapshot and signing settings against the original path.
        self.snapshot_before_deletion(&Repo::open(&original_root)?)?;
        let parent = original_root.parent().ok_or_else(|| {
            JayError::internal(format!(
                "workspace {name} at {} has no parent directory",
                original_root.display()
            ))
        })?;
        let root = tempfile::Builder::new()
            .prefix(".jayjay-delete-")
            .tempdir_in(parent)
            .map_err(|error| io_error("stage workspace deletion beside", &original_root, error))?
            .keep();
        fs::remove_dir(&root)
            .map_err(|error| io_error("prepare workspace staging path", &root, error))?;
        if let Err(error) = fs::rename(&original_root, &root) {
            return Err(io_error(
                "stage workspace deletion for",
                &original_root,
                error,
            ));
        }
        let staged = StagedWorkspace {
            original_root,
            root,
        };
        if let Err(error) = self.verify_workspace_checkout(name, &staged.root) {
            return Err(staged.restore_or_recovery_error(error));
        }
        Ok(staged)
    }
}

struct StagedWorkspace {
    original_root: PathBuf,
    root: PathBuf,
}

impl StagedWorkspace {
    fn restore_or_recovery_error(&self, error: JayError) -> JayError {
        match self.restore() {
            Ok(()) => error,
            Err(restore_error) => JayError::internal(format!(
                "{error}; restoring the checkout also failed: {restore_error}. The checkout remains at {}",
                self.root.display()
            )),
        }
    }

    fn restore(&self) -> JayResult<()> {
        if self.original_root.exists() {
            return Err(JayError::internal(format!(
                "the original path is occupied: {}",
                self.original_root.display()
            )));
        }
        fs::rename(&self.root, &self.original_root)
            .map_err(|error| io_error("restore workspace to", &self.original_root, error))
    }

    fn delete(&self, repo: &Repo, name: &str) -> JayResult<()> {
        repo.verify_workspace_checkout(name, &self.root)?;
        fs::remove_dir_all(&self.root)
            .map_err(|error| io_error("delete workspace", &self.root, error))
    }
}

#[cfg(test)]
mod tests {
    use jj_test::init_jj_repo;

    use super::Repo;

    #[test]
    fn staged_workspace_deletion_keeps_a_replacement_at_the_original_path() {
        let temp_dir = init_jj_repo();
        let repo_path = temp_dir.path().join("repo");
        let repo = Repo::open(&repo_path).expect("open repo");
        let dest = temp_dir.path().join("feature-ws");
        repo.workspace_add(dest.to_str().expect("utf8 dest"), "feature", "")
            .expect("add workspace");
        let staged = repo
            .stage_workspace_for_deletion("feature", dest.to_str().expect("utf8 dest"))
            .expect("stage workspace");

        std::fs::create_dir(&dest).expect("reuse original path");
        let marker = dest.join("unrelated");
        std::fs::write(&marker, "keep me").expect("write replacement marker");
        staged
            .delete(&repo, "feature")
            .expect("delete staged checkout");

        assert_eq!(
            std::fs::read_to_string(&marker).expect("replacement survived"),
            "keep me"
        );
        repo.workspace_forget("feature", None)
            .expect("clean up workspace metadata");
    }
}
