use std::collections::HashSet;

use jj_lib::backend::CommitId;
use jj_lib::object_id::ObjectId as _;
use jj_lib::repo::Repo as _;
use jj_lib::rewrite::MoveCommitsTarget;

use super::Repo;
use super::support::block_on_result;
use crate::types::*;

impl Repo {
    /// Replace the parents of `rev`, keeping its own diff and moving its descendants along, like `jj rebase -s rev -d p1 -d p2 …`. Returns the commit id of `rev` afterwards.
    pub fn set_parents(&self, rev: &str, parent_revs: &[String]) -> JayResult<String> {
        let _write = self.write_guard()?;
        if parent_revs.is_empty() {
            return Err(JayError::internal("A change needs at least one parent"));
        }
        let mut targets = vec![rev.to_owned()];
        targets.extend_from_slice(parent_revs);
        let (repo, mut commits) = self.snapshot_and_follow_commits(&targets)?;
        let parents = commits.split_off(1);
        let commit = commits.remove(0);

        let parent_ids: Vec<CommitId> = parents.iter().map(|parent| parent.id().clone()).collect();
        let mut distinct = HashSet::new();
        if !parent_ids.iter().all(|id| distinct.insert(id)) {
            return Err(JayError::internal("Parents must be distinct changes"));
        }
        if commit.parent_ids() == parent_ids.as_slice() {
            return Ok(commit.id().hex());
        }
        self.ensure_commit_mutable(&repo, &commit, rev)?;
        // Descendants follow the commit, so a parent at or below it forms a cycle that jj-lib panics on.
        for (parent, parent_rev) in parents.iter().zip(parent_revs) {
            if block_on_result(
                "set parents",
                repo.index().is_ancestor(commit.id(), parent.id()),
            )? {
                return Err(JayError::internal(format!(
                    "Cannot make {parent_rev} a parent of {rev}: it is the same change or one of its descendants"
                )));
            }
        }

        self.move_onto(
            &repo,
            MoveCommitsTarget::Roots(vec![commit.id().clone()]),
            parent_ids,
            &commit,
        )
    }
}
