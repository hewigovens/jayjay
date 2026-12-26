use jayjay_primitives::{ReviewFileRollup, ReviewFileState, ReviewGroupState, ReviewMarkSource};
use jj_diff::{ReviewFileSnapshot, ReviewGroupFingerprint};

use super::ReviewFileMarks;
use crate::file_state::{display_group_states, reconcile};
use crate::store::{ReviewEntryState, ReviewStore, key};

impl ReviewStore {
    pub(crate) fn file_state(
        &self,
        change_id: &str,
        path: &str,
        identity: &str,
        current: Option<&[ReviewGroupFingerprint]>,
    ) -> ReviewFileState {
        let k = key(change_id, path);
        reconcile(self.state.reviewed.get(&k), identity, current)
    }

    pub fn file_review_state(
        &self,
        change_id: &str,
        path: &str,
        identity: &str,
        snapshot: Option<&ReviewFileSnapshot>,
    ) -> ReviewFileState {
        self.file_state(
            change_id,
            path,
            identity,
            snapshot.map(|snapshot| snapshot.fingerprints.as_slice()),
        )
    }

    pub fn file_marks(
        &self,
        change_id: &str,
        path: &str,
        identity: &str,
        snapshot: Option<&ReviewFileSnapshot>,
    ) -> ReviewFileMarks {
        let mut marks = ReviewFileMarks::from_state(
            &self.file_review_state(change_id, path, identity, snapshot),
        );
        if snapshot.is_none()
            && marks.group_states.is_empty()
            && let Some(entry) = self.state.reviewed.get(&key(change_id, path))
            && entry.identity == identity
        {
            match &entry.state {
                ReviewEntryState::File => marks.file_marked = true,
                ReviewEntryState::Hunks { indices } if marks.hunks.is_empty() => {
                    marks.hunks = indices.clone();
                }
                ReviewEntryState::Hunks { .. } | ReviewEntryState::Groups { .. } => {}
            }
        }
        marks
    }

    /// A file with both a person's and an agent's groups is listed for both sources.
    pub fn paths_owned_by(&self, change_id: &str, source: ReviewMarkSource) -> Vec<String> {
        let prefix = format!("{change_id}|");
        let mut paths: Vec<String> = self
            .state
            .reviewed
            .iter()
            .filter(|(_, entry)| entry.owned_by(source))
            .filter_map(|(k, _)| k.strip_prefix(&prefix).map(str::to_owned))
            .collect();
        paths.sort();
        paths
    }

    pub fn reviewed_paths(
        &self,
        change_id: &str,
        paths: &[String],
        identities: &[String],
    ) -> Vec<String> {
        paths
            .iter()
            .zip(identities)
            .filter(|(path, identity)| self.is_reviewed(change_id, path, identity))
            .map(|(path, _)| path.clone())
            .collect()
    }

    pub fn is_reviewed(&self, change_id: &str, path: &str, identity: &str) -> bool {
        self.file_review_state(change_id, path, identity, None)
            .is_fully_reviewed()
    }

    /// Only a stored mark needs a snapshot to reconcile against the current diff.
    pub fn file_rollup<'a>(
        &self,
        change_id: &str,
        path: &str,
        identity: &str,
        snapshot: impl FnOnce() -> Option<&'a ReviewFileSnapshot>,
    ) -> ReviewFileRollup {
        let Some(entry) = self.state.reviewed.get(&key(change_id, path)) else {
            return ReviewFileRollup::Unreviewed;
        };
        reconcile(
            Some(entry),
            identity,
            snapshot().map(|s| s.fingerprints.as_slice()),
        )
        .rollup()
    }

    pub fn file_rollups(
        &self,
        change_id: &str,
        paths: &[String],
        identities: &[String],
        snapshots: &[Option<ReviewFileSnapshot>],
    ) -> Vec<ReviewFileRollup> {
        paths
            .iter()
            .zip(identities)
            .enumerate()
            .map(|(index, (path, identity))| {
                self.file_rollup(change_id, path, identity, || {
                    snapshots.get(index).and_then(Option::as_ref)
                })
            })
            .collect()
    }

    pub fn display_hunk_states(
        &self,
        change_id: &str,
        path: &str,
        identity: &str,
        snapshot: &ReviewFileSnapshot,
        mapping: &[Vec<u32>],
    ) -> Vec<ReviewGroupState> {
        display_group_states(
            &self.file_review_state(change_id, path, identity, Some(snapshot)),
            mapping,
        )
    }

    pub fn is_hunk_reviewed(
        &self,
        change_id: &str,
        path: &str,
        identity: &str,
        hunk_idx: u32,
    ) -> bool {
        self.file_marks(change_id, path, identity, None)
            .is_hunk_reviewed(hunk_idx)
    }

    pub(super) fn hunk_state(
        &self,
        change_id: &str,
        path: &str,
        identity: &str,
        snapshot: &ReviewFileSnapshot,
        hunk_idx: u32,
    ) -> ReviewGroupState {
        self.file_review_state(change_id, path, identity, Some(snapshot))
            .state_at(hunk_idx)
    }
}
