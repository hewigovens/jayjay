use super::super::WorkingCopyReviewNote;
use super::WorkingCopyReview;
use jayjay_primitives::{JayError, JayResult, NoteEntry, ReviewFileDiff, ReviewNoteStatus};
use jayjay_review::ReviewStore;
use std::io;

impl WorkingCopyReview {
    pub fn notes(&self, store: &ReviewStore) -> JayResult<Vec<ReviewNoteStatus>> {
        Ok(self
            .repo
            .review_notes_report(store, self.commit_id(), true)?
            .notes)
    }

    pub fn add_note(
        &self,
        store: &mut ReviewStore,
        note: &WorkingCopyReviewNote,
    ) -> JayResult<NoteEntry> {
        if note.expected_commit != self.commit_id() {
            return Err(JayError::review(
                "Expected commit does not match the inspected review",
            ));
        }
        let body = jayjay_review::checked_note_body(&note.body)?;
        let listed = self.listed(&note.path)?;
        let hunk = if listed.projection.is_some() {
            self.repo.raw_review_hunk(self.commit_id(), listed)?
        } else {
            self.repo
                .load_listed_review_hunk(self.commit_id(), listed)?
        };
        let anchor = jayjay_review::note_anchor(
            self.change_id(),
            &hunk.path,
            &listed.review_identity,
            &ReviewFileDiff::from(&hunk),
            note.side,
            note.line,
            note.ignore_whitespace,
        )
        .ok_or_else(|| JayError::review("Notes must anchor to a changed line"))?;
        self.ensure_unchanged(&note.expected_commit)?;
        store
            .transaction(|store| Ok(store.add_note(anchor, body)))
            .map_err(|error| JayError::review(format!("Could not save the review note: {error}")))
    }

    pub fn update_note(
        &self,
        store: &mut ReviewStore,
        id: &str,
        body: &str,
    ) -> JayResult<NoteEntry> {
        let body = jayjay_review::checked_note_body(body)?;
        self.change_note(store, id, |store| store.update_note(id, body))
            .map_err(|error| JayError::review(format!("Could not save the review note: {error}")))
    }

    pub fn resolve_note(&self, store: &mut ReviewStore, id: &str) -> JayResult<NoteEntry> {
        self.change_note(store, id, |store| store.resolve_note(id))
            .map_err(|error| {
                JayError::review(format!("Could not resolve the review note: {error}"))
            })
    }

    fn change_note(
        &self,
        store: &mut ReviewStore,
        id: &str,
        change: impl FnOnce(&mut ReviewStore) -> Option<NoteEntry>,
    ) -> io::Result<NoteEntry> {
        store.transaction(|store| {
            store
                .has_note(self.change_id(), id)
                .then(|| change(store))
                .flatten()
                .ok_or_else(|| io::Error::other("Unknown review note"))
        })
    }
}
