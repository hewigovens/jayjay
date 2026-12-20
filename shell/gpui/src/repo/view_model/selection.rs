use std::cell::RefMut;
use std::collections::HashSet;
use std::sync::Arc;

use gpui::Context;
use jayjay_core::compare::{self, CompareState};
use jayjay_core::dag::{LaneSpan, SelectionClick, SelectionGraph, SelectionState};
use jayjay_core::{DiffHunk, GraphEntry};

use super::RepoViewModel;
use crate::ui::navigation::ListNav;

pub(super) struct SelectionCache {
    pub(super) entries: Arc<Vec<GraphEntry>>,
    pub(super) graph: SelectionGraph,
    pub(super) state: Option<(Vec<usize>, Arc<SelectionState>)>,
}

impl RepoViewModel {
    /// `None` deliberately lets refresh fall back to the working copy.
    pub(super) fn refresh_selecting_revision(
        &mut self,
        revision: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        // `selected` keeps naming the change whose detail is on screen until the refresh lands.
        let selection = revision
            .and_then(|revision| {
                self.graph.changes.iter().find(|change| {
                    change.change_id.id == revision || change.commit_id.id == revision
                })
            })
            .map(|change| (change.change_id.id.clone(), change.commit_id.id.clone()));
        self.refresh_preferring(false, selection, cx);
    }

    pub fn select_change(&mut self, ix: usize, cx: &mut Context<Self>) {
        // Consumed synchronously so a superseded `select_change` can't leave it for an unrelated later selection.
        let restore_path = self.pending_file_selection.take();
        self.clear_error();
        self.replace_selected_change(ix, restore_path, cx);
    }

    pub(super) fn replace_selected_change(
        &mut self,
        ix: usize,
        restore_path: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.clear_detail_state();
        // Bump pr_gen so a stale fetch from the prior selection can't overwrite this reset.
        self.loading.pr_gen = self.loading.pr_gen.wrapping_add(1);
        self.pr_info = None;
        self.load_change_detail(ix, restore_path, cx);
    }

    pub(super) fn reload_change_in_place(
        &mut self,
        ix: usize,
        restore_path: Option<String>,
        cx: &mut Context<Self>,
    ) {
        // The cache is keyed by change id, so a diff still in flight for the retired commit must not land in it.
        self.loading.diff_gen = self.loading.diff_gen.wrapping_add(1);
        self.clear_diff_cache_state();
        self.load_change_detail(ix, restore_path, cx);
    }

    fn load_change_detail(
        &mut self,
        ix: usize,
        restore_path: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.loading.change_gen = self.loading.change_gen.wrapping_add(1);
        let generation = self.loading.change_gen;
        self.compare = None;
        self.selected = Some(ix);
        match self.graph.changes.get(ix) {
            Some(change) => self
                .selected_changes
                .replace(change.selection_revision().to_owned()),
            None => self.selected_changes.clear(),
        }
        self.loading.files = self.files.is_none();
        self.loading.detail_avatars.clear();

        if let Some(change) = self.graph.changes.get(ix).cloned() {
            self.loading
                .detail_avatars
                .push(self.author_avatar_task(&change, cx));
            for person in &change.co_authors {
                self.loading
                    .detail_avatars
                    .push(self.avatar_task(person.email.clone(), None, cx));
            }
            self.refresh_pr_info(&change, cx);
        }

        let (Some(repo), Some(change)) = (self.repo.clone(), self.graph.changes.get(ix).cloned())
        else {
            self.loading.files = false;
            cx.notify();
            return;
        };
        let rev = change.selection_revision().to_owned();
        let is_working_copy = change.is_working_copy;

        cx.notify();
        self.load_file_stats(rev.clone(), cx);

        Self::background_update(
            cx,
            {
                let repo = repo.clone();
                let rev = rev.clone();
                async move {
                    let detail = repo.show_summary(&rev);
                    let stats = repo.diff_stats(&rev).ok();
                    let conflicted_paths = repo
                        .resolve_list(&rev)
                        .unwrap_or_default()
                        .into_iter()
                        .collect();
                    (detail, stats, conflicted_paths)
                }
            },
            move |vm, (detail, stats, conflicted_paths), cx| {
                if vm.loading.change_gen != generation {
                    return;
                }
                vm.loading.files = false;
                vm.stats.change = stats;
                vm.conflicted_paths = Arc::new(conflicted_paths);
                match detail {
                    Ok(detail) => {
                        let files = Arc::new(detail.diff);
                        vm.files = Some(files.clone());
                        if files.is_empty() {
                            vm.clear_file_selection(cx);
                        } else {
                            let ix = restore_path
                                .as_ref()
                                .and_then(|path| files.iter().position(|f| &f.path == path))
                                .unwrap_or(0);
                            vm.selected_file_ix = Some(ix);
                            let hunk = files[ix].clone();
                            vm.load_diff_async(rev, hunk, cx);
                            if !repo.is_read_only() {
                                vm.warm_diffs(cx);
                            }
                        }
                        if is_working_copy && !files.is_empty() {
                            vm.load_tracked_lfs_paths(files, cx);
                        } else {
                            vm.tracked_lfs_paths = Arc::default();
                        }
                    }
                    Err(error) => {
                        vm.clear_detail_state();
                        vm.present_error(error);
                    }
                }
                cx.notify();
            },
        );
    }

    // `git lfs ls-files` only describes the checked-out tree, so non-working-copy changes keep the empty set.
    fn load_tracked_lfs_paths(&mut self, files: Arc<Vec<DiffHunk>>, cx: &mut Context<Self>) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        let generation = self.loading.change_gen;
        let paths: Vec<String> = files.iter().map(|hunk| hunk.path.clone()).collect();
        Self::background_update(
            cx,
            async move { repo.git_lfs_paths(&paths) },
            move |vm, lfs_paths, cx| {
                if vm.loading.change_gen != generation {
                    return;
                }
                vm.tracked_lfs_paths =
                    Arc::new(lfs_paths.unwrap_or_default().into_iter().collect());
                cx.notify();
            },
        );
    }

    pub(crate) fn load_file_stats(&mut self, rev: String, cx: &mut Context<Self>) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        let generation = self.loading.change_gen;
        let ignore_whitespace = self.ignore_whitespace;
        Self::background_update(
            cx,
            async move { repo.diff_file_stats(&rev, ignore_whitespace) },
            move |vm, stats, cx| {
                if vm.loading.change_gen != generation || vm.ignore_whitespace != ignore_whitespace
                {
                    return;
                }
                vm.stats.per_file = Arc::new(
                    stats
                        .unwrap_or_default()
                        .into_iter()
                        .map(|stats| (stats.path.clone(), stats))
                        .collect(),
                );
                cx.notify();
            },
        );
    }

    pub(crate) fn select_file(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.selected_file_ix == Some(ix) {
            cx.notify();
            return;
        }

        self.selected_file_ix = Some(ix);
        self.clear_error();
        let rev = self
            .compare
            .as_ref()
            .map(|compare| compare.to_rev.clone())
            .or_else(|| self.selected_revision());
        let hunk = self.files.as_ref().and_then(|f| f.get(ix)).cloned();
        if let (Some(rev), Some(hunk)) = (rev, hunk) {
            self.load_diff_async(rev, hunk, cx);
        } else {
            cx.notify();
        }
    }

    pub(crate) fn compare_changes(&mut self, compare: CompareState, cx: &mut Context<Self>) {
        self.selected_changes.clear();
        self.compare_summary(compare, cx);
    }

    pub(crate) fn update_change_selection(
        &mut self,
        ix: usize,
        click: SelectionClick,
        cx: &mut Context<Self>,
    ) {
        let Some(revision) = self
            .graph
            .changes
            .get(ix)
            .map(|change| change.selection_revision().to_owned())
        else {
            return;
        };
        let order = self.change_revision_order();
        self.selected_changes.apply(click, revision, &order);
        let selected = self.selected_change_indices();
        let changes: Vec<_> = selected
            .iter()
            .filter_map(|ix| self.graph.changes.get(*ix).cloned())
            .collect();
        match selected.as_slice() {
            [] => self.show_selection_without_diff(None, cx),
            [only] => self.select_change(*only, cx),
            _ if self.has_diffable_linear_selection() => {
                if let Some(compare) = compare::CompareState::combined(&changes) {
                    self.compare_summary(compare, cx);
                }
            }
            _ if selected.len() == 2 || !self.selected_changes.is_contiguous_in(&order) => {
                if let (Some(newest), Some(oldest)) = (changes.first(), changes.last()) {
                    self.compare_summary(compare::CompareState::between(oldest, newest), cx);
                }
            }
            _ => self.show_selection_without_diff(self.primary_selected_index(), cx),
        }
    }

    fn show_selection_without_diff(&mut self, selected: Option<usize>, cx: &mut Context<Self>) {
        self.loading.change_gen = self.loading.change_gen.wrapping_add(1);
        self.loading.pr_gen = self.loading.pr_gen.wrapping_add(1);
        self.selected = selected;
        self.compare = None;
        self.pr_info = None;
        self.clear_detail_state();
        cx.notify();
    }

    pub fn reverse_compare(&mut self, cx: &mut Context<Self>) {
        let Some(compare) = self.compare.clone() else {
            return;
        };
        let ends = compare
            .source_change_id
            .as_deref()
            .zip(compare.target_change_id.as_deref())
            .and_then(|(source_id, target_id)| {
                let change = |id: &str| {
                    self.graph
                        .changes
                        .iter()
                        .find(|change| change.change_id.id == id)
                        .cloned()
                };
                change(source_id).zip(change(target_id))
            });
        // A bookmark diff has no change on its base side, so it reverses by swapping the revsets and their labels, as SwiftUI does.
        let Some((source, target)) = ends else {
            self.compare_summary(compare.reversed(), cx);
            return;
        };

        if let Some(request) = compare::BookmarkDiffRequest::between(&target, &source) {
            let mut next = request.compare_state();
            next.source_change_id = Some(target.change_id.id.clone());
            self.compare_summary(next, cx);
            return;
        }

        self.compare_summary(compare::CompareState::between(&target, &source), cx);
    }

    fn compare_summary(&mut self, compare: CompareState, cx: &mut Context<Self>) {
        self.loading.change_gen = self.loading.change_gen.wrapping_add(1);
        let generation = self.loading.change_gen;
        let from_rev = compare.from_rev.clone();
        let to_rev = compare.to_rev.clone();
        let target_change_id = compare.target_change_id.clone();

        self.clear_error();
        self.compare = Some(compare);
        self.selected = target_change_id.and_then(|target_id| {
            self.graph.changes.iter().position(|change| {
                change.change_id.id == target_id || change.commit_id.id == target_id
            })
        });
        if self.selected_changes.len() <= 1 {
            match self.selected.and_then(|ix| self.graph.changes.get(ix)) {
                Some(change) => self
                    .selected_changes
                    .replace(change.selection_revision().to_owned()),
                None => self.selected_changes.clear(),
            }
        }
        self.clear_detail_state();
        self.loading.files = true;
        self.loading.pr_gen = self.loading.pr_gen.wrapping_add(1);
        self.pr_info = None;
        cx.notify();

        let Some(repo) = self.repo.clone() else {
            self.loading.files = false;
            cx.notify();
            return;
        };
        let target_is_working_copy = self
            .selected
            .and_then(|ix| self.graph.changes.get(ix))
            .is_some_and(|change| change.is_working_copy);

        Self::background_update(
            cx,
            {
                let repo = repo.clone();
                let from_rev = from_rev.clone();
                let to_rev = to_rev.clone();
                async move { repo.interdiff_summary(&from_rev, &to_rev) }
            },
            move |vm, result, cx| {
                if vm.loading.change_gen != generation {
                    return;
                }
                vm.loading.files = false;
                match result {
                    Ok(detail) => {
                        let files = Arc::new(detail.diff);
                        vm.files = Some(files.clone());
                        if !files.is_empty() {
                            vm.selected_file_ix = Some(0);
                            let hunk = files[0].clone();
                            vm.load_diff_async(to_rev, hunk, cx);
                            if target_is_working_copy {
                                vm.load_tracked_lfs_paths(files, cx);
                            }
                        }
                    }
                    Err(error) => {
                        vm.compare = None;
                        vm.files = None;
                        vm.selected_file_ix = None;
                        vm.present_error(error);
                    }
                }
                cx.notify();
            },
        );
    }

    pub fn clear_compare(&mut self, cx: &mut Context<Self>) {
        self.compare = None;
        let fallback = self.selected.or_else(|| {
            self.graph
                .changes
                .iter()
                .position(|change| change.is_working_copy)
                .or_else(|| (!self.graph.changes.is_empty()).then_some(0))
        });
        if let Some(ix) = fallback {
            self.select_change(ix, cx);
        } else {
            self.selected = None;
            self.clear_detail_state();
            cx.notify();
        }
    }

    fn change_revision_order(&self) -> Vec<String> {
        self.graph
            .changes
            .iter()
            .map(|change| change.selection_revision().to_owned())
            .collect()
    }

    fn row_of_revision(&self, revision: &str) -> Option<usize> {
        self.graph
            .changes
            .iter()
            .position(|change| change.selection_revision() == revision)
    }

    pub fn selected_change_indices(&self) -> Vec<usize> {
        let selected: HashSet<_> = self
            .selected_changes
            .selected
            .iter()
            .map(String::as_str)
            .collect();
        self.graph
            .changes
            .iter()
            .enumerate()
            .filter_map(|(row, change)| {
                selected
                    .contains(change.selection_revision())
                    .then_some(row)
            })
            .collect()
    }

    pub fn has_multiple_change_selection(&self) -> bool {
        self.selected_changes.len() > 1
    }

    fn primary_selected_index(&self) -> Option<usize> {
        self.selected_changes
            .primary
            .as_deref()
            .and_then(|revision| self.row_of_revision(revision))
    }

    pub(crate) fn multi_selection_primary_index(&self) -> Option<usize> {
        self.primary_selected_index()
            .filter(|_| self.has_multiple_change_selection())
    }

    pub fn selection_without_diff_count(&self) -> Option<usize> {
        (self.has_multiple_change_selection() && self.compare.is_none())
            .then_some(self.selected_changes.len())
    }

    pub fn is_change_selected(&self, ix: usize) -> bool {
        self.graph
            .changes
            .get(ix)
            .is_some_and(|change| self.selected_changes.contains(change.selection_revision()))
    }

    pub fn selected_revisions(&self) -> Vec<String> {
        self.selected_changes.ordered(&self.change_revision_order())
    }

    pub fn can_abandon_selected_changes(&self) -> bool {
        self.selection_state().can_abandon
    }

    pub fn can_squash_selected_changes(&self) -> bool {
        self.selection_state().can_squash
    }

    pub fn can_parallelize_selected_changes(&self) -> bool {
        self.selection_state().can_parallelize
    }

    fn has_diffable_linear_selection(&self) -> bool {
        self.selection_state().can_diff
    }

    pub fn can_merge_selected_changes(&self) -> bool {
        self.selection_state().can_merge
    }

    pub fn can_rebase_selected_changes_onto(&self, target_ix: usize) -> bool {
        self.selection_state()
            .can_rebase_onto
            .get(target_ix)
            .copied()
            .unwrap_or(false)
    }

    fn selection_cache(&self) -> RefMut<'_, SelectionCache> {
        let mut cache = self.selection_cache.borrow_mut();
        if cache
            .as_ref()
            .is_none_or(|cached| !Arc::ptr_eq(&cached.entries, &self.graph.entries))
        {
            *cache = Some(SelectionCache {
                entries: self.graph.entries.clone(),
                graph: SelectionGraph::new(&self.graph.entries, &self.graph.dag_layout),
                state: None,
            });
        }
        RefMut::map(cache, |cache| {
            cache.as_mut().expect("selection cache installed above")
        })
    }

    pub(crate) fn lane_step(&self, row: usize, direction: ListNav) -> Option<usize> {
        let cache = self.selection_cache();
        match direction {
            ListNav::Next => cache.graph.lane_parent(row),
            ListNav::Previous => cache.graph.lane_child(row),
        }
    }

    pub(crate) fn lane_span(&self, row: usize) -> Option<LaneSpan> {
        self.selection_cache().graph.lane_span(row)
    }

    pub(crate) fn lane_across(&self, row: usize, rightward: bool) -> Option<usize> {
        let cache = self.selection_cache();
        if rightward {
            cache.graph.lane_right(row)
        } else {
            cache.graph.lane_left(row)
        }
    }

    pub(crate) fn selection_state(&self) -> Arc<SelectionState> {
        let selected = self.selected_change_indices();
        let mut cache = self.selection_cache();
        if cache
            .state
            .as_ref()
            .is_none_or(|(cached, _)| cached != &selected)
        {
            let commit_ids: Vec<String> = selected
                .iter()
                .filter_map(|&ix| self.graph.changes.get(ix))
                .map(|change| change.commit_id.id.clone())
                .collect();
            let state = Arc::new(cache.graph.state(&commit_ids));
            cache.state = Some((selected, state));
        }
        cache
            .state
            .as_ref()
            .expect("state computed above")
            .1
            .clone()
    }

    pub(crate) fn clear_file_selection(&mut self, cx: &mut Context<Self>) {
        if self.selected_file_ix.is_none() && self.shown.diff().is_none() {
            return;
        }
        self.loading.diff_gen = self.loading.diff_gen.wrapping_add(1);
        self.selected_file_ix = None;
        self.shown.clear();
        cx.notify();
    }

    pub(super) fn clear_detail_state(&mut self) {
        self.loading.detail_avatars.clear();
        self.loading.diff_gen = self.loading.diff_gen.wrapping_add(1);
        self.selected_file_ix = None;
        self.files = None;
        self.tracked_lfs_paths = Arc::default();
        self.conflicted_paths = Arc::default();
        self.shown.clear();
        self.clear_diff_cache_state();
        self.stats.change = None;
        self.stats.per_file = Arc::default();
        self.loading.files = false;
        self.loading.diff = false;
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui::{AppContext, TestAppContext};

    use super::RepoViewModel;

    #[gpui::test]
    fn clearing_detail_cancels_queued_avatars(cx: &mut TestAppContext) {
        let ran = Rc::new(Cell::new(false));
        let model = cx.new(|_| RepoViewModel::opening(Default::default()));
        model.update(cx, |vm, cx| {
            let ran = ran.clone();
            vm.loading
                .detail_avatars
                .push(cx.spawn(async move |_, _| ran.set(true)));
            vm.clear_detail_state();
        });
        cx.run_until_parked();
        assert!(!ran.get());
    }
}
