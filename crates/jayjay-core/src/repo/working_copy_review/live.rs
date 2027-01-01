mod files;
mod render;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use jayjay_primitives::{DiffHunk, DiffPreview, JayError, JayResult, NoteSide};
use jayjay_review::ReviewStore;
use serde::Deserialize;
use serde_json::Value;

use super::super::Repo;
use super::super::review_note_output::open_repo;
use super::models::{WorkingCopyReviewMark, WorkingCopyReviewNote};
use super::session::WorkingCopyReview;
use crate::review_view::{ReviewAction, ReviewSession};

#[derive(Clone, Copy, Default, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LiveReviewOptions {
    pub split: bool,
    pub ignore_whitespace: bool,
    pub show_all: bool,
    pub syntax_aware: bool,
}

#[derive(Deserialize)]
pub struct LiveReviewSelection {
    pub session: u64,
    pub file: usize,
    #[serde(default)]
    pub options: LiveReviewOptions,
    #[serde(default)]
    pub view: Option<String>,
}

/// A mutable change, `@` by default, as `@jayjay/review-web` renders it, over the shared review store; files load when first shown.
pub struct LiveReview {
    path: PathBuf,
    /// The full id of a change named by the client; without one the review follows `@`.
    change_id: Option<String>,
    review: WorkingCopyReview,
    view: ReviewSession,
    store: ReviewStore,
    loaded: HashMap<usize, DiffHunk>,
    session: u64,
    heads: Vec<String>,
    store_stamp: Option<(SystemTime, u64)>,
    sent_overview: Value,
    /// The operation heads at which this review could not be reopened.
    failed_heads: Option<Vec<String>>,
}

impl LiveReview {
    pub fn open(
        path: &Path,
        change_id: Option<&str>,
        session: u64,
        snapshot: bool,
    ) -> JayResult<Self> {
        if snapshot {
            open_repo(path)?;
        }
        let heads = Repo::op_head_ids(path)?;
        let review = open_review(path, change_id)?;
        let view = ReviewSession::new(review.bundle(path)?);
        let store_stamp = store_stamp();
        let store = ReviewStore::try_load()
            .map_err(|error| JayError::review(format!("Could not read review marks: {error}")))?;
        Ok(Self {
            path: path.to_owned(),
            change_id: change_id.map(|_| review.change_id().to_owned()),
            review,
            view,
            store,
            loaded: HashMap::new(),
            session,
            heads,
            store_stamp,
            sent_overview: Value::Null,
            failed_heads: None,
        })
    }

    /// Holds back `is_outdated` until the next operation, so a client that polls it does not retry a change that is gone.
    pub fn reopen_failed(&mut self) {
        self.failed_heads = Repo::op_head_ids(&self.path).ok();
    }

    /// Whether the change or the shared review state moved since this review opened; disk edits count only once snapshotted.
    pub fn is_outdated(&mut self, snapshot: bool) -> JayResult<bool> {
        if snapshot {
            open_repo(&self.path)?;
        }
        let heads = Repo::op_head_ids(&self.path)?;
        if let Some(failed) = &self.failed_heads {
            return Ok(heads.len() == 1 && heads != *failed);
        }
        if self.store_stamp != store_stamp() {
            return Ok(true);
        }
        if heads == self.heads {
            return Ok(false);
        }
        // Concurrent operations have no single `@` to show until jj reconciles them.
        if heads.len() != 1 {
            return Ok(false);
        }
        // Reopening reports why a change can no longer be reviewed.
        if !open_review(&self.path, self.change_id.as_deref())
            .is_ok_and(|current| current.commit_id() == self.review.commit_id())
        {
            return Ok(true);
        }
        self.heads = heads;
        Ok(false)
    }

    pub fn file_index(&self, path: &str) -> Option<usize> {
        self.review
            .files()
            .iter()
            .position(|file| file.path == path)
    }

    pub fn mutate(
        &mut self,
        selection: &LiveReviewSelection,
        action: ReviewAction,
    ) -> JayResult<Value> {
        self.ensure_session(selection.session)?;
        match action {
            ReviewAction::SetFiles { files, reviewed } => {
                let marks = files
                    .into_iter()
                    .map(|file| self.mark(file, None, false, reviewed))
                    .collect::<JayResult<Vec<_>>>()?;
                self.review.set_all_reviewed(&mut self.store, &marks)?;
            }
            ReviewAction::SetGroup {
                file,
                group,
                reviewed,
                ignore_whitespace,
            } => {
                let mark = self.mark(file, Some(group), ignore_whitespace, reviewed)?;
                self.review.set_reviewed(&mut self.store, &mark)?;
            }
            ReviewAction::AddNote {
                file,
                side,
                line,
                body,
                ignore_whitespace,
            } => {
                let note = WorkingCopyReviewNote {
                    expected_commit: self.review.commit_id().to_owned(),
                    path: self.file(file)?.path.clone(),
                    side,
                    line,
                    body,
                    ignore_whitespace,
                };
                self.review.add_note(&mut self.store, &note)?;
            }
            ReviewAction::UpdateNote { id, body } => {
                self.review.update_note(&mut self.store, &id, &body)?;
            }
            ReviewAction::ResolveNote { id } => {
                self.review.resolve_note(&mut self.store, &id)?;
            }
        }
        self.store_stamp = store_stamp();
        self.render(selection)
    }

    /// One side of an image file as Base64, or null when that side has no picture.
    pub fn image(&mut self, selection: &LiveReviewSelection, side: NoteSide) -> JayResult<Value> {
        self.ensure_session(selection.session)?;
        self.load(selection.file)?;
        let hunk = &self.loaded[&selection.file];
        let content = match side {
            NoteSide::Old => &hunk.old,
            NoteSide::New => &hunk.new,
        };
        if Path::new(&hunk.path)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"))
            && let Some(text) = content.content.as_deref()
            && crate::projection::svg_opens_preview(text, "")
        {
            return Ok(BASE64_STANDARD.encode(text).into());
        }
        let Some(DiffPreview::Image { path }) = &content.preview else {
            return Ok(Value::Null);
        };
        let bytes = fs::read(path)
            .map_err(|error| JayError::review(format!("Could not read the image: {error}")))?;
        Ok(BASE64_STANDARD.encode(bytes).into())
    }

    /// A file's text in a change other than `@`, or null when the file on disk is the one reviewed.
    pub fn source(&self, path: &str) -> JayResult<Value> {
        Ok(self.review.source(path)?.into())
    }

    fn ensure_session(&self, session: u64) -> JayResult<()> {
        if session == self.session {
            Ok(())
        } else {
            Err(JayError::review(
                "Review changed; reload before applying this action",
            ))
        }
    }

    fn file(&self, index: usize) -> JayResult<&DiffHunk> {
        self.review
            .files()
            .get(index)
            .ok_or_else(|| JayError::review("Unknown review file"))
    }

    fn mark(
        &self,
        file: usize,
        display_group: Option<u32>,
        ignore_whitespace: bool,
        reviewed: bool,
    ) -> JayResult<WorkingCopyReviewMark> {
        Ok(WorkingCopyReviewMark {
            expected_commit: self.review.commit_id().to_owned(),
            path: self.file(file)?.path.clone(),
            display_group,
            ignore_whitespace,
            reviewed,
        })
    }
}

fn open_review(path: &Path, change_id: Option<&str>) -> JayResult<WorkingCopyReview> {
    match change_id {
        Some(change_id) => WorkingCopyReview::open_change(path, change_id),
        None => WorkingCopyReview::open(path),
    }
}

fn store_stamp() -> Option<(SystemTime, u64)> {
    let metadata = fs::metadata(ReviewStore::store_path()?).ok()?;
    Some((metadata.modified().ok()?, metadata.len()))
}
