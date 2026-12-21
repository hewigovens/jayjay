use std::sync::Arc;

use jj_lib::commit::Commit as JjCommit;
use jj_lib::hex_util::encode_reverse_hex;
use jj_lib::index::ResolvedChangeTargets;
use jj_lib::object_id::ObjectId;
use jj_lib::repo::{ReadonlyRepo, Repo as _};

use super::super::Repo;
use super::super::immutability::Immutability;
use super::super::support::{block_on_result, short_change_id, short_commit_id};
use super::CommitRefNames;
use super::co_authors::{co_authors, commit_author};
use crate::types::*;

impl Repo {
    #[cfg_attr(feature = "hotpath", hotpath::measure(impl_type = "Repo"))]
    pub(crate) fn commit_to_change_info(
        &self,
        repo: &Arc<ReadonlyRepo>,
        commit: &JjCommit,
        immutability: &Immutability<'_>,
    ) -> JayResult<ChangeInfo> {
        let change_id = short_change_id(&**repo, commit);
        let bookmarks = self.commit_bookmarks(repo).names(commit.id());
        let tags = self
            .commit_tags_cache
            .get_or_init(repo, || CommitRefNames::from_refs(repo.view().local_tags()))
            .names(commit.id());
        let working_copy_commit_id = repo.view().get_wc_commit_id(self.workspace_name.as_ref());
        let is_working_copy = working_copy_commit_id.is_some_and(|id| id == commit.id());
        let workspaces: Vec<String> = repo
            .view()
            .workspaces_for_wc_commit_id(commit.id())
            .into_iter()
            .filter(|name| **name != *self.workspace_name)
            .map(|name| name.as_str().to_owned())
            .collect();
        let has_conflict = commit.has_conflict();
        let is_empty = self.commit_emptiness.is_empty(repo, commit);
        let versions = Self::change_versions(repo, commit)?;
        let is_hidden = !versions
            .as_ref()
            .is_some_and(|versions| versions.has_visible(commit.id()));
        // Mutations follow a hidden commit to its visible successor, so one started from a hidden row would change another row.
        let is_immutable = is_hidden || immutability.is_immutable(commit.id());
        let has_immutable_parent = commit
            .parent_ids()
            .first()
            .is_some_and(|parent| immutability.is_immutable(parent));
        let has_children = !repo.view().heads().contains(commit.id());
        let discardable_working_copy = is_working_copy
            && is_empty
            && commit.description().is_empty()
            && bookmarks.is_empty()
            && tags.is_empty()
            && workspaces.is_empty()
            && !has_children
            && !repo.view().all_remote_bookmarks().any(|(_, remote_ref)| {
                remote_ref.target.present_adds().any(|id| id == commit.id())
            });
        let new_change = NewChangeEligibility {
            on_top: !is_hidden && !discardable_working_copy,
            before: !is_immutable,
            after: !is_hidden && has_children && !immutability.has_immutable_child(commit.id()),
        };
        Ok(ChangeInfo {
            change_id,
            commit_id: short_commit_id(&**repo, commit),
            description: commit.description().to_owned(),
            author: commit_author(commit.author()),
            co_authors: co_authors(commit),
            committed_at_millis: commit_author(commit.committer()).timestamp_millis,
            parents: commit.parent_ids().iter().map(|id| id.hex()).collect(),
            bookmarks,
            tags,
            workspaces,
            is_working_copy,
            has_conflict,
            is_empty,
            is_immutable,
            is_divergent: versions.is_some_and(|versions| versions.is_divergent()),
            is_hidden,
            has_immutable_parent,
            new_change,
        })
    }

    // A revset can hide every other version, including the one that saved local edits during Update Workspace.
    pub(crate) fn is_divergent(repo: &ReadonlyRepo, commit: &JjCommit) -> JayResult<bool> {
        Ok(Self::change_versions(repo, commit)?.is_some_and(|versions| versions.is_divergent()))
    }

    fn change_versions(
        repo: &ReadonlyRepo,
        commit: &JjCommit,
    ) -> JayResult<Option<ResolvedChangeTargets>> {
        block_on_result(
            "resolve change versions",
            repo.resolve_change_id(commit.change_id()),
        )
    }

    pub(crate) fn should_include_in_log(
        &self,
        repo: &Arc<ReadonlyRepo>,
        commit: &JjCommit,
    ) -> bool {
        let change_id = encode_reverse_hex(commit.change_id().as_bytes());
        let commit_id = commit.id().hex();
        let description = commit.description().trim();
        let has_bookmarks = self.commit_bookmarks(repo).contains(commit.id());
        let working_copy_commit_id = repo.view().get_wc_commit_id(self.workspace_name.as_ref());
        let is_working_copy = working_copy_commit_id.is_some_and(|id| id == commit.id());

        if !is_working_copy && description.is_empty() && !has_bookmarks {
            let all_zero_commit = commit_id.chars().all(|c| c == '0');
            let all_z_change = change_id.chars().all(|c| c == 'z');
            let no_parents = commit.parent_ids().is_empty();
            if all_zero_commit || all_z_change || no_parents {
                return false;
            }
        }

        true
    }

    pub(crate) fn commit_bookmarks(&self, repo: &Arc<ReadonlyRepo>) -> Arc<CommitRefNames> {
        self.commit_bookmarks_cache.get_or_init(repo, || {
            CommitRefNames::from_refs(repo.view().local_bookmarks())
        })
    }
}
