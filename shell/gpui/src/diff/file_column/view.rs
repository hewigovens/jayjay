use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gpui::{
    AnyElement, Context, FocusHandle, IntoElement, ParentElement, ScrollHandle, Styled,
    UniformListScrollHandle, div, rgb,
};
use jayjay_core::DiffHunk;
use jayjay_review::{ReviewFileRollup, ReviewMode};

use super::flat::{FlatBodyState, flat_body};
use super::header::{FileHeaderState, file_column_divider, file_column_header, file_filter_bar};
use super::tree::{TreeBodyState, tree_body};
use crate::app::config;
use crate::app::theme::theme;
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
    pub(crate) tree_scroll: ScrollHandle,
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

pub fn file_column(state: FileColumnState<'_>, cx: &mut Context<RepoWindow>) -> AnyElement {
    let FileColumnState {
        menu_anchor,
        hunks,
        selected_ix,
        multi_selected,
        drag_source,
        loading,
        collapsed_dirs,
        scroll,
        tree_scroll,
        change_id,
        review_rollups,
        agent_marked,
        reviewed_count,
        show_review,
        review_mode,
        hide_reviewed,
        note_counts,
        conflicted,
        notes_only,
        file_filter,
        file_filter_focus,
        visible_indices,
        column_width,
        tree_cache,
        pane_active,
        shows_all_files,
        focused,
    } = state;
    let t = theme(cx).clone();
    let cfg = config::current(cx);
    let tree_mode = cfg.diff.tree_file_list;
    let active_note_count: usize = note_counts.values().sum();

    let hunks = match hunks {
        Some(h) if !h.is_empty() => h,
        _ => {
            let mut column = div()
                .flex()
                .flex_col()
                .size_full()
                .bg(rgb(t.detail_bg))
                .child(file_column_header(
                    FileHeaderState {
                        reviewed: 0,
                        agent_marked: 0,
                        count: 0,
                        visible_count: 0,
                        loading,
                        show_review,
                        review_mode,
                        hide_reviewed,
                        active_note_count: 0,
                        notes_only: false,
                        file_filter_active: file_filter.is_some(),
                        file_filter_has_query: file_filter.is_some_and(|input| !input.is_empty()),
                        tree_mode,
                        shows_all_files,
                        focused,
                    },
                    cx,
                    &t,
                ));
            if let Some(input) = file_filter {
                column = column.child(file_filter_bar(input, &file_filter_focus, cx, &t));
            }
            column = column.child(file_column_divider(None, &t));
            if loading {
                column = column.child(loading_status(
                    jayjay_i18n::diff::loading_files_ellipsis(),
                    &t,
                ));
            }
            return column.into_any_element();
        }
    };

    let count = hunks.len();
    let visible_indices = visible_indices.unwrap_or_else(|| Arc::new((0..count).collect()));
    let visible_count = visible_indices.len();

    let file_filter_has_query = file_filter.is_some_and(|input| !input.is_empty());
    let body = if visible_count == 0 {
        div().into_any_element()
    } else if tree_mode {
        let tree = tree_cache
            .borrow_mut()
            .visible(&hunks, &visible_indices, collapsed_dirs);
        tree_body(
            TreeBodyState {
                menu_anchor,
                hunks: hunks.clone(),
                visible_indices: visible_indices.clone(),
                tree,
                selected_ix,
                multi_selected,
                drag_source,
                collapsed: collapsed_dirs.clone(),
                theme: t.clone(),
                scroll: tree_scroll,
                change_id: change_id.clone(),
                review_rollups: review_rollups.clone(),
                agent_marked: agent_marked.clone(),
                show_review,
                note_counts: note_counts.clone(),
                conflicted: conflicted.clone(),
                column_width,
                pane_active,
            },
            cx,
        )
    } else {
        flat_body(
            FlatBodyState {
                hunks: hunks.clone(),
                visible_indices: visible_indices.clone(),
                selected_ix,
                multi_selected,
                drag_source,
                theme: t.clone(),
                scroll,
                change_id: change_id.clone(),
                review_rollups: review_rollups.clone(),
                agent_marked: agent_marked.clone(),
                show_review,
                note_counts: note_counts.clone(),
                conflicted: conflicted.clone(),
                column_width,
                pane_active,
            },
            cx,
        )
    };

    let header = FileHeaderState {
        reviewed: reviewed_count,
        agent_marked: agent_marked
            .iter()
            .filter(|path| {
                review_rollups
                    .get(*path)
                    .is_some_and(|rollup| *rollup != ReviewFileRollup::Unreviewed)
            })
            .count(),
        count,
        visible_count,
        loading,
        show_review,
        review_mode,
        hide_reviewed,
        active_note_count,
        notes_only,
        file_filter_active: file_filter.is_some(),
        file_filter_has_query,
        tree_mode,
        shows_all_files,
        focused,
    };
    let progress = header.shows_review_bar().then_some((reviewed_count, count));
    let mut column = div()
        .flex()
        .flex_col()
        .size_full()
        .bg(rgb(t.detail_bg))
        .child(file_column_header(header, cx, &t));
    if let Some(input) = file_filter {
        column = column.child(file_filter_bar(input, &file_filter_focus, cx, &t));
    }
    column
        .child(file_column_divider(progress, &t))
        .child(body)
        .into_any_element()
}
