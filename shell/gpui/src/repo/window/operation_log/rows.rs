use std::sync::Arc;

use gpui::{
    AnyElement, ClickEvent, Context, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, StatefulInteractiveElement, Styled, canvas, uniform_list,
};
use jayjay_core::OpLogEntry;

use crate::app::theme::Theme;
use crate::repo::window::{HistoryRow, PanelBoundsSlot, RepoWindow};
use crate::ui::primitives::no_scrollbar_gutter;

pub(super) fn operation_list(
    view: &RepoWindow,
    width: f32,
    theme: Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let pane = &view.operation_log;
    let count = pane
        .seen
        .as_ref()
        .map_or(0, |operations| operations.entries().len());
    let theme = Arc::new(theme);
    let list = uniform_list(
        "operation-log",
        count,
        cx.processor(move |view, range: std::ops::Range<usize>, _w, cx| {
            let pane = &view.operation_log;
            let Some(operations) = pane.seen.clone() else {
                return Vec::new();
            };
            pane.selected_bounds.set(None);
            range
                .filter_map(|ix| operations.entries().get(ix))
                .map(|entry| {
                    let selected = pane.selected.as_deref() == Some(entry.id.as_str());
                    let bounds = selected.then(|| pane.selected_bounds.clone());
                    operation_row(entry, bounds, width, &theme, cx)
                })
                .collect()
        }),
    )
    .track_scroll(&pane.scroll);
    no_scrollbar_gutter(list).h_full().into_any_element()
}

fn operation_row(
    entry: &OpLogEntry,
    selected_bounds: Option<PanelBoundsSlot>,
    width: f32,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let selected = selected_bounds.is_some();
    let select_id = entry.id.id.clone();
    let menu_id = select_id.clone();
    HistoryRow::operation(entry)
        .render(selected, Some(width), t, cx)
        .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
            window.focus(&view.operation_log.focus, cx);
            view.select_operation(select_id.clone(), cx);
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |view, event: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                window.focus(&view.operation_log.focus, cx);
                view.open_operation_menu(menu_id.clone(), event.position, cx);
            }),
        )
        .children(selected_bounds.map(|slot| {
            canvas(move |bounds, _, _| slot.set(Some(bounds)), |_, _, _, _| {})
                .absolute()
                .size_full()
        }))
        .into_any_element()
}
