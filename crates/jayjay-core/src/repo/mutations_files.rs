use std::io::{Read, Write};
use std::path::Path;
use std::sync::Arc;

use jj_lib::commit::Commit;
use jj_lib::matchers::FilesMatcher;
use jj_lib::repo::ReadonlyRepo;
use jj_lib::rewrite::{CommitWithSelection, restore_tree, squash_commits};

use super::Repo;
use super::mutations::combined_description;
use super::path_operands::{gitignore_pattern, reject_control_chars};
use super::support::block_on_result;
use crate::rooted_directory::{Removal, RootedDirectory};
use crate::types::*;

impl Repo {
    /// Restore `paths` in `rev` from `from`'s tree when given (`jj restore --from` semantics, used to pick one parent of a merge), else from the auto-merged parent tree. `rev` is always the change being rewritten; `from` is only ever a content source.
    pub fn restore_files(&self, rev: &str, from: Option<&str>, paths: &[String]) -> JayResult<()> {
        let _write = self.write_guard()?;
        self.restore(rev, paths, |repo| {
            from.map(|f| self.resolve_current_commit(repo, f))
                .transpose()
        })
    }

    /// Replace `rev`'s whole tree with `version`'s. Evolog versions are hidden predecessors, so `version` is taken exactly as named instead of following its rewrites to the current version.
    pub fn restore_version(&self, rev: &str, version: &str) -> JayResult<()> {
        let _write = self.write_guard()?;
        self.restore(rev, &[], |repo| {
            self.resolve_commit(repo, version).map(Some)
        })
    }

    fn restore(
        &self,
        rev: &str,
        paths: &[String],
        resolve_source: impl FnOnce(&Arc<ReadonlyRepo>) -> JayResult<Option<Commit>>,
    ) -> JayResult<()> {
        self.refresh_working_copy()?;

        let repo = self.get_repo();
        let commit = self.resolve_current_commit(&repo, rev)?;
        let source = resolve_source(&repo)?;
        self.ensure_commit_mutable(&repo, &commit, rev)?;
        let repo_paths = self.parse_repo_paths(paths)?;
        self.rewrite_existing_commit_with_tree(
            repo,
            commit,
            "restore files",
            true,
            "rewrite commit",
            move |repo, commit| {
                let source_tree = match &source {
                    Some(source) => source.tree(),
                    None => self.load_parent_tree(repo, commit, "load parent tree")?,
                };
                if repo_paths.is_empty() {
                    return Ok(source_tree);
                }
                let matcher = FilesMatcher::new(repo_paths.iter().map(|path| path.as_ref()));
                let old_tree = commit.tree();
                let new_tree = restore_tree(
                    &source_tree,
                    &old_tree,
                    "parent".to_owned(),
                    "current".to_owned(),
                    &matcher,
                );
                block_on_result("restore tree", new_tree)
            },
        )
    }

    /// Delete files from disk (working copy only), recorded as its own undoable operation.
    pub fn delete_files(&self, paths: &[String]) -> JayResult<()> {
        let _write = self.write_guard()?;
        self.refresh_working_copy()?;
        let directory = RootedDirectory::open(&self.path)?;
        for path in paths {
            directory.remove(Path::new(path), Removal::Tree)?;
        }
        let snapshot = self.snapshot_working_copy(Some("delete files"))?;
        if let Some(operation_id) = snapshot.operation_id {
            crate::operation_receipt::record(operation_id);
        }
        Ok(())
    }

    /// Add paths to .gitignore as its own undoable operation, then stop tracking them (`jj file untrack`).
    pub fn ignore_and_untrack(&self, paths: &[String]) -> JayResult<()> {
        let _write = self.write_guard()?;
        // Reject control chars first: a newline would inject extra .gitignore patterns.
        reject_control_chars(paths)?;

        if paths.is_empty() {
            return Ok(());
        }
        self.refresh_working_copy()?;
        let directory = RootedDirectory::open(&self.path)?;
        let mut file = directory.open_regular_append(Path::new(".gitignore"))?;
        let mut existing = Vec::new();
        file.read_to_end(&mut existing)
            .map_err(|error| JayError::internal(format!("read .gitignore: {error}")))?;
        let mut lines_to_add = Vec::new();
        for path in paths {
            let pattern = gitignore_pattern(path);
            if !existing
                .split(|byte| *byte == b'\n')
                .any(|line| std::str::from_utf8(line).is_ok_and(|line| line.trim() == pattern))
            {
                lines_to_add.push(pattern);
            }
        }
        if !lines_to_add.is_empty() {
            if !existing.is_empty() && !existing.ends_with(b"\n") {
                writeln!(file)
                    .map_err(|error| JayError::internal(format!("write .gitignore: {error}")))?;
            }
            for line in &lines_to_add {
                writeln!(file, "{line}").map_err(|e| JayError::Internal {
                    message: format!("write .gitignore: {e}"),
                })?;
            }
        }

        self.snapshot_working_copy(Some("ignore files"))?;
        self.untrack_paths(&self.parse_repo_paths(paths)?)
    }

    /// `jj squash --from from --into into -- paths`: the named files' changes move from `from` to `into`; a source left empty is abandoned and its description joins `into`'s.
    pub fn move_files(&self, from: &str, into: &str, paths: &[String]) -> JayResult<()> {
        let _write = self.write_guard()?;
        self.refresh_working_copy()?;
        let repo = self.get_repo();
        let source = self.resolve_current_commit(&repo, from)?;
        self.ensure_commit_mutable(&repo, &source, from)?;
        let destination = self.resolve_current_commit(&repo, into)?;
        self.ensure_commit_mutable(&repo, &destination, into)?;
        if source.id() == destination.id() {
            return Err(JayError::internal(
                "cannot move files from a change into itself",
            ));
        }
        let repo_paths = self.parse_repo_paths(paths)?;
        let matcher = FilesMatcher::new(repo_paths.iter().map(|path| path.as_ref()));
        let parent_tree = self.load_parent_tree(&repo, &source, "load parent tree")?;
        let selected_tree = block_on_result(
            "select files",
            restore_tree(
                &source.tree(),
                &parent_tree,
                "source".to_owned(),
                "parent".to_owned(),
                &matcher,
            ),
        )?;
        // jj-lib reads an empty selection of an empty source as "everything" and abandons the source, so refuse it here like split does.
        if selected_tree.tree_ids() == parent_tree.tree_ids() {
            return Err(JayError::internal(
                "none of the selected files differ from the parent",
            ));
        }
        let selection = CommitWithSelection {
            commit: source.clone(),
            selected_tree,
            parent_tree,
        };
        let mut tx = repo.start_transaction();
        let squashed = block_on_result(
            "move files",
            squash_commits(tx.repo_mut(), &[selection], &destination, false),
        )?;
        let Some(squashed) = squashed else {
            return Err(JayError::internal(
                "none of the selected files differ from the parent",
            ));
        };
        let description = if squashed.abandoned_commits.is_empty() {
            destination.description().to_owned()
        } else {
            combined_description(destination.description(), source.description())
        };
        let write = squashed.commit_builder.set_description(description).write();
        block_on_result("write destination change", write)?;
        let op_description = if self.is_working_copy_commit(&repo, &destination) {
            "move files to working copy"
        } else {
            "move files"
        };
        self.commit_transaction_rebase(tx, op_description)
    }

    pub fn move_to_working_copy(&self, rev: &str, paths: &[String]) -> JayResult<()> {
        self.move_files(rev, "@", paths)
    }
}
