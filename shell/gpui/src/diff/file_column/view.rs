use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gpui::{
    AnyElement, Context, FocusHandle, IntoElement, ParentElement, Styled, UniformListScrollHandle,
    div, px, rgb,
};
use jayjay_core::DiffHunk;
use jayjay_review::{ReviewFileRollup, ReviewMode};

use super::flat::{FlatBodyState, flat_body};
use super::header::{FileHeaderState, file_column_divider, file_column_header, file_filter_bar};
use super::row::file_row_height;
use super::tree::{TreeBodyState, tree_body};
use crate::app::config;
use crate::app::theme::{Theme, theme};
use crate::repo::window::dag_drag::DagDrag;
use crate::repo::window::{FileTreeCacheSlot, FocusStop, RepoWindow};
use crate::ui::input::LineInput;
use crate::ui::loading::loading_status;

pub(crate) fn file_name_container(name: impl IntoElement) -> impl IntoElement {
    div()
        .flex_1()
        .h_full()
        .flex()
        .flex_row()
        .items_center()
        .min_w_0()
        .child(name)
}

#[derive(Clone)]
pub(crate) struct FileDragSource {
    pub(crate) source_commit_id: String,
    pub(crate) source_rev: String,
    pub(crate) selection_drag: Option<DagDrag>,
}

pub struct FileColumnState<'a> {
    pub(crate) menu_anchor: crate::repo::window::PanelBoundsSlot,
    pub(crate) hunks: Option<Arc<Vec<DiffHunk>>>,
    pub(crate) selected_ix: Option<usize>,
    /// Hunk indices in the multi-selection; highlighted like the primary row and targeted by batch context-menu actions.
    pub(crate) multi_selected: Arc<HashSet<usize>>,
    pub(crate) drag_source: Option<FileDragSource>,
    pub(crate) loading: bool,
    pub(crate) collapsed_dirs: &'a HashSet<String>,
    pub(crate) scroll: UniformListScrollHandle,
    pub(crate) change_id: Option<String>,
    pub(crate) review_rollups: Arc<HashMap<String, ReviewFileRollup>>,
    pub(crate) agent_marked: Arc<HashSet<String>>,
    pub(crate) reviewed_count: usize,
    pub(crate) show_review: bool,
    pub(crate) review_mode: ReviewMode,
    pub(crate) hide_reviewed: bool,
    /// Empty when the notes session isn't active; drives both the per-row badge and the header's noted-files filter toggle.
    pub(crate) note_counts: Arc<HashMap<String, usize>>,
    pub(crate) conflicted: Arc<HashSet<String>>,
    pub(crate) notes_only: bool,
    pub(crate) file_filter: Option<&'a LineInput>,
    pub(crate) file_filter_focus: FocusHandle,
    pub(crate) visible_indices: Option<Arc<Vec<usize>>>,
    pub(crate) column_width: f32,
    /// Per-window cache so tree mode reuses the built tree across render frames.
    pub(crate) tree_cache: FileTreeCacheSlot,
    pub(crate) pane_active: bool,
    pub(crate) shows_all_files: bool,
    pub(crate) focused: Option<FocusStop>,
}

pub fn file_column(mut state: FileColumnState<'_>, cx: &mut Context<RepoWindow>) -> AnyElement {
    let t = theme(cx).clone();
    let tree_mode = config::current(cx).diff.tree_file_list;
    let hunks = state.hunks.take().filter(|hunks| !hunks.is_empty());
    let count = hunks.as_ref().map_or(0, |files| files.len());
    let visible = state
        .visible_indices
        .take()
        .unwrap_or_else(|| Arc::new((0..count).collect()));
    let header = state.header(count, if count == 0 { 0 } else { visible.len() }, tree_mode);
    let progress =
        (count > 0 && header.shows_review_bar()).then_some((state.reviewed_count, count));
    let mut column = div()
        .flex()
        .flex_col()
        .size_full()
        .bg(rgb(t.detail_bg))
        .child(file_column_header(header, cx, &t));
    if let Some(input) = state.file_filter {
        column = column.child(file_filter_bar(input, &state.file_filter_focus, cx, &t));
    }
    column = column.child(file_column_divider(progress, &t));
    match hunks {
        Some(hunks) => column.child(state.rows(hunks, visible, tree_mode, &t, cx)),
        None if state.loading => column.child(loading_status(
            jayjay_i18n::diff::loading_files_ellipsis(),
            &t,
        )),
        None => column,
    }
    .into_any_element()
}
impl FileColumnState<'_> {
    fn header(&self, count: usize, visible_count: usize, tree_mode: bool) -> FileHeaderState {
        FileHeaderState {
            reviewed: if count == 0 { 0 } else { self.reviewed_count },
            agent_marked: if count == 0 {
                0
            } else {
                self.agent_marked
                    .iter()
                    .filter(|path| {
                        self.review_rollups
                            .get(*path)
                            .is_some_and(|rollup| *rollup != ReviewFileRollup::Unreviewed)
                    })
                    .count()
            },
            count,
            visible_count,
            loading: self.loading,
            show_review: self.show_review,
            review_mode: self.review_mode,
            hide_reviewed: self.hide_reviewed,
            active_note_count: if count == 0 {
                0
            } else {
                self.note_counts.values().sum()
            },
            notes_only: count > 0 && self.notes_only,
            file_filter_active: self.file_filter.is_some(),
            file_filter_has_query: self.file_filter.is_some_and(|input| !input.is_empty()),
            tree_mode,
            shows_all_files: self.shows_all_files,
            focused: self.focused,
        }
    }
    fn rows(
        self,
        hunks: Arc<Vec<DiffHunk>>,
        visible_indices: Arc<Vec<usize>>,
        tree_mode: bool,
        t: &Theme,
        cx: &mut Context<RepoWindow>,
    ) -> AnyElement {
        if visible_indices.is_empty() {
            div().into_any_element()
        } else if tree_mode {
            let mut cache = self.tree_cache.borrow_mut();
            let tree = cache.visible(&hunks, &visible_indices, self.collapsed_dirs);
            let scroll = cache.list(tree.len(), px(file_row_height(t)));
            tree_body(
                TreeBodyState {
                    menu_anchor: self.menu_anchor,
                    hunks,
                    visible_indices,
                    tree,
                    selected_ix: self.selected_ix,
                    multi_selected: self.multi_selected,
                    drag_source: self.drag_source,
                    collapsed: self.collapsed_dirs.clone(),
                    theme: t.clone(),
                    change_id: self.change_id,
                    review_rollups: self.review_rollups,
                    agent_marked: self.agent_marked,
                    show_review: self.show_review,
                    note_counts: self.note_counts,
                    conflicted: self.conflicted,
                    column_width: self.column_width,
                    pane_active: self.pane_active,
                },
                scroll,
                cx,
            )
        } else {
            flat_body(
                FlatBodyState {
                    hunks,
                    visible_indices,
                    selected_ix: self.selected_ix,
                    multi_selected: self.multi_selected,
                    drag_source: self.drag_source,
                    theme: t.clone(),
                    scroll: self.scroll,
                    change_id: self.change_id,
                    review_rollups: self.review_rollups,
                    agent_marked: self.agent_marked,
                    show_review: self.show_review,
                    note_counts: self.note_counts,
                    conflicted: self.conflicted,
                    column_width: self.column_width,
                    pane_active: self.pane_active,
                },
                cx,
            )
        }
    }
}
