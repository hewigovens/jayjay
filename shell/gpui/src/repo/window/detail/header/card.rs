mod cells;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Styled, div, px, rgb,
};
use jayjay_core::{ChangeInfo, DescriptionLayout, DetailsCell, DetailsGrid};

use super::DetailHeaderState;
use crate::app::theme::{Theme, ui_size};
use crate::diff::DETAIL_INSET;
use crate::repo::RepoWindow;
use cells::cells;

const PADDING_X: f32 = 14.;
const PADDING_Y: f32 = 8.;
const LINE_HEIGHT: f32 = 20.;
const LINE_GAP: f32 = 2.;
const ACTIONS_GAP: f32 = 6.;

/// The height of the card, whose lines never wrap.
pub(crate) fn height(change: &ChangeInfo, t: &Theme) -> f32 {
    let lines = change.details_line_count() as f32;
    lines * line_height(t)
        + (lines - 1.) * t.scaled_font_size(LINE_GAP)
        + 2. * t.scaled_font_size(PADDING_Y)
        + 2.
}

fn line_height(t: &Theme) -> f32 {
    LINE_HEIGHT * t.details_scale()
}

/// The expanded header's details, ended by the diff actions: a card beside the description, aligned columns below it.
pub(super) fn details(
    state: &DetailHeaderState<'_>,
    layout: &DescriptionLayout,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let cells = cells(state, layout.card_beside_text, t, cx);
    let actions = |compact, cx: &mut Context<RepoWindow>| {
        state
            .diff_actions
            .render(compact, state.focused, t, cx)
            .map(|actions| {
                div()
                    .debug_selector(|| "detail-actions".to_owned())
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(px(line_height(t)))
                    .child(actions)
            })
    };
    let actions_width = state.diff_actions.width(false, t, cx);
    let column = || div().flex().flex_col().gap(ui_size(LINE_GAP));
    if layout.card_beside_text {
        let card = column()
            .debug_selector(|| "detail-card".to_owned())
            .flex_none()
            .px(ui_size(PADDING_X))
            .py(ui_size(PADDING_Y))
            .rounded(ui_size(14.))
            .border_1()
            .border_color(rgb(t.border))
            .bg(rgb(t.row_alt_bg))
            .children(cells.into_iter().map(|cell| cell.content));
        return div()
            .flex()
            .flex_col()
            .flex_none()
            .self_stretch()
            .justify_between()
            .items_end()
            .gap(ui_size(ACTIONS_GAP))
            .w(px(layout.card_width))
            .child(card.w_full())
            .children(actions(actions_width > layout.card_width, cx))
            .into_any_element();
    }

    let width = state.detail_width - 2. * t.scaled_font_size(DETAIL_INSET);
    let sizes: Vec<DetailsCell> = cells.iter().map(|cell| cell.size).collect();
    let grid = DetailsGrid::new(&sizes, width, actions_width, t.details_scale());
    let mut columns: Vec<Vec<AnyElement>> = grid.column_widths.iter().map(|_| Vec::new()).collect();
    for (cell, position) in cells.into_iter().zip(&grid.positions) {
        let column = &mut columns[position.column as usize];
        // Every line is equally tall, so blanks keep the columns level.
        column.resize_with(position.line as usize, || {
            div().h(px(line_height(t))).into_any_element()
        });
        column.push(cell.content);
    }
    let columns = div()
        .debug_selector(|| "detail-card".to_owned())
        .flex()
        .min_w_0()
        .gap(px(grid.column_gap))
        .children(
            columns
                .into_iter()
                .zip(&grid.column_widths)
                .map(|(cells, width)| column().flex_none().w(px(width.ceil())).children(cells)),
        );
    div()
        .flex()
        .flex_none()
        .map(|el| {
            if grid.actions_beside {
                el.items_end().justify_between()
            } else {
                el.flex_col().gap(ui_size(LINE_GAP))
            }
        })
        .child(columns)
        .children(actions(actions_width > width, cx).map(|actions| actions.self_end()))
        .into_any_element()
}
