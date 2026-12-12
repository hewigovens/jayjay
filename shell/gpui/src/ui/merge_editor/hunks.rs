use gpui::{
    AnyElement, App, Div, InteractiveElement, IntoElement, ParentElement, Role, ScrollHandle,
    SharedString, Stateful, StatefulInteractiveElement, Styled, div, px, rgb,
};
use jayjay_core::diff::{DiffLine, DiffSpanStyle, FileDiff};
use jayjay_core::{ConflictEditorData, MergeEditorHunk, MergeHunkSource};

use crate::app::actions::{MergeUseLeftHunk, MergeUseRightHunk};
use crate::app::fonts::CodeText as _;
use crate::app::key_caps::KeyCaps;
use crate::app::theme::{Theme, ui_size};
use crate::diff::line::{content_row, line_bg_color};
use crate::ui::primitives::HelpTag;

fn merge_hunk_action_link(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    help: String,
    enabled: bool,
    t: &Theme,
) -> Stateful<Div> {
    let id = id.into();
    let selector = id.to_string();
    let label = label.into();
    let mut action = div()
        .id(id)
        .debug_selector(move || selector.clone())
        .focusable()
        .tab_stop(enabled)
        .role(Role::Button)
        .aria_label(help.clone())
        .flex()
        .items_center()
        .h(px(t.scaled_control_height(20., 10.)))
        .px(ui_size(5.))
        .rounded_sm()
        .text_size(ui_size(10.))
        .text_color(rgb(t.diff_text_dim))
        .min_w_0()
        .truncate()
        .child(label);
    if enabled {
        action = action
            .cursor_pointer()
            .hover(|style| style.bg(rgb(t.row_alt_bg)).underline())
            .help(help);
    } else {
        action = action.opacity(0.45);
    }
    action
}

fn merge_side_name(data: Option<&ConflictEditorData>, source: MergeHunkSource) -> String {
    data.map_or_else(|| source.label(), |data| data.side_name(source))
}

pub(crate) fn merge_hunk_action_links(
    data: Option<&ConflictEditorData>,
    id_prefix: &'static str,
    index: usize,
    enabled: bool,
    t: &Theme,
    cx: &App,
) -> [(MergeHunkSource, Stateful<Div>); 3] {
    let shortcut = |action: &dyn gpui::Action| format!("  {}", KeyCaps::label(action, cx));
    [
        (
            MergeHunkSource::Base,
            jayjay_i18n::merge::accept_base(),
            String::new(),
            jayjay_i18n::merge::use_base_for_this_conflict(),
        ),
        (
            MergeHunkSource::Left,
            jayjay_i18n::merge::accept_left(),
            shortcut(&MergeUseLeftHunk),
            jayjay_i18n::merge::use_left_for_this_conflict(),
        ),
        (
            MergeHunkSource::Right,
            jayjay_i18n::merge::accept_right(),
            shortcut(&MergeUseRightHunk),
            jayjay_i18n::merge::use_right_for_this_conflict(),
        ),
    ]
    .map(|(source, label, shortcut, help)| {
        let (label, help) = if let Some(data) = data {
            let title = jayjay_i18n::merge::use_source(&data.side_name(source));
            (title.clone(), title)
        } else {
            (label, help)
        };
        (
            source,
            merge_hunk_action_link(
                format!("{id_prefix}-hunk-{index}-{source:?}"),
                format!("{label}{shortcut}"),
                help,
                enabled,
                t,
            ),
        )
    })
}

pub(crate) fn merge_hunk_list_container(
    id: impl Into<SharedString>,
    cards: impl IntoIterator<Item = Stateful<Div>>,
    scroll: &ScrollHandle,
) -> Stateful<Div> {
    let id = id.into();
    let selector = id.to_string();
    div()
        .id(id)
        .debug_selector(move || selector.clone())
        .key_context("MergeHunks")
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .gap(ui_size(12.))
        .p(ui_size(12.))
        .overflow_y_scroll()
        .track_scroll(scroll)
        .children(cards)
}

pub(crate) fn merge_hunk_card(
    data: Option<&ConflictEditorData>,
    hunk: &MergeEditorHunk,
    unified: &FileDiff,
    unresolved: bool,
    actions: impl IntoIterator<Item = AnyElement>,
    t: &Theme,
) -> Stateful<Div> {
    let diff_height = t.code_line_height() * unified.lines.len().max(1) as f32;
    let selector = format!("merge-hunk-{}", hunk.index);
    div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector.clone())
        .flex()
        .flex_none()
        .flex_col()
        .w_full()
        .rounded_md()
        .overflow_hidden()
        .border_1()
        .border_color(rgb(t.border))
        .child(
            div()
                .flex()
                .items_center()
                .gap(ui_size(8.))
                .h(px(t.scaled_control_height(34., 11.)))
                .px(ui_size(10.))
                .bg(rgb(t.header_bg))
                .child(
                    div()
                        .text_size(ui_size(11.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(jayjay_i18n::merge::conflict_number(hunk.index + 1)),
                )
                .child(
                    div()
                        .text_size(ui_size(10.))
                        .text_color(rgb(if unresolved {
                            t.tag_conflict_fg
                        } else {
                            t.success_fg
                        }))
                        .child(if unresolved {
                            jayjay_i18n::merge::unresolved()
                        } else {
                            jayjay_i18n::repo::resolved()
                        }),
                )
                .child(div().flex_1()),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(ui_size(6.))
                .h(px(t.scaled_control_height(30., 10.)))
                .px(ui_size(8.))
                .border_t_1()
                .border_b_1()
                .border_color(rgb(t.border))
                .children(actions)
                .child(div().flex_1())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(ui_size(8.))
                        .min_w_0()
                        .truncate()
                        .code_text(10., t)
                        .text_color(rgb(t.fg_faint))
                        .child(format!(
                            "− {}",
                            merge_side_name(data, MergeHunkSource::Left)
                        ))
                        .child(format!(
                            "+ {}",
                            merge_side_name(data, MergeHunkSource::Right)
                        )),
                ),
        )
        .child(
            div()
                .id(SharedString::from(format!(
                    "merge-hunk-{}-unified-scroll",
                    hunk.index
                )))
                .h(px(diff_height))
                .overflow_x_scroll()
                .children(
                    unified
                        .lines
                        .iter()
                        .map(|line| merge_hunk_diff_line(line, t)),
                ),
        )
}

fn merge_hunk_diff_line(line: &DiffLine, t: &Theme) -> AnyElement {
    let marker = match line.style {
        DiffSpanStyle::Added => "+",
        DiffSpanStyle::Removed => "−",
        _ => "",
    };
    let bg = line_bg_color(line.style, line.conflict_kind, t);
    div()
        .flex()
        .flex_row()
        .w_full()
        .h(px(t.code_line_height()))
        .child(
            div()
                .flex_none()
                .w(px(t.scaled_code_font_size(24.)))
                .h(px(t.code_line_height()))
                .bg(rgb(bg))
                .border_r_1()
                .border_color(rgb(t.border))
                .code_text(11., t)
                .text_color(rgb(match line.style {
                    DiffSpanStyle::Added => t.diff_text_added,
                    DiffSpanStyle::Removed => t.diff_text_removed,
                    _ => t.fg_dim,
                }))
                .text_center()
                .child(marker),
        )
        .child(content_row(line, t, None, None, px(7.2)))
        .into_any_element()
}
