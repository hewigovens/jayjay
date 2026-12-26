mod anchor;
mod file_state;
mod marks;
mod note_store;
mod reconcile;
mod replay;
mod review_mode;
pub mod store;
#[cfg(test)]
pub mod test_util;

pub use anchor::{build_note_anchor, change_group_index, checked_note_body, note_anchor};
pub use file_state::display_group_states;
pub use jayjay_primitives::{
    ContentsFingerprint, HunkType, JayError, JayResult, NoteAnchor, NoteEntry, NoteSide,
    NoteStatus, ReviewDiffProvider, ReviewFileDiff, ReviewFileRollup, ReviewFileState,
    ReviewGroupState, ReviewHunk, ReviewMarkSource, ReviewMode, ReviewNoteStatus,
    ReviewStoreSummary,
};
pub use jj_diff::{ReviewFileSnapshot, ReviewGroupFingerprint};
pub use marks::ReviewFileMarks;
pub use reconcile::reconcile_notes;
pub use store::{IdSource, ReviewStore, UuidIdSource};

#[cfg(test)]
mod baseline_tests;
#[cfg(test)]
mod tests;
