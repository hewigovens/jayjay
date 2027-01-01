mod action;
mod file_view;

use super::bundle::{ReviewBundle, ReviewFile};
pub use action::ReviewAction;

#[cfg(feature = "review-server")]
use super::file_projection::FileProjection;
use crate::projection::ProjectionView;
use jayjay_primitives::avatar::AvatarSource;
use jayjay_primitives::seti::SetiGlyph;
use jayjay_primitives::{NoteStatus, ReviewFileRollup, ReviewGroupState, ReviewNoteStatus};
use jayjay_review::ReviewStore;
use jj_diff::ReviewFileSnapshot;
use serde_json::{Value, json};

pub struct ReviewSession {
    bundle: ReviewBundle,
    /// `None` until the file's content is loaded.
    snapshots: Vec<Option<ReviewFileSnapshot>>,
    stats: Vec<(u32, u32)>,
    filtered_labels: Vec<String>,
    description_html: String,
}

/// Counts the host supplied, else counts from loaded content, else zero until it loads.
fn line_counts(file: &ReviewFile) -> (u32, u32) {
    if let Some(projected) = &file.projected
        && projected.has_processed_content()
        && projected.default_view != ProjectionView::Source
        && (file.binary || file.added.is_none() || file.removed.is_none())
    {
        let (before, after) = projected.effective_content();
        return jj_diff::count_changed_lines(before, after, false);
    }
    match (file.added, file.removed, file.content()) {
        (Some(added), Some(removed), _) => (added, removed),
        (_, _, Some((before, after))) => jj_diff::count_changed_lines(before, after, false),
        _ => (0, 0),
    }
}

fn snapshot(file: &ReviewFile) -> Option<ReviewFileSnapshot> {
    file.content().map(|(before, after)| {
        if file.groupable {
            jj_diff::canonical_review_snapshot(before, after)
        } else {
            ReviewFileSnapshot::empty()
        }
    })
}

fn file_icon(path: &str) -> Value {
    let glyph = SetiGlyph::for_path(path);
    let metrics = glyph.metrics();
    let (light, dark) = glyph.colors();
    json!({ "light": light, "dark": dark, "glyph": glyph.0.to_string(), "scale": metrics.scale, "inkLeft": metrics.ink_left, "inkWidth": metrics.ink_width, "inkCenter": metrics.ink_center })
}

impl ReviewSession {
    pub fn parse(bundle_json: &str) -> Result<Self, String> {
        ReviewBundle::parse(bundle_json).map(Self::new)
    }

    pub(crate) fn new(bundle: ReviewBundle) -> Self {
        let snapshots = bundle.files.iter().map(snapshot).collect();
        let stats = bundle.files.iter().map(line_counts).collect();
        // The file filter counts in the viewer, so every shown-of-total label is formatted once with the catalog's plural rules.
        let total = bundle.files.len();
        let filtered_labels = (0..=total)
            .map(|shown| jayjay_i18n::repo::files_filtered(shown, total))
            .collect();
        let description_html = jayjay_markdown::render_description_fragment(
            &bundle.description,
            jayjay_markdown::MarkdownImages::Remote,
        );
        Self {
            bundle,
            snapshots,
            stats,
            filtered_labels,
            description_html,
        }
    }

    fn refresh_file(&mut self, index: usize) {
        let file = &self.bundle.files[index];
        self.snapshots[index] = snapshot(file);
        self.stats[index] = line_counts(file);
    }

    pub fn load(&mut self, index: usize, before: &str, after: &str) -> Result<(), String> {
        let file = self
            .bundle
            .files
            .get_mut(index)
            .ok_or("Unknown review file")?;
        file.load(before, after)?;
        self.refresh_file(index);
        Ok(())
    }

    /// Content the host already read and projected, so both use one projection pipeline. A projected file is marked under its loaded identity, which its listing lacks.
    #[cfg(feature = "review-server")]
    pub(crate) fn load_prepared(
        &mut self,
        index: usize,
        review_identity: String,
        (before, after): (String, String),
        projected: Option<FileProjection>,
        groupable: bool,
    ) {
        let file = &mut self.bundle.files[index];
        file.mark_identity = (review_identity != file.review_identity).then_some(review_identity);
        file.before = Some(before);
        file.after = Some(after);
        file.projected = projected;
        file.groupable = groupable;
        self.refresh_file(index);
    }

    pub fn load_bytes(
        &mut self,
        index: usize,
        before: Option<&[u8]>,
        after: Option<&[u8]>,
    ) -> Result<(), String> {
        let file = self
            .bundle
            .files
            .get_mut(index)
            .ok_or("Unknown review file")?;
        file.load_bytes(before, after);
        self.refresh_file(index);
        Ok(())
    }

    pub fn describe_file_view(&self, index: usize, requested_view: &str) -> Result<Value, String> {
        Ok(self.file_view(index, requested_view)?.describe(true))
    }

    /// A note on a file whose content has not loaded yet cannot be placed; its identity still decides whether it is stale.
    fn pending_note(&self, status: ReviewNoteStatus) -> ReviewNoteStatus {
        let unloaded = self.bundle.files.iter().any(|file| {
            file.path == status.note.path
                && file.content().is_none()
                && file.review_identity == status.note.identity
        });
        if unloaded && status.status == NoteStatus::Stale {
            ReviewNoteStatus::new(&status.note, NoteStatus::Current, None)
        } else {
            status
        }
    }

    fn loaded(&self, index: usize) -> Result<Loaded<'_>, String> {
        let file = self.bundle.files.get(index).ok_or("Unknown review file")?;
        let (before, after) = file.content().ok_or("Review file is not loaded")?;
        let snapshot = self.snapshots[index]
            .as_ref()
            .ok_or("Review file is not loaded")?;
        Ok(Loaded {
            file,
            before,
            after,
            snapshot,
        })
    }

    pub fn describe(&self, store: &ReviewStore) -> Result<Value, String> {
        let notes: Vec<ReviewNoteStatus> = store
            .reconcile(&self.bundle, &self.bundle.change_id, true)
            .map_err(|error| error.to_string())?
            .into_iter()
            .map(|status| self.pending_note(status))
            .collect();
        let mut reviewed = 0;
        let files: Vec<Value> = self.bundle.files.iter().enumerate().map(|(i, file)| {
            let (added, removed) = self.stats[i];
            let kind = file.kind().as_str();
            let rollup = store.file_review_state(&self.bundle.change_id, &file.path, file.mark_identity(), self.snapshots[i].as_ref()).rollup();
            reviewed += usize::from(rollup == ReviewFileRollup::Reviewed);
            json!({ "path": file.path, "oldPath": file.old_path, "kind": kind, "icon": file_icon(&file.path), "added": added, "removed": removed,
                "notice": file.notice(), "sameContent": file.is_content_free_rename_or_copy(), "review": rollup, "noteCount": notes.iter().filter(|note| note.note.path == file.path && !note.note.resolved).count() })
        }).collect();
        let total = files.len();
        let counts = json!({ "files": jayjay_i18n::repo::file_count(total), "reviewed": jayjay_i18n::diff::reviewed_of_total(reviewed, total),
            "filtered": self.filtered_labels });
        let tree: Vec<Value> = jayjay_primitives::file_tree::build_file_tree(&self.bundle.files.iter().map(|file| file.path.clone()).collect::<Vec<_>>())
            .into_iter().map(|entry| json!({"name": entry.name, "path": entry.path, "depth": entry.depth, "file": entry.hunk_index})).collect();
        Ok(
            json!({ "repositoryId": self.bundle.repository_id, "changeId": self.bundle.change_id, "changeIdPrefix": self.bundle.change_id_prefix, "title": self.bundle.title, "timestampMillis": self.bundle.timestamp_millis,
            "description": self.bundle.description, "descriptionHtml": self.description_html, "author": self.bundle.author,
            "authorAvatar": AvatarSource::for_email(&self.bundle.author_email, 96), "files": files, "counts": counts, "tree": tree, "notes": notes }),
        )
    }

    pub fn file_state(
        &self,
        index: usize,
        store: &ReviewStore,
        ignore_whitespace: bool,
    ) -> Result<Value, String> {
        Ok(json!({"groupStates": self.group_states(index, store, ignore_whitespace)?}))
    }

    pub(crate) fn group_states(
        &self,
        index: usize,
        store: &ReviewStore,
        ignore_whitespace: bool,
    ) -> Result<Vec<ReviewGroupState>, String> {
        let loaded = self.loaded(index)?;
        let mapping = loaded.groups(ignore_whitespace);
        let groups = store.display_hunk_states(
            &self.bundle.change_id,
            &loaded.file.path,
            loaded.file.mark_identity(),
            loaded.snapshot,
            &mapping,
        );
        Ok(groups)
    }
}

struct Loaded<'a> {
    file: &'a ReviewFile,
    before: &'a str,
    after: &'a str,
    snapshot: &'a ReviewFileSnapshot,
}

impl Loaded<'_> {
    fn groups(&self, ignore_whitespace: bool) -> Vec<Vec<u32>> {
        if self.file.groupable {
            jj_diff::display_group_canonical_indices(self.before, self.after, ignore_whitespace)
        } else {
            Vec::new()
        }
    }
}
