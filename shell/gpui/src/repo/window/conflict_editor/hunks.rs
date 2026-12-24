use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};
use jayjay_core::{ConflictEditorData, MergeHunkChoice, MergeHunkSource};

use crate::app::actions::{MergeNextHunk, MergePreviousHunk, MergeUseLeftHunk, MergeUseRightHunk};
use crate::app::key_caps::KeyCaps;
use crate::app::theme::{Theme, ui_size};
use crate::merge_editor::HunkCards;
use crate::merge_editor::scroll::MergeSynchronized as _;
use crate::ui::primitives::checkbox_row;
use crate::ui::segmented::{segment, segmented};

use super::RepoWindow;

pub(super) fn conflict_result_section(
    view: &RepoWindow,
    data: &ConflictEditorData,
    result_text: &str,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let has_hunks = !data.hunks.is_empty();
    let raw = view.conflict_editor.show_raw || !has_hunks;
    let header = div()
        .flex()
        .items_center()
        .gap(ui_size(6.))
        .h(px(t.scaled_control_height(36., 11.)))
        .px(ui_size(10.))
        .bg(rgb(t.header_bg))
        .border_b_1()
        .border_color(rgb(t.border))
        .child(
            div()
                .text_size(ui_size(11.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child(jayjay_i18n::repo::result()),
        )
        .children(has_hunks.then(|| {
            segmented(
                [
                    ("conflict-result-hunks", jayjay_i18n::repo::hunks(), false),
                    ("conflict-result-raw", jayjay_i18n::repo::raw(), true),
                ]
                .map(|(id, label, show_raw)| {
                    segment(id, label, raw == show_raw, t).on_click(cx.listener(
                        move |view, _, window, cx| {
                            view.set_conflict_result_raw(show_raw, window, cx)
                        },
                    ))
                }),
                t,
            )
        }))
        .children((!raw).then(|| {
            checkbox_row(
                "conflict-unresolved-only",
                jayjay_i18n::merge::unresolved_only(),
                view.conflict_editor.sync.hunk_list.filtered.is_some(),
                t,
            )
            .on_click(cx.listener(|view, _, window, cx| {
                let state = &mut view.conflict_editor;
                let (Some(data), Some(result)) = (&state.data, &state.result) else {
                    return;
                };
                let target = state.sync.toggle_filter(
                    &data.hunks,
                    &result.read(cx).text(),
                    state.selected_hunk,
                );
                cx.on_next_frame(window, move |view, window, cx| {
                    view.select_conflict_hunk(target, window, cx)
                });
                cx.notify();
            }))
        }))
        .child(div().flex_1())
        .child(
            div()
                .text_size(ui_size(11.))
                .min_w_0()
                .truncate()
                .text_color(rgb(t.fg_dim))
                .child(if raw {
                    jayjay_i18n::repo::edit_markers_directly_unresolved_markers_save()
                } else if data.left.label.is_none() && data.right.label.is_none() {
                    jayjay_i18n::repo::select_hunk_hint(
                        &KeyCaps::label(&MergeUseLeftHunk, cx),
                        &KeyCaps::label(&MergeUseRightHunk, cx),
                    )
                } else {
                    format!(
                        "{} {}    {} {}",
                        KeyCaps::label(&MergeUseLeftHunk, cx),
                        data.side_name(MergeHunkSource::Left),
                        KeyCaps::label(&MergeUseRightHunk, cx),
                        data.side_name(MergeHunkSource::Right)
                    )
                }),
        );

    let body = if raw {
        // Keep the editor mounted while a rehighlight is pending: unmounting the focused TextArea drops keystrokes and routes Escape to the window.
        div()
            .id("conflict-editor-result-scroll")
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .children(view.conflict_editor.result.clone())
            .into_any_element()
    } else {
        hunk_list(view, data, result_text, t, cx)
    };

    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .child(header)
        .child(body)
        .into_any_element()
}

fn hunk_list(
    view: &RepoWindow,
    data: &ConflictEditorData,
    result_text: &str,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let cards = HunkCards {
        sync: &view.conflict_editor.sync,
        data: Some(data),
        hunks: &data.hunks,
        diffs: &view.conflict_editor.hunk_diffs,
        result: result_text,
    }
    .render(
        t,
        cx,
        RepoWindow::select_conflict_hunk,
        RepoWindow::use_conflict_hunk,
    );
    view.merge_hunk_list("conflict-hunks-scroll", cards, cx)
        .on_action(cx.listener(|view, _: &MergeUseLeftHunk, window, cx| {
            view.use_selected_conflict_hunk(MergeHunkChoice::Left, window, cx);
        }))
        .on_action(cx.listener(|view, _: &MergeUseRightHunk, window, cx| {
            view.use_selected_conflict_hunk(MergeHunkChoice::Right, window, cx);
        }))
        .on_action(cx.listener(|view, _: &MergePreviousHunk, window, cx| {
            view.move_conflict_hunk(-1, window, cx);
        }))
        .on_action(cx.listener(|view, _: &MergeNextHunk, window, cx| {
            view.move_conflict_hunk(1, window, cx);
        }))
        .into_any_element()
}
