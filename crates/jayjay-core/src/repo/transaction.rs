use std::sync::Arc;

use jj_lib::commit::Commit;
use jj_lib::merged_tree::MergedTree;
use jj_lib::op_store::RefTarget;
use jj_lib::ref_name::RefName;
use jj_lib::repo::{MutableRepo, ReadonlyRepo, Repo as _};
use jj_lib::transaction::Transaction;

use super::Repo;
use super::support::block_on_result;
use crate::types::*;

impl Repo {
    pub(crate) fn load_parent_tree(
        &self,
        repo: &Arc<ReadonlyRepo>,
        commit: &Commit,
        context: &str,
    ) -> JayResult<MergedTree> {
        block_on_result(context, commit.parent_tree(repo.index()))
    }

    pub(crate) fn with_repo_transaction<F>(
        &self,
        description: &str,
        rebase_descendants: bool,
        update: F,
    ) -> JayResult<()>
    where
        F: FnOnce(&Arc<ReadonlyRepo>, &mut MutableRepo) -> JayResult<()>,
    {
        let repo = self.get_repo();
        let mut tx = repo.start_transaction();
        update(&repo, tx.repo_mut())?;
        if rebase_descendants {
            self.commit_transaction_rebase(tx, description)
        } else {
            self.commit_transaction(tx, description)
        }
    }

    pub(crate) fn with_existing_commit_transaction<F>(
        &self,
        repo: Arc<ReadonlyRepo>,
        commit: Commit,
        description: &str,
        rebase_descendants: bool,
        update: F,
    ) -> JayResult<()>
    where
        F: FnOnce(&Arc<ReadonlyRepo>, &Commit, &mut MutableRepo) -> JayResult<()>,
    {
        let mut tx = repo.start_transaction();
        update(&repo, &commit, tx.repo_mut())?;
        if rebase_descendants {
            self.commit_transaction_rebase(tx, description)
        } else {
            self.commit_transaction(tx, description)
        }
    }

    pub(crate) fn with_resolved_commit_transaction<F>(
        &self,
        rev: &str,
        description: &str,
        rebase_descendants: bool,
        update: F,
    ) -> JayResult<()>
    where
        F: FnOnce(&Arc<ReadonlyRepo>, &Commit, &mut MutableRepo) -> JayResult<()>,
    {
        let repo = self.get_repo();
        let commit = self.resolve_current_commit(&repo, rev)?;
        self.with_existing_commit_transaction(repo, commit, description, rebase_descendants, update)
    }

    pub(super) fn prepare_describe(
        &self,
        repo: &Arc<ReadonlyRepo>,
        commit: &Commit,
        rev: &str,
        message: &str,
    ) -> JayResult<Transaction> {
        self.ensure_commit_mutable(repo, commit, rev)?;
        let mut tx = repo.start_transaction();
        block_on_result("describe", async {
            tx.repo_mut()
                .rewrite_commit(commit)
                .await
                .set_description(message)
                .write()
                .await
        })?;
        block_on_result("rebase descendants", tx.repo_mut().rebase_descendants())?;
        Ok(tx)
    }

    pub(crate) fn rewrite_commit_tree(
        &self,
        repo_mut: &mut MutableRepo,
        commit: &Commit,
        tree: MergedTree,
        context: &str,
    ) -> JayResult<()> {
        let write = async {
            repo_mut
                .rewrite_commit(commit)
                .await
                .set_tree(tree)
                .write()
                .await
        };
        block_on_result(context, write)?;
        Ok(())
    }

    pub(crate) fn rewrite_existing_commit_with_tree<F>(
        &self,
        repo: Arc<ReadonlyRepo>,
        commit: Commit,
        description: &str,
        rebase_descendants: bool,
        rewrite_context: &str,
        build_tree: F,
    ) -> JayResult<()>
    where
        F: FnOnce(&Arc<ReadonlyRepo>, &Commit) -> JayResult<MergedTree>,
    {
        let tree = build_tree(&repo, &commit)?;
        self.with_existing_commit_transaction(
            repo,
            commit,
            description,
            rebase_descendants,
            move |_, commit, repo_mut| {
                self.rewrite_commit_tree(repo_mut, commit, tree, rewrite_context)
            },
        )
    }

    pub(crate) fn edit_working_copy_commit(
        &self,
        repo_mut: &mut MutableRepo,
        commit: &Commit,
        context: &str,
    ) -> JayResult<()> {
        let edit = repo_mut.edit(self.workspace_name.clone(), commit);
        block_on_result(context, edit)?;
        Ok(())
    }

    pub(crate) fn set_bookmark_target(
        &self,
        repo_mut: &mut MutableRepo,
        name: &str,
        target: RefTarget,
    ) {
        repo_mut.set_local_bookmark_target(RefName::new(name), target);
    }
}
