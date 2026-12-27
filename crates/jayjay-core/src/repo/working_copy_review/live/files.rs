use super::super::changes::title;
use super::{LiveReview, WorkingCopyReview};
use crate::repo::review_snapshot::review_text_pair;
use crate::review_view::{FileKind, FileProjection, ReviewBundle, ReviewFile};
use jayjay_primitives::{DiffProjectionMode, HunkType, JayResult, ReviewFileRollup};
use std::collections::HashSet;
use std::path::Path;

impl LiveReview {
    pub(super) fn load(&mut self, index: usize) -> JayResult<()> {
        if self.loaded.contains_key(&index) {
            return Ok(());
        }
        let hunk = self.review.load_file(&self.file(index)?.path)?;
        let groupable = review_text_pair(&hunk).is_some();
        let text = |side: &Option<String>| side.clone().unwrap_or_default();
        let (source, projected) = match &hunk.projection {
            None => ((text(&hunk.old.content), text(&hunk.new.content)), None),
            Some(projection) if projection.mode == DiffProjectionMode::Raw => (
                (text(&hunk.old.content), text(&hunk.new.content)),
                Some(FileProjection::fallback(projection.clone())),
            ),
            Some(projection) => {
                let raw = self
                    .review
                    .repo
                    .raw_review_hunk(self.review.commit_id(), self.file(index)?)?;
                let projected = FileProjection::new(
                    projection.clone(),
                    hunk.old.content.clone(),
                    hunk.new.content.clone(),
                );
                (
                    (
                        raw.old.content.unwrap_or_default(),
                        raw.new.content.unwrap_or_default(),
                    ),
                    Some(projected),
                )
            }
        };
        self.view.load_prepared(
            index,
            hunk.review_identity.clone(),
            source,
            projected,
            groupable,
        );
        self.loaded.insert(index, hunk);
        Ok(())
    }

    /// Notes are placed, and changed marks rechecked, against content; every other file waits until it is shown.
    pub(super) fn load_annotated(&mut self) {
        let change_id = self.review.change_id();
        let noted: HashSet<String> = self
            .store
            .list_notes(change_id, true)
            .into_iter()
            .map(|note| note.path)
            .collect();
        let pending: Vec<usize> = self
            .review
            .files()
            .iter()
            .enumerate()
            .filter(|(index, _)| !self.loaded.contains_key(index))
            .filter(|(_, file)| {
                noted.contains(&file.path)
                    || file
                        .old_path
                        .as_ref()
                        .is_some_and(|old| noted.contains(old))
                    || self
                        .store
                        .file_review_state(change_id, &file.path, &file.review_identity, None)
                        .rollup()
                        == ReviewFileRollup::ChangedSinceReview
            })
            .map(|(index, _)| index)
            .collect();
        for index in pending {
            // Opening the file reports the error; its notes stay unplaced until then.
            let _ = self.load(index);
        }
    }
}

impl WorkingCopyReview {
    pub(super) fn bundle(&self, path: &Path) -> JayResult<ReviewBundle> {
        let info = &self.detail.info;
        let description = info
            .description
            .split_once('\n')
            .map_or("", |(_, rest)| rest);
        let stats = self.repo.review_file_stats(self.commit_id())?;
        let trees = self.repo.commit_tree_pair(self.commit_id())?;
        let files = self
            .files()
            .iter()
            .map(|file| {
                let (added, removed) = stats.get(&file.path).copied().unwrap_or_default();
                let modes = trees.mode_change(file)?;
                Ok(ReviewFile {
                    path: file.path.clone(),
                    old_path: file.old_path.clone(),
                    review_identity: file.review_identity.clone(),
                    mark_identity: None,
                    before: None,
                    after: None,
                    kind: Some(match file.hunk_type {
                        HunkType::Added => FileKind::Added,
                        HunkType::Modified => FileKind::Modified,
                        HunkType::Removed => FileKind::Removed,
                        HunkType::Renamed => FileKind::Renamed,
                        HunkType::Copied => FileKind::Copied,
                    }),
                    added: Some(added),
                    removed: Some(removed),
                    binary: false,
                    old_mode: modes.map(|(old, _)| old.to_owned()),
                    new_mode: modes.map(|(_, new)| new.to_owned()),
                    projected: None,
                    groupable: true,
                })
            })
            .collect::<JayResult<_>>()?;
        Ok(ReviewBundle {
            schema_version: 1,
            repository_id: path.to_string_lossy().into_owned(),
            change_id: info.change_id.id.clone(),
            change_id_prefix: Some(info.change_id.short_len as usize),
            title: title(info),
            timestamp_millis: Some(info.author.timestamp_millis),
            description: description.trim().to_owned(),
            author: info.author.name.clone(),
            author_email: info.author.email.clone(),
            files,
        })
    }
}
