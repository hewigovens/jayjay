use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use gpui::{Context, EventEmitter, SharedString};
use jayjay_core::dag::DagLayout;
use jayjay_core::{
    ChangeInfo, GraphEntry, JayError, RecentOperations, Repo, RepositoryContext, UndoState,
};

use super::super::{PendingRefresh, RepoViewModel};
use crate::app::fetch_times;

const MUTATION_ECHO_WINDOW: Duration = Duration::from_secs(5);

pub(crate) struct BackgroundSnapshotFailed(pub(crate) SharedString);

impl EventEmitter<BackgroundSnapshotFailed> for RepoViewModel {}

impl RepoViewModel {
    pub fn handle_operation_change(&mut self, cx: &mut Context<Self>) {
        self.loading
            .pending_auto_refresh
            .get_or_insert(PendingRefresh::CheckOperation);
        self.resume_pending_refresh(cx);
    }

    pub fn handle_working_copy_change(&mut self, cx: &mut Context<Self>) {
        // A suspended event must survive even if a mutation stamps the echo window before the overlay closes.
        if !self.refresh_suspended && self.is_internal_mutation_echo() {
            return;
        }
        self.request_background_reload(cx);
    }

    /// Remote polls call this directly: each reports an operation once, so the echo window would drop it for good.
    pub fn request_background_reload(&mut self, cx: &mut Context<Self>) {
        self.loading.pending_auto_refresh = Some(PendingRefresh::Reload);
        self.resume_pending_refresh(cx);
    }

    /// The owed refresh runs without an echo re-check: the deferred event was external when it arrived.
    pub fn set_refresh_suspended(&mut self, suspended: bool, cx: &mut Context<Self>) {
        if self.refresh_suspended == suspended {
            return;
        }
        self.refresh_suspended = suspended;
        self.resume_pending_refresh(cx);
    }

    /// The at-head check waits for in-flight work: that refresh is what moves the loaded repo to the head it compares against.
    pub(crate) fn resume_pending_refresh(&mut self, cx: &mut Context<Self>) {
        if self.refresh_suspended || self.loading.refreshing {
            return;
        }
        let Some(pending) = self.loading.pending_auto_refresh.take() else {
            return;
        };
        if pending == PendingRefresh::CheckOperation
            && let Some(repo) = self.repo.as_ref()
            && repo.is_at_operation_head().unwrap_or(false)
        {
            return;
        }
        self.refresh(true, cx);
    }

    pub(crate) fn is_internal_mutation_echo(&self) -> bool {
        self.last_internal_mutation_at
            .is_some_and(|at| at.elapsed() < MUTATION_ECHO_WINDOW)
    }

    pub fn refresh(&mut self, is_auto_triggered: bool, cx: &mut Context<Self>) {
        let selection = self
            .selected
            .and_then(|ix| self.graph.changes.get(ix))
            .map(|c| (c.change_id.id.clone(), c.commit_id.id.clone()));
        self.refresh_preferring(is_auto_triggered, selection, cx);
    }

    /// `selection` is (change id, commit id): the commit wins, the change id is the fallback once a rewrite retired that commit.
    pub(crate) fn refresh_preferring(
        &mut self,
        is_auto_triggered: bool,
        selection: Option<(String, String)>,
        cx: &mut Context<Self>,
    ) {
        // FS event mid-refresh: defer it and re-run from the completion so the user's latest write isn't lost.
        if is_auto_triggered && self.loading.refreshing {
            self.loading.pending_auto_refresh = Some(PendingRefresh::Reload);
            return;
        }
        let Some(repo) = self.repo.clone() else {
            return;
        };
        if repo.connection_state() == jayjay_core::ssh::ConnectionState::Disconnected {
            return;
        }
        self.loading.pending_auto_refresh = None;
        // A background refresh must not dismiss an error the user is still reading; manual refresh is an explicit retry.
        if !is_auto_triggered {
            self.clear_error();
        }
        if is_auto_triggered {
            self.begin_repo_task(cx);
        } else {
            self.begin_refreshing(cx);
        }
        self.loading.refresh_gen = self.loading.refresh_gen.wrapping_add(1);
        let generation = self.loading.refresh_gen;
        let revset = self.revset().to_owned();
        let previous_selection = selection;

        Self::background_update(
            cx,
            async move { refresh_graph_blocking(&repo, &revset) },
            move |vm, result, cx| {
                vm.finish_repo_task(cx);
                if vm.loading.refresh_gen != generation {
                    return;
                }
                // An overlay opened mid-flight: don't rewrite selection or detail under it; the gate owes a rerun on close.
                if is_auto_triggered && vm.refresh_suspended {
                    vm.loading.pending_auto_refresh = Some(PendingRefresh::Reload);
                    return;
                }
                // An FS event arrived after our snapshot, so this result may already be stale.
                if vm.loading.pending_auto_refresh.is_some() {
                    // A failed load may have left the repo behind the head, so its at-head answer proves nothing.
                    if result.is_err() {
                        vm.loading.pending_auto_refresh = Some(PendingRefresh::Reload);
                    }
                    vm.resume_pending_refresh(cx);
                    if vm.loading.refreshing {
                        return;
                    }
                }
                vm.apply_refresh_result(result, previous_selection, is_auto_triggered, cx);
            },
        );
    }

    fn apply_refresh_result(
        &mut self,
        result: Result<RefreshData, RefreshFailure>,
        previous_selection: Option<(String, String)>,
        is_auto_triggered: bool,
        cx: &mut Context<Self>,
    ) {
        let pending_error = self.pending_error.take();
        match result {
            Ok(data) => {
                let previous_changes = self.graph.changes.clone();
                let shown = self.selected_change().cloned();
                self.working_copy_stale = data.working_copy_stale;
                if !data.working_copy_stale {
                    self.background_snapshot_error = None;
                }
                let entries = data.entries;
                let context = data.context;
                self.fix_unavailable_reason =
                    context.fix_unavailable_reason.map(SharedString::from);
                self.can_load_more = self
                    .revset_depth()
                    .is_some_and(|depth| entries.len() >= depth as usize);
                self.graph.bookmarks = Arc::new(context.bookmarks);
                self.graph.tags = Arc::new(context.tags);
                self.vocabulary = context.vocabulary;
                if let Some(workspaces) = context.workspaces {
                    self.graph.workspaces = Arc::new(workspaces);
                }
                self.graph.trunk_name = context.trunk_name;
                if self.loading.avatar_remote != context.github_remote {
                    self.loading.avatar_remote = context.github_remote;
                    if let Some(change) = &shown {
                        self.load_detail_avatars(change, cx);
                    }
                }
                self.pr_host_name = context.pr_host_name.map(SharedString::from);
                self.upload_title = context.upload_title.map(SharedString::from);
                self.gerrit_update_title = context.gerrit_update_title.map(SharedString::from);
                self.working_copy_stats = context.working_copy_stats;
                self.apply_operation_history(context.operation, context.undo, context.operations);
                self.graph.dag_layout = Arc::new(DagLayout::compute(&entries));
                let changes: Vec<ChangeInfo> = entries.iter().map(|e| e.change.clone()).collect();
                let new_selected = previous_selection
                    .as_ref()
                    .and_then(|(_, commit_id)| {
                        changes.iter().position(|c| &c.commit_id.id == commit_id)
                    })
                    .or_else(|| {
                        previous_selection.as_ref().and_then(|(change_id, _)| {
                            changes.iter().position(|c| c.matches_revision(change_id))
                        })
                    })
                    .or_else(|| changes.iter().position(|c| c.is_working_copy))
                    .or(if changes.is_empty() { None } else { Some(0) });
                self.graph.changes = Arc::new(changes);
                self.graph.entries = Arc::new(entries);

                let restore_path = self.pending_file_selection.take().or_else(|| {
                    self.selected_file_ix
                        .and_then(|file_ix| self.files.as_ref()?.get(file_ix))
                        .map(|file| file.path.clone())
                });
                // A mutation picks its own selection, so only a background refresh keeps a compare or multi-selection.
                if is_auto_triggered && self.compound_selection_intact(&previous_changes) {
                    self.selected = shown.and_then(|shown| {
                        let mut changes = self.graph.changes.iter();
                        changes.position(|change| change.commit_id.id == shown.commit_id.id)
                    });
                } else if let Some(ix) = new_selected {
                    self.reselect_after_refresh(
                        ix,
                        shown.as_ref(),
                        restore_path,
                        is_auto_triggered,
                        cx,
                    );
                } else {
                    self.loading.change_gen = self.loading.change_gen.wrapping_add(1);
                    self.loading.pr_gen = self.loading.pr_gen.wrapping_add(1);
                    self.selected = None;
                    self.selected_changes.clear();
                    self.clear_detail_state();
                    self.compare = None;
                    self.pr_info = None;
                }
                if pending_error.is_some() {
                    self.error = pending_error;
                }
                self.bisect.state = context.bisect_state;
                self.remote_updates = context.remote_updates;
                let root = Path::new(self.repo_root_path.as_ref());
                self.last_fetched_at = fetch_times::update(cx, |store| store.last(root));
            }
            Err(failure) => {
                if let Some(context) = failure.context {
                    self.apply_operation_history(
                        context.operation,
                        context.undo,
                        context.operations,
                    );
                }
                if is_auto_triggered && failure.during_snapshot {
                    let message = crate::app::error_text(failure.error);
                    if self.background_snapshot_error.is_none() {
                        cx.emit(BackgroundSnapshotFailed(message.clone()));
                    }
                    self.background_snapshot_error = Some(message);
                } else {
                    self.present_error(failure.error);
                }
            }
        }
        cx.notify();
    }

    fn apply_operation_history(
        &mut self,
        operation: String,
        undo: UndoState,
        operations: RecentOperations,
    ) {
        self.current_operation_description = operation;
        self.undo_state = undo;
        self.operations = Some(Arc::new(operations));
    }

    fn compound_selection_intact(&self, previous: &[ChangeInfo]) -> bool {
        let intact = |revision: &str| {
            previous
                .iter()
                .find(|change| change.selection_revision() == revision)
                .is_some_and(|was| {
                    self.graph.changes.iter().any(|now| {
                        now.commit_id.id == was.commit_id.id && now.selection_revision() == revision
                    })
                })
        };
        // A listed parent is a commit id, which cannot move unseen the way a revset can.
        let is_listed_parent = |revision: &str| {
            self.graph
                .changes
                .iter()
                .any(|now| now.parents.iter().any(|parent| parent == revision))
        };
        (self.compare.is_some() || self.has_multiple_change_selection())
            && self.selected_changes.selected.iter().all(|rev| intact(rev))
            // A combined diff is built from the selected commits; any other revset (bookmark, fork point) can move unseen.
            && self.compare.as_ref().is_none_or(|compare| {
                compare.display.is_combined_selection
                    || [&compare.from_rev, &compare.to_rev]
                        .into_iter()
                        .all(|end| intact(end) || is_listed_parent(end))
            })
    }

    fn reselect_after_refresh(
        &mut self,
        ix: usize,
        shown: Option<&ChangeInfo>,
        restore_path: Option<String>,
        is_auto_triggered: bool,
        cx: &mut Context<Self>,
    ) {
        let target = self.graph.changes[ix].clone();
        let shows_its_detail = self.compare.is_none()
            && !self.has_multiple_change_selection()
            && (self.files.is_some() || self.loading.files);
        match shown.filter(|_| shows_its_detail) {
            // A commit id fixes its tree and parents, so the loaded detail is still current.
            Some(shown) if shown.commit_id.id == target.commit_id.id => {
                self.selected = Some(ix);
                self.selected_changes
                    .replace(target.selection_revision().to_owned());
                if !is_auto_triggered || shown.bookmarks.first() != target.bookmarks.first() {
                    self.refresh_pr_info(&target, cx);
                }
            }
            Some(shown) if shown.change_id.id == target.change_id.id => {
                self.reload_change_in_place(ix, restore_path, cx);
            }
            _ => self.replace_selected_change(ix, restore_path, cx),
        }
    }
}

struct RefreshData {
    working_copy_stale: bool,
    entries: Vec<GraphEntry>,
    context: RepositoryContext,
}

/// A graph that fails to load still reports the operation that broke it.
struct RefreshFailure {
    error: JayError,
    context: Option<Box<RepositoryContext>>,
    during_snapshot: bool,
}

impl From<JayError> for RefreshFailure {
    fn from(error: JayError) -> Self {
        Self {
            error,
            context: None,
            during_snapshot: false,
        }
    }
}

fn refresh_graph_blocking(repo: &Repo, revset: &str) -> Result<RefreshData, RefreshFailure> {
    let working_copy_stale = match if repo.is_read_only() {
        Ok(())
    } else {
        repo.refresh_working_copy()
    } {
        Ok(()) => false,
        Err(JayError::WorkingCopyStale) => true,
        Err(error) => {
            return Err(RefreshFailure {
                error,
                context: None,
                during_snapshot: true,
            });
        }
    };
    let entries = repo.log_graph(revset).map_err(|error| RefreshFailure {
        error,
        context: repo.repository_context().ok().map(Box::new),
        during_snapshot: false,
    })?;
    Ok(RefreshData {
        working_copy_stale,
        entries,
        context: repo.repository_context()?,
    })
}
