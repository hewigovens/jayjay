mod notes;

use std::io;
use std::path::Path;

use jayjay_primitives::{ChangeDetail, DiffHunk, JayError, JayResult, ReviewMarkSource};
use jayjay_review::ReviewStore;
use jj_diff::ReviewFileSnapshot;
use jj_lib::object_id::ObjectId;

use super::super::Repo;
use super::super::review_snapshot::{
    review_display_group_map_from_hunk, review_snapshot_from_hunk,
};
use super::models::{WorkingCopyReviewFile, WorkingCopyReviewMark, WorkingCopyReviewStatus};

/// A pinned view of a mutable change, @ by default, that neither snapshots files nor reconciles operation heads.
pub struct WorkingCopyReview {
    pub(super) repo: Repo,
    pub(super) detail: ChangeDetail,
    rev: String,
}

impl WorkingCopyReview {
    pub fn open(path: &Path) -> JayResult<Self> {
        Self::pin(Self::load_repository(path)?, "@")
    }

    /// Writes are keyed by this change and refused once it is rewritten; revsets are refused.
    pub fn open_change(path: &Path, change_id: &str) -> JayResult<Self> {
        if change_id.is_empty() || !change_id.chars().all(|c| c.is_ascii_lowercase()) {
            return Err(JayError::review("Name the change by its change id"));
        }
        let repo = Self::load_repository(path)?;
        let rev = format!("change_id({change_id})");
        match repo.log(&rev)?.as_slice() {
            [] => {
                return Err(JayError::review(
                    "This change no longer exists; it may have been abandoned or squashed",
                ));
            }
            [_] => {}
            _ => {
                return Err(JayError::review(
                    "This change is divergent; resolve its versions before reviewing it",
                ));
            }
        }
        let mut review = Self::pin(repo, &rev)?;
        review.rev = format!("change_id({})", review.change_id());
        Ok(review)
    }

    fn pin(repo: Repo, rev: &str) -> JayResult<Self> {
        let detail = repo.show_summary(rev)?;
        if detail.info.is_immutable {
            return Err(JayError::review("Immutable changes are read-only"));
        }
        Ok(Self {
            repo,
            detail,
            rev: rev.to_owned(),
        })
    }

    pub(super) fn load_repository(path: &Path) -> JayResult<Repo> {
        Repo::open_at_single_op_head(path)?.ok_or_else(|| {
            JayError::review("Concurrent repository operations; retry after they are reconciled")
        })
    }

    pub fn commit_id(&self) -> &str {
        &self.detail.info.commit_id.id
    }

    pub fn change_id(&self) -> &str {
        &self.detail.info.change_id.id
    }

    pub fn files(&self) -> &[DiffHunk] {
        &self.detail.diff
    }

    pub fn load_file(&self, path: &str) -> JayResult<DiffHunk> {
        self.repo
            .load_listed_review_hunk(self.commit_id(), self.listed(path)?)
    }

    #[cfg(feature = "review-server")]
    /// The file's text in this change, or `None` when this change is `@`, whose files are on disk.
    pub(super) fn source(&self, path: &str) -> JayResult<Option<String>> {
        if self.rev == "@"
            || Self::load_repository(self.repo.path())?
                .log("@")?
                .iter()
                .any(|info| info.change_id.id == self.change_id())
        {
            return Ok(None);
        }
        if self.listed(path)?.hunk_type == jayjay_primitives::HunkType::Removed {
            return Err(JayError::review(format!("This change removes {path}")));
        }
        self.repo.file_content(self.commit_id(), path).map(Some)
    }

    fn listed(&self, path: &str) -> JayResult<&DiffHunk> {
        self.files()
            .iter()
            .find(|file| file.path == path)
            .ok_or_else(|| JayError::review(format!("{path} is not part of this change's diff")))
    }

    pub fn status(
        &self,
        store: &ReviewStore,
        ignore_whitespace: bool,
    ) -> JayResult<WorkingCopyReviewStatus> {
        let agent_paths = store.paths_owned_by(self.change_id(), ReviewMarkSource::Agent);
        let files = self
            .files()
            .iter()
            .map(|listed| self.file_status(store, listed, ignore_whitespace, &agent_paths))
            .collect::<JayResult<Vec<_>>>()?;
        Ok(WorkingCopyReviewStatus {
            change: self.detail.info.clone(),
            files,
        })
    }

    fn file_status(
        &self,
        store: &ReviewStore,
        listed: &DiffHunk,
        ignore_whitespace: bool,
        agent_paths: &[String],
    ) -> JayResult<WorkingCopyReviewFile> {
        let diff = self
            .repo
            .load_listed_review_hunk(self.commit_id(), listed)?;
        let snapshot = review_snapshot_from_hunk(&diff);
        let display_groups = review_display_group_map_from_hunk(&diff, ignore_whitespace);
        let state = store.file_review_state(
            self.change_id(),
            &diff.path,
            &diff.review_identity,
            Some(&snapshot),
        );
        let group_states = store.display_hunk_states(
            self.change_id(),
            &diff.path,
            &diff.review_identity,
            &snapshot,
            &display_groups,
        );
        let source = if agent_paths.contains(&diff.path) {
            ReviewMarkSource::Agent
        } else {
            ReviewMarkSource::User
        };
        Ok(WorkingCopyReviewFile {
            diff,
            rollup: state.rollup(),
            source,
            snapshot,
            display_groups,
            group_states,
        })
    }

    pub fn set_reviewed(
        &self,
        store: &mut ReviewStore,
        mark: &WorkingCopyReviewMark,
    ) -> JayResult<()> {
        self.set_all_reviewed(store, std::slice::from_ref(mark))
    }

    /// Applies every mark in one store transaction, or none of them.
    pub fn set_all_reviewed(
        &self,
        store: &mut ReviewStore,
        marks: &[WorkingCopyReviewMark],
    ) -> JayResult<()> {
        let prepared = marks
            .iter()
            .map(|mark| self.prepare_mark(mark))
            .collect::<JayResult<Vec<_>>>()?;
        self.ensure_unchanged(self.commit_id())?;
        store
            .transaction(|store| {
                for (mark, (hunk, snapshot, indices)) in marks.iter().zip(&prepared) {
                    self.apply_mark(store, mark, hunk, snapshot, indices.as_deref())?;
                }
                Ok(())
            })
            .map_err(|error| JayError::review(format!("Could not save review marks: {error}")))
    }

    fn prepare_mark(
        &self,
        mark: &WorkingCopyReviewMark,
    ) -> JayResult<(DiffHunk, ReviewFileSnapshot, Option<Vec<u32>>)> {
        if mark.expected_commit != self.commit_id() {
            return Err(JayError::review(
                "Expected commit does not match the inspected review",
            ));
        }
        let hunk = self.load_file(&mark.path)?;
        if hunk.review_identity.is_empty() {
            return Err(JayError::review("This file cannot carry review marks"));
        }
        let snapshot = review_snapshot_from_hunk(&hunk);
        let indices = mark
            .display_group
            .map(|group| {
                review_display_group_map_from_hunk(&hunk, mark.ignore_whitespace)
                    .into_iter()
                    .nth(group as usize)
                    .filter(|indices| !indices.is_empty())
                    .ok_or_else(|| JayError::review("Unknown review group; refresh the diff"))
            })
            .transpose()?;
        Ok((hunk, snapshot, indices))
    }

    fn apply_mark(
        &self,
        store: &mut ReviewStore,
        mark: &WorkingCopyReviewMark,
        hunk: &DiffHunk,
        snapshot: &ReviewFileSnapshot,
        indices: Option<&[u32]>,
    ) -> io::Result<()> {
        let (change_id, path, identity) = (self.change_id(), &mark.path, &hunk.review_identity);
        match (indices, mark.reviewed) {
            (Some(indices), true) => store.mark_groups_reviewed_as(
                change_id,
                path,
                identity,
                snapshot,
                indices,
                ReviewMarkSource::User,
            ),
            (Some(indices), false) => {
                for &index in indices {
                    store.mark_hunk_unreviewed_snapshot(change_id, path, identity, snapshot, index);
                }
                Ok(())
            }
            (None, true) => store.mark_reviewed_as(
                change_id,
                path,
                identity,
                Some(snapshot),
                ReviewMarkSource::User,
            ),
            (None, false) => {
                store.mark_unreviewed(change_id, path);
                Ok(())
            }
        }
    }

    // Checked before taking the store lock so slow repository loads never block other store readers or writers; a rewrite after this check still reconciles as changed since review.
    fn ensure_unchanged(&self, expected_commit: &str) -> JayResult<()> {
        let current = Self::load_repository(self.repo.path())?;
        let current_commit = current
            .resolve_commit(&current.get_repo(), &self.rev)?
            .id()
            .hex();
        if current_commit != expected_commit {
            return Err(JayError::review(format!(
                "{} changed since inspection (expected {expected_commit}, current {current_commit}); refresh before marking",
                if self.rev == "@" {
                    "Working copy"
                } else {
                    "The change"
                }
            )));
        }
        Ok(())
    }
}
