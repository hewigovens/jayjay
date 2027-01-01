use gpui::{
    AnyElement, AppContext, ClickEvent, Context, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, div, px, rgb,
};
use jayjay_core::DiffEditDestination;
use jayjay_core::diff::LineCount;

use super::cards::diff_edit_body;
use crate::app::fonts::CodeText as _;
use crate::app::theme::{Theme, ui_size};
use crate::repo::window::RepoWindow;
use crate::repo::window::dag_drag::{DagDrag, DagDragGhost};
use crate::ui::icons::{glyph, icon};
use crate::ui::primitives::{button, divider_h};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffEditSnapshot {
    pub(crate) active: bool,
    pub working_copy: bool,
    pub description: String,
    pub destinations: Vec<DiffEditDestination>,
    pub(crate) selected_files: usize,
    pub(crate) selected_lines: LineCount,
}

pub(crate) fn diff_edit_view(
    view: &mut RepoWindow,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let header = header(view, t, cx);
    let body = diff_edit_body(view, t, cx);
    let action_bar = action_bar(view, t, cx);
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .child(header)
        .child(divider_h(t))
        .child(body)
        .child(action_bar)
        .into_any_element()
}

fn header(view: &RepoWindow, t: &Theme, cx: &mut Context<RepoWindow>) -> AnyElement {
    let rev = view.diff_edit.change_id.as_deref().unwrap_or_default();
    let rev = rev.chars().take(12).collect::<String>();
    let selecting = view.diff_edit_selecting_all();
    let deselect = view.diff_edit_should_deselect();
    let toggle_label = if selecting {
        jayjay_i18n::repo::selecting_ellipsis()
    } else if deselect {
        jayjay_i18n::repo::deselect_all()
    } else {
        jayjay_i18n::repo::select_all()
    };
    let mut toggle = button("diff-edit-select-all", toggle_label, t, false);
    if !selecting {
        toggle = toggle.on_click(cx.listener(|view, _, _, cx| view.toggle_diff_edit_all(cx)));
    }
    let collapse_all = button(
        "diff-edit-collapse-all",
        jayjay_i18n::repo::collapse_all(),
        t,
        false,
    )
    .on_click(cx.listener(|view, _, _, cx| view.collapse_all_diff_edit(cx)));
    let expand_all = button(
        "diff-edit-expand-all",
        jayjay_i18n::repo::expand_all(),
        t,
        false,
    )
    .on_click(cx.listener(|view, _, _, cx| view.expand_all_diff_edit(cx)));
    div()
        .flex()
        .items_center()
        .gap(ui_size(12.))
        .px(ui_size(18.))
        .py(ui_size(12.))
        .bg(rgb(t.header_bg))
        .child(icon(glyph::SLIDERS_HORIZONTAL, 15., t.fg))
        .child(
            div()
                .text_size(ui_size(15.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child(jayjay_i18n::repo::diff_edit()),
        )
        .child(div().code_text(12., t).text_color(rgb(t.fg_dim)).child(rev))
        .child(div().flex_1())
        .child(collapse_all)
        .child(expand_all)
        .child(toggle)
        .child(
            button("diff-edit-cancel", jayjay_i18n::common::cancel(), t, false)
                .debug_selector(|| "diff-edit-cancel".to_owned())
                .on_click(cx.listener(|view, _: &ClickEvent, _, cx| view.exit_diff_edit(cx))),
        )
        .into_any_element()
}

fn action_bar(view: &RepoWindow, t: &Theme, cx: &mut Context<RepoWindow>) -> AnyElement {
    let working_copy = view.diff_edit.working_copy;
    let summary = view.diff_edit_selection_text();
    let drag_handle = selection_drag_handle(view, t, cx);
    let mut row = div()
        .flex()
        .items_center()
        .gap(ui_size(8.))
        .px(ui_size(18.))
        .py(ui_size(10.))
        .bg(rgb(t.header_bg))
        .child(
            div()
                .text_size(ui_size(12.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .child(summary),
        )
        .children(drag_handle)
        .child(div().flex_1());
    let description = view
        .diff_edit
        .message
        .lines()
        .next()
        .filter(|line| !line.trim().is_empty())
        .map(str::to_owned)
        .unwrap_or_else(jayjay_i18n::repo::add_description_ellipsis);
    row = row.child(
        div()
            .id("diff-edit-description")
            .debug_selector(|| "diff-edit-description".to_owned())
            .w(ui_size(260.))
            .h(px(t.scaled_control_height(28., 11.)))
            .px(ui_size(7.))
            .flex()
            .items_center()
            .gap(ui_size(6.))
            .overflow_hidden()
            .whitespace_nowrap()
            .rounded_md()
            .bg(rgb(t.toggle_inactive_bg))
            .text_color(rgb(t.toggle_inactive_fg))
            .text_size(ui_size(11.))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(t.row_alt_bg)))
            .on_click(cx.listener(|view, _, _, cx| {
                view.open_diff_edit_description(cx);
            }))
            .child(icon(glyph::PENCIL, 13., t.fg_dim))
            .child(description),
    );
    row = if working_copy {
        row.child(destination_button(
            "diff-edit-commit",
            jayjay_i18n::diff::edit_commit_selected(),
            DiffEditDestination::NewParent,
            true,
            t,
            cx,
        ))
    } else {
        row.child(destination_button(
            "diff-edit-child",
            jayjay_i18n::repo::create_new_child_change(),
            DiffEditDestination::NewChild,
            true,
            t,
            cx,
        ))
        .child(destination_button(
            "diff-edit-parallel",
            jayjay_i18n::repo::create_parallel_change(),
            DiffEditDestination::NewParallel,
            false,
            t,
            cx,
        ))
        .child(destination_button(
            "diff-edit-move",
            jayjay_i18n::menu::move_to_working_copy(),
            DiffEditDestination::MoveToWorkingCopy,
            false,
            t,
            cx,
        ))
    };
    row = row
        .child(
            button(
                "diff-edit-move-into-change",
                jayjay_i18n::menu::move_into_change(),
                t,
                false,
            )
            .debug_selector(|| "diff-edit-move-into-change".to_owned())
            .on_click(cx.listener(|view, _, _, cx| view.open_move_diff_edit_picker(cx))),
        )
        .child(destination_button(
            "diff-edit-done",
            jayjay_i18n::repo::done(),
            DiffEditDestination::RemoveFromSource,
            false,
            t,
            cx,
        ));
    div()
        .flex()
        .flex_col()
        .child(divider_h(t))
        .child(row)
        .into_any_element()
}

fn selection_drag_handle(
    view: &RepoWindow,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> Option<gpui::Stateful<gpui::Div>> {
    view.diff_edit_drag(cx).map(|drag| {
        div()
            .id("diff-edit-drag-handle")
            .debug_selector(|| "diff-edit-drag-handle".to_owned())
            .h(px(t.scaled_control_height(28., 11.)))
            .px(ui_size(8.))
            .flex()
            .items_center()
            .gap(ui_size(5.))
            .rounded_md()
            .border_1()
            .border_color(rgb(t.border))
            .bg(rgb(t.toggle_inactive_bg))
            .text_color(rgb(t.fg))
            .text_size(ui_size(11.))
            .cursor_move()
            .hover(|s| s.bg(rgb(t.row_alt_bg)))
            .on_drag(drag, |drag: &DagDrag, _offset, _window, cx| {
                cx.new(|_| DagDragGhost::new(drag.clone()))
            })
            .child(icon(glyph::ARROW_CIRCLE_RIGHT, 12., t.fg_dim))
            .child(jayjay_i18n::repo::drag_to_change())
    })
}

fn destination_button(
    id: &'static str,
    label: impl Into<SharedString>,
    destination: DiffEditDestination,
    primary: bool,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    button(id, label, t, primary)
        .on_click(cx.listener(move |view, _, _, cx| view.start_diff_edit_apply(destination, cx)))
        .into_any_element()
}
