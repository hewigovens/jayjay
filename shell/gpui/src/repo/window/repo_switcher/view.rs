use gpui::{AnyElement, Bounds, Entity, FocusHandle, MouseDownEvent, Pixels};
use jayjay_core::WorkspaceInfo;

use super::model::{RepoSwitcherScope, RepoSwitcherState};
use super::rows::switcher_row;
use super::sections::switcher_sections;
use crate::app::theme::Theme;
use crate::repo::window::RepoWindow;
use crate::repo::window::picker::{self, picker_items};
use crate::ui::icons::glyph;
use crate::ui::input::LineInput;

pub(crate) fn render_repo_switcher(
    state: &RepoSwitcherState,
    button: Bounds<Pixels>,
    workspaces: &[WorkspaceInfo],
    t: &Theme,
    view: &Entity<RepoWindow>,
    ime_focus: Option<FocusHandle>,
) -> AnyElement {
    let close_view = view.clone();
    picker::overlay(
        "repo-switcher-backdrop",
        button,
        menu_panel(state, workspaces, t, view, ime_focus),
        move |_: &MouseDownEvent, _, cx| {
            close_view.update(cx, |view, cx| view.close_repo_switcher(cx));
        },
    )
}

fn menu_panel(
    state: &RepoSwitcherState,
    workspaces: &[WorkspaceInfo],
    t: &Theme,
    view: &Entity<RepoWindow>,
    ime_focus: Option<FocusHandle>,
) -> AnyElement {
    let overview_view = view.clone();
    let new_view = view.clone();
    let creates_workspace = state.scope == RepoSwitcherScope::Workspace || workspaces.len() <= 1;
    let header = picker::header(
        "repo-switcher-filter",
        &state.query,
        LineInput::ime_layer(
            view.clone(),
            ime_focus,
            RepoWindow::repo_switcher_input,
            RepoWindow::repo_switcher_query_edited,
        ),
        [
            Some(picker::header_button(
                "repo-switcher-overview",
                glyph::COLUMNS,
                jayjay_i18n::repo::overview(),
                t,
                move |_, cx| {
                    overview_view.update(cx, |view, cx| {
                        view.close_repo_switcher(cx);
                        view.open_overview(cx);
                    });
                },
            )),
            creates_workspace.then(|| {
                picker::header_button(
                    "repo-switcher-new",
                    glyph::PLUS,
                    jayjay_i18n::repo::new(),
                    t,
                    move |_, cx| {
                        new_view.update(cx, |view, cx| {
                            view.close_repo_switcher(cx);
                            view.open_create_workspace(cx);
                        });
                    },
                )
            }),
        ]
        .into_iter()
        .flatten(),
        t,
    );

    let row_view = view.clone();
    picker::panel(
        "repo-switcher-panel",
        440.,
        header,
        picker_items(
            switcher_sections(state, workspaces),
            state.query.selected,
            jayjay_i18n::repo::no_matches(),
        ),
        &state.query,
        t,
        move |row, selected, t| switcher_row(row, selected, t, &row_view),
    )
}
