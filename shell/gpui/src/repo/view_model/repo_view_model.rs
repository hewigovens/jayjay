use super::selection::SelectionCache;
use super::{DiffCache, GraphData, LoadingState, NotesState, ShownDiff, StatsState};
use crate::app::repositories::repository_name;
use crate::diff::{Annotation, DetailMode, DiffViewMode};
use gpui::SharedString;
use jayjay_core::compare::CompareState;
use jayjay_core::dag::OrderedSelection;
use jayjay_core::{
    ChangeInfo, DiffHunk, DiffProjectionMode, DiffStats, PrInfo, RecentOperations, Repo,
    RevsetFilterState, RevsetPreset, RevsetVocabulary, UndoState,
};

use super::BisectModel;
use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::Arc;

pub struct RepoViewModel {
    pub repo: Option<Arc<Repo>>,
    pub(super) subscriptions: Vec<gpui::Subscription>,
    pub(crate) fix_unavailable_reason: Option<SharedString>,
    pub(crate) repo_path: SharedString,
    pub(crate) repository_alias: Option<String>,
    pub(crate) repo_root_path: SharedString,
    pub error: Option<SharedString>,
    pub working_copy_stale: bool,
    pub(crate) background_snapshot_error: Option<SharedString>,
    pub selected: Option<usize>,
    pub(super) selected_changes: OrderedSelection,
    pub files: Option<Arc<Vec<DiffHunk>>>,
    pub(crate) tracked_lfs_paths: Arc<HashSet<String>>,
    pub(crate) conflicted_paths: Arc<HashSet<String>>,
    pub selected_file_ix: Option<usize>,
    pub shown: ShownDiff,
    pub diff_cache: DiffCache,
    pub stats: StatsState,
    pub working_copy_stats: Option<DiffStats>,
    pub current_operation_description: String,
    pub(crate) undo_state: UndoState,
    pub(crate) restoring_operation: bool,
    /// `None` until the first refresh lands.
    pub(crate) operations: Option<Arc<RecentOperations>>,
    pub(crate) committing: bool,
    pub(crate) syntax_aware: bool,
    pub(crate) ignore_whitespace: bool,
    pub(crate) language: Option<String>,
    pub revset_filter: RevsetFilterState,
    pub(crate) default_revset: RevsetPreset,
    pub can_load_more: bool,
    /// Loaded with the graph, not on each keystroke.
    pub(crate) vocabulary: RevsetVocabulary,
    pub(crate) detail_mode: DetailMode,
    pub(crate) annotation: Option<Result<Arc<Annotation>, SharedString>>,
    pub(super) avatar_in_flight: HashSet<String>,
    pub pr_info: Option<PrInfo>,
    pub(crate) pr_host_name: Option<SharedString>,
    pub(crate) upload_title: Option<SharedString>,
    pub(crate) gerrit_update_title: Option<SharedString>,
    /// Unix milliseconds.
    pub last_fetched_at: Option<i64>,
    pub(crate) remote_updates: Vec<String>,
    pub compare: Option<CompareState>,
    /// Survives reloads of this path; cleared with the panel's rich preview.
    pub(crate) projection_mode_override: Option<(String, DiffProjectionMode)>,
    pub graph: GraphData,
    pub loading: LoadingState,
    /// Stamped when we start a jj write so the FS echo from our own mutation is ignored.
    pub last_internal_mutation_at: Option<std::time::Instant>,
    /// While true, FS-triggered refreshes are remembered in `loading.pending_auto_refresh` instead of run.
    pub refresh_suspended: bool,
    pub notes: NotesState,
    /// One-shot, consumed synchronously by `select_change` so a superseded call can't leak it into an unrelated selection.
    pub(super) pending_file_selection: Option<String>,
    /// Shown after the mutation refresh completes. A new action drops it.
    pub(crate) pending_error: Option<SharedString>,
    pub bisect: BisectModel,
    pub(super) selection_cache: RefCell<Option<SelectionCache>>,
}

impl RepoViewModel {
    pub(crate) fn current_workspace_label(&self) -> Option<&str> {
        (self.graph.workspaces.len() > 1)
            .then(|| self.current_workspace_name())
            .flatten()
    }

    pub(crate) fn current_workspace_name(&self) -> Option<&str> {
        self.graph
            .workspaces
            .iter()
            .find(|ws| ws.is_current)
            .map(|ws| ws.name.as_str())
    }

    pub(crate) fn repository_name(&self) -> SharedString {
        self.repository_alias
            .clone()
            .unwrap_or_else(|| repository_name(&self.repo_root_path))
            .into()
    }

    pub(crate) fn window_title(&self) -> String {
        self.aliased_title()
            .unwrap_or_else(|| repository_name(&self.repo_path))
    }

    fn aliased_title(&self) -> Option<String> {
        let alias = self.repository_alias.as_ref()?;
        Some(match self.current_workspace_label() {
            Some(workspace) => format!("{alias} / {workspace}"),
            None => alias.clone(),
        })
    }

    pub(crate) fn present_error(&mut self, error: impl std::fmt::Display) {
        self.error = Some(crate::app::error_text(error));
    }

    pub(crate) fn clear_error(&mut self) {
        self.error = None;
    }

    pub fn selected_change(&self) -> Option<&ChangeInfo> {
        self.selected.and_then(|ix| self.graph.changes.get(ix))
    }

    /// `None` in compare mode, where the displayed interdiff's files are not the selected change's files.
    pub(crate) fn selected_change_for_file_ops(&self) -> Option<&ChangeInfo> {
        if self.compare.is_some() || self.has_multiple_change_selection() {
            return None;
        }
        self.selected_change()
    }

    pub(crate) fn working_copy_change(&self) -> Option<&ChangeInfo> {
        self.graph.changes.iter().find(|c| c.is_working_copy)
    }

    pub(crate) fn selected_revision(&self) -> Option<String> {
        self.selected_change()
            .map(|change| change.selection_revision().to_owned())
    }

    pub fn selected_hunk(&self) -> Option<&DiffHunk> {
        self.files
            .as_ref()
            .and_then(|f| self.selected_file_ix.and_then(|ix| f.get(ix)))
    }

    pub(crate) fn selected_file_has_conflict(&self) -> bool {
        self.selected_hunk().is_some_and(|hunk| {
            self.conflicted_paths.contains(&hunk.path) || hunk.is_conflict_only_placeholder()
        }) || self
            .shown
            .shape()
            .is_some_and(|shape| shape.has_conflict_lines)
    }

    pub(crate) fn effective_view_mode(&self, cx: &gpui::App) -> DiffViewMode {
        DiffViewMode::configured(cx).effective_for(self.shown.shape())
    }

    pub(crate) fn clear_diff_cache_state(&mut self) {
        self.diff_cache = DiffCache::default();
    }

    pub(crate) fn shows_review_controls(&self) -> bool {
        self.selected_change()
            .is_some_and(ChangeInfo::accepts_review_marks)
            && self.compare.is_none()
            && !self.has_multiple_change_selection()
    }
}

impl Drop for RepoViewModel {
    fn drop(&mut self) {
        self.stop_bisect_for_shutdown();
    }
}
