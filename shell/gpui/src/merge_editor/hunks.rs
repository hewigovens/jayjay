use gpui::{
    AnyElement, App, Context, Div, InteractiveElement, IntoElement, ParentElement, Role,
    ScrollHandle, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, px, rgb,
};
use jayjay_core::diff::{DiffLine, DiffSpanStyle, FileDiff, LineCount};
use jayjay_core::{ConflictEditorData, MergeEditorHunk, MergeHunkChoice, MergeHunkSource};

use super::scroll::MergeSync;
use crate::app::actions::{MergeUseLeftHunk, MergeUseRightHunk};
use crate::app::fonts::CodeText as _;
use crate::app::key_caps::KeyCaps;
use crate::app::theme::{Theme, ui_size};
use crate::diff::line::{content_row, line_bg_color};
use crate::ui::primitives::{Enabled as _, HelpTag};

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
    div()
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
        .child(label)
        .enabled(enabled, |action| {
            action
                .cursor_pointer()
                .hover(|style| style.bg(rgb(t.row_alt_bg)).underline())
                .help(help)
        })
}

fn merge_side_name(data: Option<&ConflictEditorData>, source: MergeHunkSource) -> String {
    data.map_or_else(|| source.label(), |data| data.side_name(source))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum HunkStatus {
    Unresolved,
    Picked,
    Edited,
}

pub(crate) struct HunkCards<'a> {
    pub(crate) sync: &'a MergeSync,
    pub(crate) data: Option<&'a ConflictEditorData>,
    pub(crate) hunks: &'a [MergeEditorHunk],
    pub(crate) diffs: &'a [FileDiff],
    pub(crate) result: &'a str,
}

impl HunkCards<'_> {
    pub(crate) fn render<V: 'static>(
        self,
        t: &Theme,
        cx: &mut Context<V>,
        select: fn(&mut V, usize, &mut Window, &mut Context<V>),
        pick: fn(&mut V, usize, MergeHunkChoice, &mut Window, &mut Context<V>),
    ) -> Vec<Stateful<Div>> {
        let prefix = if self.data.is_some() {
            "conflict"
        } else {
            "external"
        };
        self.hunks
            .iter()
            .zip(self.diffs)
            .enumerate()
            .filter(|(_, (hunk, _))| {
                self.sync
                    .hunk_list
                    .filtered
                    .as_ref()
                    .is_none_or(|ids| ids.binary_search(&hunk.index).is_ok())
            })
            .map(|(index, (hunk, diff))| {
                let status = self.sync.status(hunk, self.result);
                let unresolved = status == HunkStatus::Unresolved;
                let actions = merge_hunk_action_links(
                    self.data, prefix, index, hunk, status, t, cx,
                )
                .map(|(source, mut action)| {
                    if unresolved || source == MergeHunkChoice::Reset {
                        action = action.on_click(cx.listener(move |view, _, window, cx| {
                            // The card selects on click; without this the parent would undo the advance.
                            cx.stop_propagation();
                            pick(view, index, source, window, cx);
                        }));
                    }
                    action.into_any_element()
                });
                merge_hunk_card(self.data, hunk, diff, unresolved, actions, t).on_click(
                    cx.listener(move |view, _, window, cx| select(view, index, window, cx)),
                )
            })
            .collect()
    }
}

fn merge_hunk_action_links(
    data: Option<&ConflictEditorData>,
    id_prefix: &'static str,
    index: usize,
    hunk: &MergeEditorHunk,
    status: HunkStatus,
    t: &Theme,
    cx: &App,
) -> impl Iterator<Item = (MergeHunkChoice, Stateful<Div>)> + use<> {
    let enabled = status == HunkStatus::Unresolved;
    let shortcut = |action: &dyn gpui::Action| format!("  {}", KeyCaps::label(action, cx));
    let action = |choice, label: String, help: String| {
        (
            choice,
            merge_hunk_action_link(
                format!("{id_prefix}-hunk-{index}-{choice:?}"),
                label,
                help,
                enabled,
                t,
            ),
        )
    };
    let singles = [
        (
            MergeHunkChoice::Base,
            MergeHunkSource::Base,
            jayjay_i18n::merge::accept_base(),
            String::new(),
            jayjay_i18n::merge::use_base_for_this_conflict(),
        ),
        (
            MergeHunkChoice::Left,
            MergeHunkSource::Left,
            jayjay_i18n::merge::accept_left(),
            shortcut(&MergeUseLeftHunk),
            jayjay_i18n::merge::use_left_for_this_conflict(),
        ),
        (
            MergeHunkChoice::Right,
            MergeHunkSource::Right,
            jayjay_i18n::merge::accept_right(),
            shortcut(&MergeUseRightHunk),
            jayjay_i18n::merge::use_right_for_this_conflict(),
        ),
    ]
    .map(|(choice, source, label, shortcut, help)| {
        let (label, help) = if let Some(data) = data {
            let title = jayjay_i18n::merge::use_source(&data.side_name(source));
            (title.clone(), title)
        } else {
            (label, help)
        };
        action(choice, format!("{label}{shortcut}"), help)
    });
    let both = (!hunk.left.is_empty() && !hunk.right.is_empty()).then(|| {
        let [left, right] = [MergeHunkSource::Left, MergeHunkSource::Right]
            .map(|source| merge_side_name(data, source));
        [
            (MergeHunkChoice::LeftThenRight, "− → +", &left, &right),
            (MergeHunkChoice::RightThenLeft, "+ → −", &right, &left),
        ]
        .map(|(choice, order, first, second)| {
            let label = jayjay_i18n::merge::accept_both();
            let help = jayjay_i18n::merge::side_order(first, second);
            action(
                choice,
                format!("{label} {order}"),
                format!("{label} · {help}"),
            )
        })
    });
    let reset = (status == HunkStatus::Picked).then(|| {
        let label = jayjay_i18n::merge::reset_hunk();
        (
            MergeHunkChoice::Reset,
            merge_hunk_action_link(
                format!("{id_prefix}-hunk-{index}-Reset"),
                label.clone(),
                label,
                true,
                t,
            ),
        )
    });
    singles
        .into_iter()
        .chain(both.into_iter().flatten())
        .chain(reset)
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

fn merge_hunk_card(
    data: Option<&ConflictEditorData>,
    hunk: &MergeEditorHunk,
    unified: &FileDiff,
    unresolved: bool,
    actions: impl IntoIterator<Item = AnyElement>,
    t: &Theme,
) -> Stateful<Div> {
    let diff_height = t.code_line_height() * unified.line_count().max(LineCount::ONE).get() as f32;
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
                .flex_wrap()
                .py(ui_size(5.))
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
