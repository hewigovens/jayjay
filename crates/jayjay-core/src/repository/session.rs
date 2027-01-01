use super::backend::{Backend, match_backend};
use crate::repo::{AvatarLookups, CoreReviewDiffProvider, ReviewDiffSource};
use crate::ssh::{ConnectionState, HostPlatform};
use crate::*;
use jayjay_review::ReviewStore;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub struct Repo {
    pub(super) backend: Backend,
    pub(crate) avatars: Mutex<Arc<AvatarLookups>>,
}
impl Repo {
    pub fn open(path: &Path) -> JayResult<Self> {
        Ok(Self {
            backend: Backend::open(path)?,
            avatars: Default::default(),
        })
    }
    pub fn path(&self) -> &Path {
        match_backend!(&self.backend,
            Local(repo) => repo.path(),
            Remote(repo) => &repo.path,
            Server(repo) => &repo.path,
        )
    }
    pub fn repository_store_path(&self) -> &Path {
        match_backend!(&self.backend,
            Local(repo) => repo.repository_store_path(),
            Remote(repo) => &repo.store,
            Server(repo) => &repo.store_path,
        )
    }
    pub fn primary_root(&self) -> PathBuf {
        match_backend!(&self.backend,
            Local(repo) => repo.primary_root(),
            Remote(repo) => repo.primary.clone(),
            Server(repo) => repo.path.clone(),
        )
    }
    pub fn can_edit_repository_alias(&self) -> bool {
        matches!(self.backend, Backend::Local(_))
    }
    pub fn repository_alias(&self) -> JayResult<Option<String>> {
        match &self.backend {
            Backend::Local(repo) => repo.repository_alias(),
            _ => Ok(None),
        }
    }
    pub fn set_repository_alias(&self, alias: &str) -> JayResult<Option<String>> {
        match &self.backend {
            Backend::Local(repo) => repo.set_repository_alias(alias),
            _ => Err(JayError::internal(
                "repository aliases require a local jj repository",
            )),
        }
    }
    pub fn workspace_name(&self) -> &str {
        match_backend!(&self.backend,
            Local(repo) => repo.workspace_name(),
            Remote(repo) => &repo.workspace,
            Server(repo) => &repo.name,
        )
    }
    pub fn is_read_only(&self) -> bool {
        match_backend!(&self.backend,
            Local(_) => false,
            Remote(_) => false,
            Server(_) => true,
        )
    }
    pub fn is_remote(&self) -> bool {
        matches!(self.backend, Backend::Remote(_))
    }
    pub fn remote_platform(&self) -> Option<HostPlatform> {
        match &self.backend {
            Backend::Remote(repo) => Some(repo.platform()),
            _ => None,
        }
    }
    pub fn connection_state(&self) -> ConnectionState {
        match &self.backend {
            Backend::Remote(repo) => repo.state(),
            _ => ConnectionState::Connected,
        }
    }
    pub fn connection_error(&self) -> Option<String> {
        match &self.backend {
            Backend::Remote(repo) => repo.error(),
            _ => None,
        }
    }
    pub fn reconnect(&self) -> JayResult<()> {
        match &self.backend {
            Backend::Remote(repo) => repo.reconnect(),
            _ => Ok(()),
        }
    }
    pub fn disconnect(&self) -> JayResult<()> {
        match &self.backend {
            Backend::Remote(repo) => repo.disconnect(),
            _ => Ok(()),
        }
    }
    pub fn poll_remote_changes(&self) -> JayResult<bool> {
        match &self.backend {
            Backend::Remote(repo) => Ok(repo.changed(self.snapshot_operation()?)),
            _ => Ok(false),
        }
    }
    pub fn sync_token(&self) -> SyncToken {
        match &self.backend {
            Backend::Local(repo) => repo.sync_token(),
            _ => SyncToken::standalone(),
        }
    }
    pub fn cancel_running_jj_processes(&self) {
        if let Backend::Local(repo) = &self.backend {
            repo.cancel_running_jj_processes();
        }
    }
    pub fn review_file_snapshot(
        &self,
        rev: &str,
        path: &str,
        old_path: Option<&str>,
    ) -> JayResult<diff::ReviewFileSnapshot> {
        let hunk = match old_path {
            Some(old) if old != path => self.show_file_rename(rev, old, path)?,
            _ => self.show_file(rev, path)?,
        };
        Ok(review_snapshot_from_hunk(&hunk))
    }
    pub fn review_notes(
        &self,
        rev: &str,
        include_resolved: bool,
    ) -> JayResult<Vec<ReviewNoteStatus>> {
        match &self.backend {
            Backend::Local(repo) => repo.review_notes(rev, include_resolved),
            _ => Ok(self
                .review_notes_report(&ReviewStore::load(), rev, include_resolved)?
                .notes),
        }
    }
    pub fn review_notes_report(
        &self,
        store: &ReviewStore,
        rev: &str,
        include_resolved: bool,
    ) -> JayResult<ReviewNotesReport> {
        match &self.backend {
            Backend::Local(repo) => repo.review_notes_report(store, rev, include_resolved),
            _ => self.reconcile_remote_notes(rev, |id| store.list_notes(id, include_resolved)),
        }
    }
    pub fn reconcile_review_notes(
        &self,
        notes: Vec<NoteEntry>,
        rev: &str,
    ) -> JayResult<ReviewNotesReport> {
        match &self.backend {
            Backend::Local(repo) => repo.reconcile_review_notes(notes, rev),
            _ => self.reconcile_remote_notes(rev, |_| notes),
        }
    }
    /// Note bodies never reach the host: it supplies only the diff they are reconciled against here.
    fn reconcile_remote_notes(
        &self,
        rev: &str,
        notes: impl FnOnce(&str) -> Vec<NoteEntry>,
    ) -> JayResult<ReviewNotesReport> {
        let [change] = <[ChangeInfo; 1]>::try_from(self.log(rev)?)
            .map_err(|_| JayError::internal(format!("{rev} must name exactly one change.")))?;
        let change_id = change.change_id.id;
        let notes = notes(&change_id);
        let notes = if notes.is_empty() {
            vec![]
        } else {
            let diff = self.show_summary(rev)?.diff;
            jayjay_review::reconcile_notes(notes, &CoreReviewDiffProvider::new(self, rev, diff))?
        };
        Ok(ReviewNotesReport { change_id, notes })
    }
}

impl ReviewDiffSource for Repo {
    fn show_file_raw(&self, rev: &str, path: &str) -> JayResult<DiffHunk> {
        Repo::show_file_raw(self, rev, path)
    }
    fn show_file_rename_raw(
        &self,
        rev: &str,
        old_path: &str,
        new_path: &str,
    ) -> JayResult<DiffHunk> {
        Repo::show_file_rename_raw(self, rev, old_path, new_path)
    }
}
