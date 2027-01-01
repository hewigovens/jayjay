use std::path::Path;

use jayjay_primitives::{ChangeInfo, JayResult};
use serde::Serialize;

use super::session::WorkingCopyReview;
use crate::revset::build_default_revset;

/// Deep enough for any stack, and a bound for a repository whose whole history is mutable.
const DEPTH: u32 = 100;

/// A change that can be reviewed with marks and notes, as a picker lists it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewableChange {
    change_id: String,
    change_id_prefix: usize,
    title: String,
    bookmarks: Vec<String>,
    working_copy: bool,
}

impl ReviewableChange {
    /// `@` first, then the rest in graph order, without snapshotting.
    pub fn list(path: &Path) -> JayResult<Vec<Self>> {
        let mut changes: Vec<ChangeInfo> = WorkingCopyReview::load_repository(path)?
            .log_graph(&build_default_revset(DEPTH))?
            .into_iter()
            .map(|entry| entry.change)
            .filter(ChangeInfo::accepts_review_marks)
            .collect();
        changes.sort_by_key(|change| !change.is_working_copy);
        Ok(changes.into_iter().map(Self::from).collect())
    }
}

impl From<ChangeInfo> for ReviewableChange {
    fn from(change: ChangeInfo) -> Self {
        Self {
            title: title(&change),
            change_id: change.change_id.id,
            change_id_prefix: change.change_id.short_len as usize,
            bookmarks: change.bookmarks,
            working_copy: change.is_working_copy,
        }
    }
}

pub(super) fn title(change: &ChangeInfo) -> String {
    match change.description.lines().next().map(str::trim) {
        None | Some("") => jayjay_i18n::repo::no_description_placeholder(),
        Some(title) => title.to_owned(),
    }
}
