use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gpui::{
    AnyElement, App, ClickEvent, Context, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, SharedString, StatefulInteractiveElement, Styled,
    UniformListScrollHandle, Window, div, px, uniform_list,
};
use jayjay_core::DiffHunk;
use jayjay_core::diff::ColumnCount;
use jayjay_review::ReviewFileRollup;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use super::row::{
    FILE_TEXT_INSET, FileRowHandlers, FileRowState, agent_badge, attach_file_drag,
    file_name_opacity, file_row_drag, file_row_height, file_text_content, file_text_limits,
    finish_file_row, review_checkbox, row_bg, row_separator,
};
use super::view::FileDragSource;
use crate::app::theme::{Theme, ui_size};
use crate::repo::window::RepoWindow;
use crate::ui::primitives::no_scrollbar_gutter;

pub(crate) fn middle_elide(s: &str, max_cols: ColumnCount) -> String {
    if ColumnCount::from_len(s.width()) <= max_cols {
        return s.to_owned();
    }
    let keep = max_cols.saturating_sub(ColumnCount::ONE);
    if keep.is_zero() {
        return "…".to_owned();
    }
    let head_cols = ColumnCount::new(keep.get() / 2);
    let tail_cols = keep.saturating_sub(head_cols);
    let head: String = fit_cols(s.graphemes(true), head_cols).concat();
    let tail: String = fit_cols(s.graphemes(true).rev(), tail_cols)
        .into_iter()
        .rev()
        .collect();
    format!("{head}…{tail}")
}

/// GPUI text only tail-truncates, so elide the leading run manually where the tail matters.
pub(crate) fn head_elide(s: &str, max_cols: ColumnCount) -> String {
    if ColumnCount::from_len(s.width()) <= max_cols {
        return s.to_owned();
    }
    let keep = max_cols.saturating_sub(ColumnCount::ONE);
    if keep.is_zero() {
        return "…".to_owned();
    }
    let tail: String = fit_cols(s.graphemes(true).rev(), keep)
        .into_iter()
        .rev()
        .collect();
    format!("…{tail}")
}

fn fit_cols<'a>(graphemes: impl Iterator<Item = &'a str>, budget: ColumnCount) -> Vec<&'a str> {
    let mut used = ColumnCount::ZERO;
    graphemes
        .take_while(|grapheme| {
            used = used.saturating_add(ColumnCount::from_len(grapheme.width()));
            used <= budget
        })
        .collect()
}

pub(super) struct FlatBodyState {
    pub(super) hunks: Arc<Vec<DiffHunk>>,
    pub(super) visible_indices: Arc<Vec<usize>>,
    pub(super) selected_ix: Option<usize>,
    pub(super) multi_selected: Arc<HashSet<usize>>,
    pub(super) drag_source: Option<FileDragSource>,
    pub(super) theme: Theme,
    pub(super) scroll: UniformListScrollHandle,
    pub(super) change_id: Option<String>,
    pub(super) review_rollups: Arc<HashMap<String, ReviewFileRollup>>,
    pub(super) agent_marked: Arc<HashSet<String>>,
    pub(super) show_review: bool,
    pub(super) note_counts: Arc<HashMap<String, usize>>,
    pub(super) conflicted: Arc<HashSet<String>>,
    pub(super) column_width: f32,
    pub(super) pane_active: bool,
}

pub(super) fn flat_body(state: FlatBodyState, cx: &mut Context<RepoWindow>) -> AnyElement {
    let FlatBodyState {
        hunks,
        visible_indices,
        selected_ix,
        multi_selected,
        drag_source,
        theme,
        scroll,
        change_id,
        review_rollups,
        agent_marked,
        show_review,
        note_counts,
        conflicted,
        column_width,
        pane_active,
    } = state;
    let count = visible_indices.len();
    let fixed_chrome = if show_review { 80.0 } else { 56.0 };
    let text_px = (column_width - theme.scaled_font_size(fixed_chrome)).max(80.0);
    let (basename_cols, path_cols) = file_text_limits(text_px, &theme);
    let list = uniform_list(
        "files-flat",
        count,
        cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
            let theme = theme.clone();
            let change_id = change_id.clone();
            let visible_indices = visible_indices.clone();
            let note_counts = note_counts.clone();
            let multi_selected = multi_selected.clone();
            let review_rollups = review_rollups.clone();
            let agent_marked = agent_marked.clone();
            let conflicted = conflicted.clone();
            range
                .map(|ix| {
                    let hunk_ix = visible_indices[ix];
                    let is_selected =
                        selected_ix == Some(hunk_ix) || multi_selected.contains(&hunk_ix);
                    let hunk = &hunks[hunk_ix];
                    let path = hunk.path.clone();
                    let identity = hunk.review_identity.clone();
                    let show_review = show_review && !identity.is_empty();
                    let path_for_review = path.clone();
                    let identity_for_review = identity.clone();
                    let change_for_review = change_id.clone();
                    let review_rollup = review_rollups
                        .get(&path)
                        .copied()
                        .unwrap_or(ReviewFileRollup::Unreviewed);
                    let note_count = note_counts.get(&path).copied().unwrap_or(0);
                    flat_file_row(
                        FileRowState {
                            hunk,
                            is_selected,
                            pane_active,
                            review_rollup,
                            agent_marked: review_rollup != ReviewFileRollup::Unreviewed
                                && agent_marked.contains(&path),
                            show_review,
                            has_conflict: conflicted.contains(&path)
                                || hunk.is_conflict_only_placeholder(),
                            note_count,
                            ix: hunk_ix,
                            theme: &theme,
                        },
                        basename_cols,
                        path_cols,
                        FileRowHandlers {
                            menu_anchor: (selected_ix == Some(hunk_ix))
                                .then(|| this.selected_file_bounds.clone()),
                            drag: file_row_drag(
                                drag_source.as_ref(),
                                hunk,
                                &multi_selected,
                                hunk_ix,
                            ),
                            on_click: cx.listener(move |view, event: &ClickEvent, _window, cx| {
                                view.handle_file_row_click(hunk_ix, event.modifiers(), cx);
                            }),
                            on_right_click: cx.listener(
                                move |view, ev: &MouseDownEvent, _w, cx| {
                                    view.open_file_context_menu(&path, ev.position, cx);
                                },
                            ),
                            on_review_click: cx.listener(
                                move |view, _event: &ClickEvent, _w, cx| {
                                    if let Some(cid) = change_for_review.clone() {
                                        view.toggle_file_reviewed(
                                            cid,
                                            path_for_review.clone(),
                                            identity_for_review.clone(),
                                            cx,
                                        );
                                    }
                                },
                            ),
                        },
                    )
                })
                .collect()
        }),
    )
    .track_scroll(&scroll);
    no_scrollbar_gutter(list).h_full().into_any_element()
}

fn flat_file_row<F, FR, FRev>(
    state: FileRowState<'_>,
    basename_cols: ColumnCount,
    path_cols: ColumnCount,
    handlers: FileRowHandlers<F, FR, FRev>,
) -> AnyElement
where
    F: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    FR: Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    FRev: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    let FileRowState {
        hunk,
        is_selected,
        pane_active,
        review_rollup,
        agent_marked,
        show_review,
        ix,
        theme,
        ..
    } = state;
    let FileRowHandlers {
        menu_anchor,
        drag,
        on_click,
        on_right_click,
        on_review_click,
    } = handlers;
    let bg_row = row_bg(is_selected, pane_active, theme);

    let basename = middle_elide(
        hunk.path.rsplit('/').next().unwrap_or(&hunk.path),
        basename_cols,
    );
    let name_opacity = file_name_opacity(show_review, review_rollup);
    let content = file_text_content(
        SharedString::from(basename),
        hunk,
        path_cols,
        name_opacity,
        agent_marked.then(|| agent_badge(&hunk.path, theme)),
        theme,
    );

    let row = attach_file_drag(
        div()
            .id(("file", ix))
            .debug_selector(move || format!("file-row-{ix}"))
            .flex()
            .flex_row()
            .items_center()
            .w_full()
            .h(px(file_row_height(theme)))
            .gap(ui_size(8.))
            .mx(ui_size(4.))
            .px(ui_size(6.))
            .rounded_md()
            .bg(bg_row)
            .relative()
            .children(menu_anchor.map(crate::repo::window::context_menu::row_bounds))
            .cursor_pointer()
            .on_click(on_click)
            .on_mouse_down(MouseButton::Right, on_right_click)
            .child(row_separator(6. + FILE_TEXT_INSET, theme)),
        drag,
    );
    let review_mark = show_review.then(|| {
        review_checkbox(
            ("review-flat", ix),
            review_rollup,
            agent_marked,
            theme,
            on_review_click,
        )
    });
    finish_file_row(row, &state, content, review_mark)
}

#[cfg(test)]
mod tests {
    use jayjay_core::diff::ColumnCount;

    #[test]
    fn head_elide_keeps_the_tail() {
        assert_eq!(
            super::head_elide("src/main.rs", ColumnCount::new(20)),
            "src/main.rs"
        );
        assert_eq!(
            super::head_elide("very/deep/path/file.rs", ColumnCount::new(9)),
            "…/file.rs"
        );
        assert_eq!(super::head_elide("abcdef", ColumnCount::ONE), "…");
    }

    #[test]
    fn elide_budgets_wide_glyphs_as_two_cells() {
        assert_eq!(
            super::head_elide("文档/设计说明.md", ColumnCount::new(12)),
            "…设计说明.md"
        );
        assert_eq!(
            super::middle_elide("设计说明书.md", ColumnCount::new(9)),
            "设计….md"
        );
    }
}
