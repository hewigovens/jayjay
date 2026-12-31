use std::sync::Arc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, MouseUpEvent, ParentElement,
    Pixels, Styled, div, px, rgb,
};
use jayjay_core::diff::{FileDiff, FilePosition, LinePosition};

use super::context_controls::context_controls;
use super::gutter_mouse::with_right_click_menu;
use super::mouse::{SelectionCell, attach_selection_handlers};
use super::moved_label::moved_label;
use super::review_stripe::review_stripe_cell;
use super::row_anchor::{VisibleRows, scroll_to_row};
use super::row_list::RowPlacement;
use super::state::ReviewDisplayState;
use super::wrap_cache::CachedSbsRows;
use crate::app::fonts;
use crate::app::theme::Theme;
use crate::diff::line::{GutterWidths, REVIEW_STRIPE_WIDTH};
use crate::diff::side_by_side::{sbs_new_content, sbs_new_gutter, sbs_old_content, sbs_old_gutter};
use crate::diff::wrap::wrap_cols_from_bounds;
use crate::diff::{FindHighlights, SbsSide};
use crate::repo::window::{DiffWrapCacheSlot, PanelBoundsSlot, RepoWindow};
use crate::ui::scrollbar::{SCROLLBAR_WIDTH, vertical_uniform_scrollbar};

pub(super) struct SideBySideBodyState<'a> {
    pub(super) file_diff: &'a Arc<FileDiff>,
    pub(super) theme: Theme,
    pub(super) find: Option<FindHighlights>,
    pub(super) placement: RowPlacement,
    pub(super) old_bounds: PanelBoundsSlot,
    pub(super) new_bounds: PanelBoundsSlot,
    pub(super) wrap_cache: &'a DiffWrapCacheSlot,
    pub(super) largest_line_position: Option<LinePosition>,
    pub(super) shows_review: bool,
    pub(super) review: Option<Arc<ReviewDisplayState>>,
}

pub(super) fn side_by_side_body(
    state: SideBySideBodyState<'_>,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let SideBySideBodyState {
        file_diff,
        theme,
        find,
        placement,
        old_bounds,
        new_bounds,
        wrap_cache,
        largest_line_position,
        shows_review,
        review,
    } = state;
    let theme = Arc::new(theme);
    let find = find.filter(|find| find.results.is_for(file_diff));
    let advance = fonts::mono_advance(cx, px(theme.code_font_size()));
    let old_cols = wrap_cols_from_bounds(old_bounds.get(), advance);
    let new_cols = wrap_cols_from_bounds(new_bounds.get(), advance);
    let widths = GutterWidths::new(largest_line_position, advance);
    let label_cols = wrap_cache.borrow_mut().moved_label_cols(file_diff, cx);
    let rows = wrap_cache
        .borrow_mut()
        .side_by_side(file_diff, old_cols, new_cols, label_cols);
    let count = rows.len();
    if let Some(scroll) = placement.scroll()
        && let Some(row) = wrap_cache.borrow_mut().show(VisibleRows::SideBySide {
            diff: file_diff.clone(),
            rows: rows.clone(),
        })
    {
        scroll_to_row(scroll, row, theme.code_line_height());
    }

    let (old_gutter_width, old_gutter) =
        old_gutter_list(&placement, &rows, &theme, widths, shows_review, review, cx);
    let new_gutter = new_gutter_list(cx, file_diff, &placement, &theme, widths, &rows);

    let old_content = sbs_content_list(
        SbsContentState {
            id: "sbs-old-content",
            count,
            rows: rows.clone(),
            theme: theme.clone(),
            find: find.clone(),
            placement: placement.clone(),
            side: SbsSide::Old,
            bounds: old_bounds.clone(),
            advance,
        },
        cx,
    );
    let new_content = sbs_content_list(
        SbsContentState {
            id: "sbs-new-content",
            count,
            rows,
            theme: theme.clone(),
            find,
            placement: placement.clone(),
            side: SbsSide::New,
            bounds: new_bounds.clone(),
            advance,
        },
        cx,
    );

    side_by_side_panels(
        cx,
        placement,
        &theme,
        count,
        SidePanel {
            bounds: old_bounds,
            width: old_gutter_width,
            gutter: old_gutter,
            content: old_content,
        },
        SidePanel {
            bounds: new_bounds,
            width: widths.number,
            gutter: new_gutter,
            content: new_content,
        },
    )
}

fn old_gutter_list(
    placement: &RowPlacement,
    rows: &Arc<CachedSbsRows>,
    theme: &Arc<Theme>,
    widths: GutterWidths,
    shows_review: bool,
    review: Option<Arc<ReviewDisplayState>>,
    cx: &mut Context<RepoWindow>,
) -> (f32, AnyElement) {
    let old_gutter_width = widths.number
        + if shows_review {
            REVIEW_STRIPE_WIDTH
        } else {
            0.
        };

    let rows = rows.clone();
    let theme = theme.clone();

    let gutter = placement.rows(
        "sbs-old-gutter",
        rows.len(),
        theme.code_line_height(),
        cx.processor(move |_view, range: std::ops::Range<usize>, _window, cx| {
            range
                .map(|ix| {
                    let review_cell = shows_review.then(|| {
                        review_stripe_cell(
                            ("review-hunk-sbs", ix),
                            review.as_ref(),
                            review.as_ref().and_then(|review| {
                                review.side_by_side_group(rows[ix].row_position)
                            }),
                            &theme,
                            cx,
                        )
                    });
                    let mut row = div()
                        .flex()
                        .flex_row()
                        .w(px(old_gutter_width))
                        .h(px(theme.code_line_height()));
                    if let Some(cell) = review_cell {
                        row = row.child(cell);
                    }
                    row.child(sbs_old_gutter(&rows[ix].row, &theme, widths))
                        .into_any_element()
                })
                .collect()
        }),
    );
    (old_gutter_width, gutter)
}

fn new_gutter_list(
    cx: &mut Context<RepoWindow>,
    file_diff: &Arc<FileDiff>,
    placement: &RowPlacement,
    theme: &Arc<Theme>,
    widths: GutterWidths,
    rows: &Arc<CachedSbsRows>,
) -> AnyElement {
    let rows = rows.clone();
    let theme = theme.clone();
    let path = file_diff.path.clone();
    placement.rows(
        "sbs-new-gutter",
        rows.len(),
        theme.code_line_height(),
        cx.processor(move |_view, range: std::ops::Range<usize>, _window, cx| {
            range
                .map(|ix| {
                    let gutter = sbs_new_gutter(&rows[ix].row, &theme, widths)
                        .debug_selector(move || format!("sbs-new-gutter-row-{ix}"));
                    match rows.display_line(ix, SbsSide::New) {
                        Some(line) => with_right_click_menu(gutter, path.clone(), line, cx),
                        None => gutter,
                    }
                    .into_any_element()
                })
                .collect()
        }),
    )
}

struct SidePanel {
    bounds: PanelBoundsSlot,
    width: f32,
    gutter: AnyElement,
    content: AnyElement,
}
fn side_by_side_panels(
    cx: &mut Context<RepoWindow>,
    placement: RowPlacement,
    theme: &Theme,
    count: usize,
    old: SidePanel,
    new: SidePanel,
) -> AnyElement {
    let gutter_panel = |list: AnyElement, width: f32| {
        div()
            .flex_none()
            .w(px(width))
            .h_full()
            .bg(rgb(theme.diff_gutter_bg))
            .border_r_1()
            .border_color(rgb(theme.border))
            .child(list)
    };
    let content_panel =
        |list: AnyElement, bounds: PanelBoundsSlot, side: SbsSide, cx: &mut Context<RepoWindow>| {
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .h_full()
                .bg(rgb(theme.diff_context_bg))
                .child(placement.bounds_capture(bounds))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(move |v, _: &MouseUpEvent, _, cx| {
                        if v.diff
                            .selection
                            .is_some_and(|s| s.side == side && s.dragging)
                        {
                            v.finish_diff_selection(cx);
                        }
                    }),
                )
                .child(list)
        };
    let scrollbar = placement.scroll().and_then(|scroll| {
        vertical_uniform_scrollbar(
            scroll,
            px(count as f32 * theme.code_line_height()),
            theme,
            cx,
        )
    });

    div()
        .relative()
        .flex()
        .flex_row()
        .h_full()
        .min_h_0()
        .when(scrollbar.is_some(), |body| body.pr(px(SCROLLBAR_WIDTH)))
        .child(gutter_panel(old.gutter, old.width))
        .child(content_panel(old.content, old.bounds, SbsSide::Old, cx))
        .child(div().flex_none().w(px(1.)).h_full().bg(rgb(theme.border)))
        .child(gutter_panel(new.gutter, new.width))
        .child(content_panel(new.content, new.bounds, SbsSide::New, cx))
        .children(scrollbar)
        .into_any_element()
}

struct SbsContentState {
    id: &'static str,
    count: usize,
    rows: Arc<CachedSbsRows>,
    theme: Arc<Theme>,
    find: Option<FindHighlights>,
    placement: RowPlacement,
    side: SbsSide,
    bounds: PanelBoundsSlot,
    advance: Pixels,
}

fn sbs_content_list(state: SbsContentState, cx: &mut Context<RepoWindow>) -> AnyElement {
    let SbsContentState {
        id,
        count,
        rows,
        theme,
        find,
        placement,
        side,
        bounds,
        advance,
    } = state;
    let shows_selection = placement.shows_selection();
    placement.rows(
        id,
        count,
        theme.code_line_height(),
        cx.processor(move |view, range: std::ops::Range<usize>, _window, cx| {
            let sel = view.diff.selection.filter(|_| shows_selection);
            range
                .map(|ix| {
                    let row = &rows[ix];
                    let view = if matches!(side, SbsSide::Old) {
                        &row.old
                    } else {
                        &row.new
                    };
                    let selection_cols = sel.and_then(|s| {
                        if s.side == side {
                            s.col_span_for(row.row_position, view.line_columns)
                                .and_then(|cols| cols.within(view.columns))
                        } else {
                            None
                        }
                    });
                    let matches = find
                        .as_ref()
                        .map_or_else(Vec::new, |find| rows.find_matches(ix, side, find));
                    let cell = if matches!(side, SbsSide::Old) {
                        sbs_old_content(&row.row, &theme, &matches)
                    } else {
                        sbs_new_content(&row.row, &theme, &matches)
                    };
                    if let Some(region) = row.row.context_region {
                        let scope = if matches!(side, SbsSide::Old) {
                            "sbs-old"
                        } else {
                            "sbs-new"
                        };
                        return cell
                            .child(context_controls(scope, region, &theme, cx))
                            .into_any_element();
                    }
                    // Relative so the selection overlay and moved marker can sit on top.
                    let mut cell = div().relative().flex_1().min_w_0().h_full().child(cell);
                    if let Some(cols) = selection_cols {
                        cell =
                            cell.child(crate::diff::line::selection_overlay(cols, advance, &theme));
                    }
                    let (row_side, marker_id) = match side {
                        SbsSide::Old => (&row.row.old, "moved-sbs-old"),
                        _ => (&row.row.new, "moved-sbs-new"),
                    };
                    if let Some(moved) = row_side.moved {
                        cell = cell.children(moved_label(
                            (marker_id, ix),
                            moved,
                            row_side.style,
                            row_side.line_position.is_some(),
                            &theme,
                            cx,
                        ));
                    }
                    attach_selection_handlers(
                        cell,
                        SelectionCell {
                            start: FilePosition::new(row.row_position, view.columns.start()),
                            side,
                            advance,
                            bounds: bounds.clone(),
                            extends: shows_selection,
                        },
                        cx,
                    )
                    .into_any_element()
                })
                .collect()
        }),
    )
}
