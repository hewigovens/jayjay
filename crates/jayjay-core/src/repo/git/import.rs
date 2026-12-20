use std::collections::HashMap;

use jj_lib::backend::CommitId;
use jj_lib::git::{GitImportOptions, GitSettings};
use jj_lib::lock::FileLock;
use jj_lib::op_store::RefTarget;
use jj_lib::ref_name::RemoteNameBuf;
use jj_lib::repo::{ReadonlyRepo, Repo as _};
use jj_lib::revset::{self, RevsetDiagnostics};
use jj_lib::rewrite::RebaseOptions;
use jj_lib::settings::UserSettings;
use jj_lib::store::Store;
use jj_lib::str_util::StringMatcher;
use jj_lib::workspace::Workspace;

use crate::repo::Repo;
use crate::repo::state_symlinks::refuse_symlinked_state;
use crate::repo::support::block_on_result;
use crate::types::*;

impl Repo {
    /// The lock jj processes hold while Git HEAD or refs and the operation log disagree; taken before the working-copy lock, as the CLI orders them, and never twice on one path since it is not reentrant.
    pub(crate) fn lock_git_import_export(&self, store: &Store) -> JayResult<Option<FileLock>> {
        if !self.is_colocated(store) {
            return Ok(None);
        }
        refuse_symlinked_state(&self.path, &self.repo_path)?;
        FileLock::lock(self.repo_path.join("git_import_export.lock"))
            .map(Some)
            .map_err(|error| JayError::internal(format!("lock git import/export: {error}")))
    }

    /// Whether Git moved HEAD since jj last recorded it.
    pub(crate) fn git_head_moved(&self, repo: &ReadonlyRepo) -> JayResult<bool> {
        if !self.is_colocated(repo.store()) {
            return Ok(false);
        }
        let read_head = || -> Result<_, Box<dyn std::error::Error>> {
            let git_repo =
                jj_lib::git::get_git_backend(repo.store())?.open_git_repo_at_workdir(&self.path)?;
            let head = git_repo.head()?.try_into_peeled_id()?;
            Ok(head.map(|id| CommitId::from_bytes(id.as_bytes())))
        };
        let head =
            read_head().map_err(|error| JayError::internal(format!("read git head: {error}")))?;
        Ok(*repo.view().git_head(&self.workspace_name) != RefTarget::resolved(head))
    }

    /// Starts a new `@` on a HEAD that Git moved. Runs before the snapshot, which would otherwise record the files of the new commit in the old `@`.
    pub(crate) fn import_git_head(&self, workspace: &mut Workspace) -> JayResult<()> {
        let context = "import git head";
        if !self.git_head_moved(&self.get_repo())? {
            return Ok(());
        }
        let (mut locked_ws, repo) = self.lock_fresh_working_copy(workspace, context)?;
        let mut tx = repo.start_transaction();
        tx.set_workspace_name(&self.workspace_name);
        block_on_result(
            context,
            jj_lib::git::import_head(tx.repo_mut(), &self.workspace_name, &self.path),
        )?;
        if !block_on_result("check transaction changes", tx.repo_mut().has_changes())? {
            return Ok(());
        }
        let head = tx.repo().view().git_head(&self.workspace_name);
        if let Some(head_id) = head.as_normal().cloned() {
            let head_commit = self.commit(&repo, &head_id)?;
            let wc_commit = block_on_result(
                context,
                tx.repo_mut()
                    .check_out(self.workspace_name.clone(), &head_commit),
            )?;
            // Git already wrote the files, so only the recorded state moves.
            block_on_result(context, locked_ws.locked_wc().reset(&wc_commit))?;
            block_on_result(context, tx.repo_mut().rebase_descendants())?;
        } else {
            self.sync_colocated_git(&mut tx)?;
        }
        let repo = block_on_result(context, tx.commit(context))?;
        block_on_result(context, locked_ws.finish(repo.op_id().clone()))?;
        self.set_repo(repo);
        Ok(())
    }

    /// Brings branches and tags that Git moved into the view, checking out `@` again when that rebased it.
    pub(crate) fn import_git_refs(&self) -> JayResult<()> {
        let context = "import git refs";
        let repo = self.get_repo();
        if !self.is_colocated(repo.store()) {
            return Ok(());
        }
        let options = git_import_options(repo.settings())?;
        let mut tx = repo.start_transaction();
        let stats = block_on_result(context, jj_lib::git::import_refs(tx.repo_mut(), &options))?;
        if !stats.failed_ref_names.is_empty() {
            log::warn!("git refs jj cannot import: {:?}", stats.failed_ref_names);
        }
        if !block_on_result("check transaction changes", tx.repo_mut().has_changes())? {
            return Ok(());
        }
        let immutable = self.resolve_revset(&repo, "immutable()")?;
        block_on_result(
            context,
            tx.repo_mut().rebase_descendants_with_options(
                &immutable,
                &RebaseOptions::default(),
                |_, _| {},
            ),
        )?;
        self.publish_transaction(tx, context, |_| Ok(None))
            .map(drop)
    }
}

fn git_import_options(settings: &UserSettings) -> JayResult<GitImportOptions> {
    let git = GitSettings::from_settings(settings).map_err(JayError::internal)?;
    Ok(GitImportOptions {
        abandon_unreachable_commits: git.abandon_unreachable_commits,
        record_synthetic_predecessors: git.record_synthetic_predecessors,
        remote_auto_track_bookmarks: auto_track_bookmarks(settings)?,
    })
}

fn auto_track_bookmarks(
    settings: &UserSettings,
) -> JayResult<HashMap<RemoteNameBuf, StringMatcher>> {
    settings
        .remote_settings()
        .map_err(JayError::internal)?
        .into_iter()
        .filter_map(|(remote, settings)| Some((remote, settings.auto_track_bookmarks?)))
        .map(|(remote, pattern)| {
            let expression =
                revset::parse_string_expression(&mut RevsetDiagnostics::new(), &pattern).map_err(
                    |error| {
                        JayError::internal(format!(
                            "Invalid remotes.{}.auto-track-bookmarks: {error}",
                            remote.as_symbol()
                        ))
                    },
                )?;
            Ok((remote, expression.to_matcher()))
        })
        .collect()
}
