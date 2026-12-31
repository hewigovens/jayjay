use std::sync::Arc;

use jayjay_core::diff::LineCount;
use jayjay_core::{ChangeInfo, DiffHunk, GraphEntry};

use super::selection::DagDragSelection;
use crate::diff::file_status;

#[derive(Clone)]
pub struct MoveFilesPayload {
    pub(crate) source_commit_id: String,
    pub(crate) source_rev: String,
    pub(crate) paths: Vec<String>,
    pub(crate) file_count: usize,
    pub(crate) single_name: Option<String>,
}

impl MoveFilesPayload {
    pub(crate) fn basename(path: &str) -> String {
        path.rsplit('/').next().unwrap_or(path).to_owned()
    }

    pub(crate) fn from_hunks(
        source_commit_id: String,
        source_rev: String,
        hunks: &[&DiffHunk],
    ) -> Option<Arc<Self>> {
        if hunks.is_empty() || hunks.iter().any(|hunk| file_status::is_submodule(hunk)) {
            return None;
        }
        let file_count = hunks.len();
        let single_name = (file_count == 1).then(|| Self::basename(&hunks[0].path));
        let paths = hunks
            .iter()
            .flat_map(|hunk| hunk.changed_paths().map(str::to_owned))
            .collect();
        Some(Arc::new(Self {
            source_commit_id,
            source_rev,
            paths,
            file_count,
            single_name,
        }))
    }
}

#[derive(Clone)]
pub(crate) enum DagDrag {
    WorkingCopy,
    Bookmark {
        name: String,
        conflicted: bool,
    },
    Change {
        source_ix: usize,
        entries: Arc<Vec<GraphEntry>>,
        selection: Option<Arc<DagDragSelection>>,
    },
    Files(Arc<MoveFilesPayload>),
    DiffSelection {
        source_commit_id: String,
        line_count: LineCount,
    },
}

impl DagDrag {
    pub(crate) fn can_move_into(change: &ChangeInfo, source_commit_id: &str) -> bool {
        !change.is_immutable && change.commit_id.id != source_commit_id
    }

    pub(crate) fn for_change(
        ix: usize,
        entries: &Arc<Vec<GraphEntry>>,
        selection: Option<Arc<DagDragSelection>>,
    ) -> Option<Self> {
        (!entries.get(ix)?.change.is_immutable).then(|| Self::Change {
            source_ix: ix,
            entries: entries.clone(),
            selection,
        })
    }

    pub(crate) fn for_files(
        source_commit_id: String,
        source_rev: String,
        hunks: &[&DiffHunk],
    ) -> Option<Self> {
        MoveFilesPayload::from_hunks(source_commit_id, source_rev, hunks).map(Self::Files)
    }

    pub(super) fn selection(&self) -> Option<&DagDragSelection> {
        match self {
            Self::Change { selection, .. } => selection.as_deref(),
            _ => None,
        }
    }

    pub(super) fn source_label(&self) -> String {
        match (self.selection(), self.source_change()) {
            (Some(selection), _) => jayjay_i18n::repo::change_count(selection.commit_ids.len()),
            (None, Some(source)) => Self::label_for_change(source),
            (None, None) => String::new(),
        }
    }

    pub(super) fn source_change(&self) -> Option<&ChangeInfo> {
        match self {
            Self::Change {
                source_ix, entries, ..
            } => entries.get(*source_ix).map(|entry| &entry.change),
            _ => None,
        }
    }

    pub(crate) fn label_for_change(change: &ChangeInfo) -> String {
        change
            .bookmarks
            .first()
            .filter(|bookmark| !bookmark.is_empty())
            .cloned()
            .or_else(|| {
                change
                    .description
                    .lines()
                    .next()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .map(str::to_owned)
            })
            .or_else(|| change.is_working_copy.then(|| "@".to_owned()))
            .unwrap_or_else(|| change.change_id.prefix(8))
    }

    /// Tints the row as a refusal, so a drop on an immutable change does not look ignored.
    pub(crate) fn is_refused_by(&self, change: &ChangeInfo) -> bool {
        change.is_immutable
            && matches!(
                self,
                Self::WorkingCopy | Self::Files(_) | Self::DiffSelection { .. }
            )
    }

    pub(crate) fn can_drop_on(&self, change: &ChangeInfo) -> bool {
        if change.is_hidden() {
            return false;
        }
        match self {
            Self::WorkingCopy => !change.is_working_copy,
            Self::Bookmark { name, conflicted } => {
                *conflicted || !change.bookmarks.iter().any(|bookmark| bookmark == name)
            }
            Self::Change {
                selection: Some(selection),
                ..
            } => selection.targets.contains(change.commit_id.as_str()),
            Self::Change { entries, .. } => {
                let Some(source) = self.source_change() else {
                    return false;
                };
                jayjay_core::dag::can_rebase_onto(
                    entries,
                    source.commit_id.as_str(),
                    change.commit_id.as_str(),
                )
            }
            Self::Files(payload) => Self::can_move_into(change, &payload.source_commit_id),
            Self::DiffSelection {
                source_commit_id, ..
            } => Self::can_move_into(change, source_commit_id),
        }
    }
}
