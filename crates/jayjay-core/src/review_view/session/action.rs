use jayjay_primitives::{NoteSide, ReviewFileDiff, ReviewGroupState};
use jayjay_review::ReviewStore;
use serde::Deserialize;

use super::{Loaded, ReviewSession};

#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ReviewAction {
    SetFiles {
        files: Vec<usize>,
        reviewed: bool,
    },
    SetGroup {
        file: usize,
        group: u32,
        reviewed: bool,
        ignore_whitespace: bool,
    },
    AddNote {
        file: usize,
        side: NoteSide,
        line: u32,
        body: String,
        ignore_whitespace: bool,
    },
    UpdateNote {
        id: String,
        body: String,
    },
    ResolveNote {
        id: String,
    },
}

impl ReviewSession {
    pub fn mutate(&self, action: ReviewAction, store: &mut ReviewStore) -> Result<(), String> {
        let change_id = &self.bundle.change_id;
        match action {
            ReviewAction::SetFiles { files, reviewed } => {
                for file in files {
                    let Loaded { file, snapshot, .. } = self.loaded(file)?;
                    if reviewed {
                        store.mark_reviewed_snapshot(
                            change_id,
                            &file.path,
                            file.mark_identity(),
                            Some(snapshot),
                        );
                    } else {
                        store.mark_unreviewed(change_id, &file.path);
                    }
                }
            }
            ReviewAction::SetGroup {
                file,
                group,
                reviewed,
                ignore_whitespace,
            } => {
                let loaded = self.loaded(file)?;
                let mapping = loaded.groups(ignore_whitespace);
                let Loaded { file, snapshot, .. } = loaded;
                if group as usize >= mapping.len() {
                    return Err("Unknown review group".into());
                }
                let states = store.display_hunk_states(
                    change_id,
                    &file.path,
                    file.mark_identity(),
                    snapshot,
                    &mapping,
                );
                if (states.get(group as usize) == Some(&ReviewGroupState::Reviewed)) != reviewed {
                    store.toggle_display_group_snapshot(
                        change_id,
                        &file.path,
                        file.mark_identity(),
                        snapshot,
                        &mapping,
                        group,
                    );
                }
            }
            ReviewAction::AddNote {
                file,
                side,
                line,
                body,
                ignore_whitespace,
            } => {
                let Loaded {
                    file,
                    before,
                    after,
                    ..
                } = self.loaded(file)?;
                let body =
                    jayjay_review::checked_note_body(&body).map_err(|error| error.to_string())?;
                let file_diff = ReviewFileDiff {
                    old_content: Some(before.to_owned()),
                    new_content: Some(after.to_owned()),
                };
                let anchor = jayjay_review::note_anchor(
                    change_id,
                    &file.path,
                    &file.review_identity,
                    &file_diff,
                    side,
                    line,
                    ignore_whitespace,
                )
                .ok_or("Notes must anchor to a changed line")?;
                store.add_note(anchor, body);
            }
            ReviewAction::UpdateNote { id, body } => {
                if !store.has_note(change_id, &id) {
                    return Err("Unknown review note".into());
                }
                let body =
                    jayjay_review::checked_note_body(&body).map_err(|error| error.to_string())?;
                store.update_note(&id, body);
            }
            ReviewAction::ResolveNote { id } => {
                if !store.has_note(change_id, &id) {
                    return Err("Unknown review note".into());
                }
                store.resolve_note(&id);
            }
        }
        Ok(())
    }
}
