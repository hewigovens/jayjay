use std::collections::HashMap;
use std::path::Path;

use jayjay_primitives::{DiffHunk, JayError, JayResult};
use serde_json::json;

use super::super::Repo;
use super::WorkingCopyReview;
use crate::repo::review_snapshot::raw_text_pair;
use crate::review_view::render_diff;

impl WorkingCopyReview {
    /// Editors can inspect immutable history here without opening a writable review.
    pub(crate) fn render_recorded_diff(
        path: &Path,
        revision: &str,
        index: usize,
        split: bool,
        files: bool,
    ) -> JayResult<String> {
        let repo = Self::load_repository(path)?;
        let detail = repo.show_summary(revision)?;
        let count = detail.diff.len();
        if count == 0 {
            return Err(JayError::review("No changes in the recorded snapshot"));
        }
        let head = &detail.info.commit_id.id;
        if files {
            let stats = repo.review_file_stats(head)?;
            let entries: Vec<_> = detail
                .diff
                .iter()
                .map(|item| {
                    let (added, removed) = stats.get(&item.path).copied().unwrap_or_default();
                    json!({
                        "path": item.path,
                        "status": item.hunk_type,
                        "added": added,
                        "removed": removed,
                    })
                })
                .collect();
            let list = json!({ "head": head, "files": entries });
            return Ok(format!("{list}\n"));
        }
        let index = index % count;
        let file = &detail.diff[index];
        let hunk = repo.raw_review_hunk(head, file)?;
        let (old, new) =
            raw_text_pair(&hunk).ok_or_else(|| JayError::review("No text diff for this file"))?;
        if old.len() + new.len() > 500_000 {
            return Err(JayError::review("Choose a smaller text file"));
        }
        let mut view = render_diff(&file.path, old, new, false, false, split, false);
        view["file"] = file.path.as_str().into();
        view["head"] = head.as_str().into();
        view["count"] = count.into();
        view["index"] = index.into();
        Ok(format!("{view}\n"))
    }
}

impl Repo {
    pub(super) fn review_file_stats(&self, head: &str) -> JayResult<HashMap<String, (u32, u32)>> {
        Ok(self
            .diff_file_stats(head, false)?
            .into_iter()
            .map(|stat| (stat.path, (stat.insertions, stat.deletions)))
            .collect())
    }

    pub(super) fn raw_review_hunk(&self, head: &str, file: &DiffHunk) -> JayResult<DiffHunk> {
        match file.moved_from() {
            Some(old) => self.show_file_rename_raw(head, old, &file.path),
            None => self.show_file_raw(head, &file.path),
        }
    }
}
