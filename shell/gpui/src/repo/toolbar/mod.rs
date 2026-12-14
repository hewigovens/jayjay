mod buttons;

use gpui::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, SharedString, Stateful, Styled, div, prelude::FluentBuilder as _, px, rgb,
};

use crate::app::theme::{Theme, theme, ui_size};
use crate::app::{config, tools};
use crate::platform::{TOOLBAR_HEIGHT, TOOLBAR_LEADING_INSET};
use crate::repo::view_model::RefreshMode;
use crate::repo::window::{
    FocusStop, RepoSwitcherBounds, RepoSwitcherScope, RepoWindow, picker_opener,
    picker_opener_bounds,
};
use crate::ui::icons;
use crate::ui::primitives::{MIN_HIT_TARGET, TOOLBAR_BUTTON_HEIGHT, TOOLBAR_BUTTON_WIDTH};
use jayjay_core::ToolMark;

pub(crate) struct ToolbarActivity {
    pub(crate) read_only: bool,
    pub(crate) is_refreshing: bool,
    pub(crate) refresh: RefreshMode,
    pub(crate) is_fetching: bool,
    pub(crate) is_pushing: bool,
    /// Lines under the Pull tooltip's title.
    pub(crate) pull_status: Vec<String>,
    pub(crate) has_remote_updates: bool,
}

pub(crate) struct ToolButton {
    pub(crate) tooltip: SharedString,
    pub(crate) mark: Option<ToolMark>,
}

pub(crate) struct ToolbarRepo {
    pub(crate) path: SharedString,
    /// Absent under a tab strip, whose tab already names the repository.
    pub(crate) name: Option<SharedString>,
    /// Shown beside a repository name only when the repo has more than one workspace.
    pub(crate) workspace: Option<SharedString>,
}

pub(crate) const TOOLBAR_TRAILING_INSET: f32 = 12.;
const TOOLBAR_GAP: f32 = 6.;
/// The traffic lights sit in the tab strip when there is one, so the toolbar under it starts at the window's edge.
pub(crate) fn leading_inset(tabbed: bool) -> f32 {
    if tabbed {
        TOOLBAR_TRAILING_INSET
    } else {
        TOOLBAR_LEADING_INSET
    }
}

pub(crate) fn leading_toggle_room(tabbed: bool, t: &Theme) -> f32 {
    leading_inset(tabbed) + t.scaled_font_size(TOOLBAR_BUTTON_WIDTH + TOOLBAR_GAP)
}

pub(crate) fn trailing_toggle_room(t: &Theme) -> f32 {
    t.scaled_font_size(TOOLBAR_GAP + TOOLBAR_BUTTON_WIDTH + TOOLBAR_TRAILING_INSET)
}

/// Aligns the repository name's text with the change header's.
pub(crate) fn title_inset(t: &Theme) -> f32 {
    t.scaled_font_size(crate::diff::DETAIL_INSET - TITLE_PADDING)
}
const TITLE_PADDING: f32 = 6.;

pub(crate) use buttons::{operation_log_toggle, sidebar_toggle_button};

/// Zooms the window on a double click in its empty space, as a title bar does.
fn strip(id: &'static str, cx: &mut Context<RepoWindow>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .h(ui_size(TOOLBAR_HEIGHT))
        .gap(ui_size(TOOLBAR_GAP))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|view, ev: &MouseDownEvent, window, cx| {
                let on_bar = view
                    .revset
                    .bar_bounds
                    .get()
                    .is_some_and(|bounds| bounds.contains(&ev.position));
                if ev.click_count == 2 && !on_bar && !window.default_prevented() {
                    window.zoom_window();
                }
                // Title-bar clicks take no focus of their own, so an open revset edit would otherwise survive them.
                if view.revset.input.is_some() && !on_bar {
                    view.focus_handle.focus(window, cx);
                }
            }),
        )
}

/// Refresh, pull and push after the sidebar toggle's room, so they leave with the sidebar.
pub(crate) fn sidebar_strip(
    activity: ToolbarActivity,
    focused: Option<FocusStop>,
    tabbed: bool,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let t = theme(cx).clone();
    strip("toolbar-sidebar-strip", cx)
        .w_full()
        .pl(px(leading_toggle_room(tabbed, &t)))
        .bg(rgb(t.sidebar_bg))
        .child(buttons::sync_cluster(activity, focused, &t, cx))
        .into_any_element()
}

pub(crate) fn operation_log_strip(tabs: AnyElement, cx: &mut Context<RepoWindow>) -> AnyElement {
    let t = theme(cx).clone();
    strip("toolbar-operation-log-strip", cx)
        .w_full()
        .pr(px(trailing_toggle_room(&t)))
        .child(tabs)
        .bg(rgb(t.sidebar_bg))
        .into_any_element()
}

/// `leading` and `trailing` keep room for the column toggles.
pub(crate) fn toolbar(
    repo: ToolbarRepo,
    repo_switcher_bounds: RepoSwitcherBounds,
    leading: AnyElement,
    revset_bar: AnyElement,
    trailing: AnyElement,
    focused: Option<FocusStop>,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let t = theme(cx).clone();

    let config = config::current(cx);
    let editor = ToolButton {
        tooltip: tools::open_in_editor_label(cx).into(),
        mark: ToolMark::editor(&config.tools.external_editor),
    };
    let terminal = ToolButton {
        tooltip: tools::open_in_terminal_label(cx).into(),
        mark: ToolMark::terminal(&config.tools.terminal),
    };

    strip("toolbar", cx)
        .w_full()
        .min_w_0()
        .bg(rgb(t.detail_bg))
        .child(div().flex_none().mr(ui_size(-TOOLBAR_GAP)).child(leading))
        .child(repository_title(repo, &repo_switcher_bounds, &t, cx))
        .child(revset_bar)
        .child(buttons::tools_cluster(editor, terminal, focused, &t, cx))
        .child(div().flex_none().ml(ui_size(-TOOLBAR_GAP)).child(trailing))
        .into_any_element()
}

fn repository_title(
    repo: ToolbarRepo,
    bounds: &RepoSwitcherBounds,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> Div {
    let show_caret = repo.workspace.is_none();
    let named = repo.name.is_some();
    div()
        .flex()
        .flex_none()
        .items_center()
        .text_size(ui_size(15.))
        .children(repo.name.map(|name| {
            title_button(
                RepoSwitcherScope::Repository,
                name,
                show_caret,
                bounds,
                t,
                cx,
            )
        }))
        .children(repo.workspace.map(|workspace| {
            div()
                .flex()
                .items_center()
                .when(named, |title| {
                    title.child(div().px(ui_size(2.)).text_color(rgb(t.fg_faint)).child("/"))
                })
                .child(title_button(
                    RepoSwitcherScope::Workspace,
                    workspace,
                    true,
                    bounds,
                    t,
                    cx,
                ))
        }))
}

fn title_button(
    scope: RepoSwitcherScope,
    name: SharedString,
    show_caret: bool,
    bounds: &RepoSwitcherBounds,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> Stateful<Div> {
    let (id, name_selector) = match scope {
        RepoSwitcherScope::Repository => (
            "repo-switcher-button",
            format!("repo-title-repository-{name}"),
        ),
        RepoSwitcherScope::Workspace => (
            "workspace-switcher-button",
            format!("repo-title-workspace-{name}"),
        ),
    };
    picker_opener(
        div()
            .id(id)
            .debug_selector(move || id.to_owned())
            .relative()
            .flex()
            .items_center()
            .gap(ui_size(5.))
            .min_w(ui_size(MIN_HIT_TARGET))
            .h(ui_size(TOOLBAR_BUTTON_HEIGHT))
            .px(ui_size(TITLE_PADDING))
            .rounded_sm()
            .text_color(rgb(t.fg))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(t.toolbar_hover_bg)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, _: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    view.focus_handle.focus(window, cx);
                    view.open_repo_switcher(scope, cx);
                }),
            )
            .child(picker_opener_bounds(bounds.slot(scope).clone()))
            .child(
                div()
                    .debug_selector(move || name_selector.clone())
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(name),
            )
            .children(show_caret.then(|| icons::icon(icons::glyph::CARET_DOWN, 10., t.fg_dim))),
        move |view| {
            view.overlays
                .repo_switcher
                .as_ref()
                .is_some_and(|state| state.scope == scope)
        },
        RepoWindow::close_repo_switcher,
        cx,
    )
}
