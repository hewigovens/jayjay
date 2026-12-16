use std::sync::Arc;

use jj_lib::backend::CommitId;
use jj_lib::repo::ReadonlyRepo;
use jj_lib::revset::RevsetContainingFn;

use super::Repo;
use super::support::block_on;

/// Answers per commit, walking history only as far as the oldest commit asked about, so a graph refresh does not grow with the immutable history behind it.
pub(crate) struct Immutability<'a> {
    commits: Option<Box<RevsetContainingFn<'a>>>,
    parents: Option<Box<RevsetContainingFn<'a>>>,
}

impl Immutability<'_> {
    pub(crate) fn is_immutable(&self, id: &CommitId) -> bool {
        contains(self.commits.as_deref(), id)
    }

    pub(crate) fn has_immutable_child(&self, id: &CommitId) -> bool {
        contains(self.parents.as_deref(), id)
    }
}

fn contains(revset: Option<&RevsetContainingFn<'_>>, id: &CommitId) -> bool {
    revset.is_some_and(|contains| block_on(contains(id)).unwrap_or(false))
}

impl Repo {
    /// For display only: an invalid `immutable()` reads as nothing immutable so loading stays resilient, while mutation paths enforce it through `ensure_commit_mutable`.
    pub(crate) fn immutability<'a>(&self, repo: &'a Arc<ReadonlyRepo>) -> Immutability<'a> {
        let containing = |revset: &str| {
            self.evaluate_revset(repo, revset)
                .ok()
                .map(|revset| revset.containing_fn())
        };
        Immutability {
            commits: containing("immutable()"),
            parents: containing("parents(immutable())"),
        }
    }
}
