pub(super) mod card;
mod compare;
mod diff_actions;
mod divergent;
mod metadata;

use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, IntoElement, ParentElement, SharedString, Styled, div, rgb};
use jayjay_core::compare::CompareState;
use jayjay_core::{BookmarkInfo, ChangeInfo, DiffStats};

use super::description::description_block;
use super::description_layout::DescriptionLayout;
use crate::app::theme::{Theme, ui_size};
use crate::repo::RepoWindow;
use crate::repo::window::FocusStop;
use card::details;
use compare::compare_banner;
pub(super) use diff_actions::DiffActions;
use divergent::divergent_bar;
use metadata::byline::byline;

pub(super) struct DetailHeaderState<'a> {
    /// `None` shows the collapsed header.
    pub expanded: Option<DescriptionLayout>,
    pub change: &'a ChangeInfo,
    pub body: &'a SharedString,
    pub line_height: f32,
    pub stats: Option<&'a DiffStats>,
    pub compare: Option<&'a CompareState>,
    pub file_count: Option<usize>,
    pub divergent_versions: usize,
    pub recently_copied: Option<&'a SharedString>,
    pub bookmarks: &'a [BookmarkInfo],
    pub focused: Option<FocusStop>,
    pub detail_width: f32,
    pub diff_actions: DiffActions,
}

pub(super) fn detail_header(
    state: DetailHeaderState<'_>,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let change = state.change;
    if let Some(compare) = state.compare {
        return div()
            .flex()
            .flex_col()
            .bg(rgb(t.detail_bg))
            .child(compare_banner(
                compare,
                state.file_count,
                state.diff_actions.render(false, state.focused, t, cx),
                t,
                cx,
            ))
            .into_any_element();
    }

    let layout = state.expanded.as_ref();
    let details = layout.map(|layout| details(&state, layout.card_beside_text, t, cx));
    let actions = layout.and_then(|_| state.diff_actions.render(false, state.focused, t, cx));
    let byline = layout.is_none().then(|| byline(&state, t, cx));
    let in_panel = layout.is_some_and(|layout| layout.in_panel);
    div()
        .flex()
        .flex_col()
        .min_h_0()
        .bg(rgb(t.detail_bg))
        // Collapsed, the byline row draws the rule inside its fixed height; an auto-height box would add the border below.
        .when(layout.is_some(), |el| {
            el.pb(ui_size(10.))
                .when(!in_panel, |el| el.border_b_1().border_color(rgb(t.border)))
        })
        .when(in_panel, |el| el.rounded_b(ui_size(12.)))
        .child(description_block(
            &state,
            details,
            actions,
            t,
            cx,
        ))
        .children(byline)
        .when(change.is_divergent() && !in_panel, |header| {
            header.child(divergent_bar(change, state.divergent_versions, t, cx))
        })
        .into_any_element()
}
