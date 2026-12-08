use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, AnyElement, App, ClickEvent, Context, Div, InteractiveElement,
    IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, Transformation,
    div, percentage, point, px, rgb, rgba, svg,
};

use crate::app::actions::{ToggleOperationLog, ToggleSidebar};
use crate::app::key_caps::KeyCaps;
use crate::app::theme::{Theme, ui_size, with_alpha};
use crate::repo::toolbar::{ToolButton, ToolbarActivity};
use crate::repo::view_model::RefreshMode;
use crate::repo::window::{FocusStop, RepoWindow, focus_ring, operation_log_title};
use crate::ui::button_group::{self, GroupEdge, group_item};
use crate::ui::icons::{self, glyph};
use crate::ui::primitives::TOOLBAR_ICON_SIZE;

/// The sidebar and refresh symbols' ink sits smaller in its box than SF Symbols' does.
const TOOLBAR_SYMBOL_SIZE: f32 = TOOLBAR_ICON_SIZE * 1.2;
const MARK_TILE: f32 = TOOLBAR_ICON_SIZE * 1.125;
const MARK_SIZE: f32 = TOOLBAR_ICON_SIZE * 0.78;

#[derive(Clone, Copy)]
enum RepoToolAction {
    Editor,
    Terminal,
}

impl RepoToolAction {
    fn focus_stop(self) -> FocusStop {
        match self {
            Self::Editor => FocusStop::Editor,
            Self::Terminal => FocusStop::Terminal,
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Editor => "tb-open-editor",
            Self::Terminal => "tb-open-terminal",
        }
    }

    fn fallback_glyph(self) -> &'static str {
        match self {
            Self::Editor => glyph::BRACES,
            Self::Terminal => glyph::TERMINAL,
        }
    }
}

#[derive(Clone, Copy)]
enum SyncAction {
    FetchOrigin,
    PushDefault,
}

impl SyncAction {
    fn focus_stop(self) -> FocusStop {
        match self {
            Self::FetchOrigin => FocusStop::Pull,
            Self::PushDefault => FocusStop::Push,
        }
    }

    fn icon_path(self) -> &'static str {
        match self {
            Self::FetchOrigin => icons::SYNC_PULL_SVG,
            Self::PushDefault => icons::SYNC_PUSH_SVG,
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::FetchOrigin => "tb-pull",
            Self::PushDefault => "tb-push",
        }
    }

    fn label(self) -> String {
        match self {
            Self::FetchOrigin => jayjay_i18n::menu::pull(),
            Self::PushDefault => jayjay_i18n::menu::push(),
        }
    }

    /// The upload glyph reads larger than the download one at equal size.
    fn icon_size(self) -> f32 {
        match self {
            Self::FetchOrigin => TOOLBAR_ICON_SIZE * 1.07,
            Self::PushDefault => TOOLBAR_ICON_SIZE * 1.02,
        }
    }

    fn direction(self) -> f32 {
        match self {
            Self::FetchOrigin => 1.,
            Self::PushDefault => -1.,
        }
    }
}

pub(crate) fn sidebar_toggle_button(
    sidebar_hidden: bool,
    focused: Option<FocusStop>,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let title = if sidebar_hidden {
        jayjay_i18n::menu::show_sidebar()
    } else {
        jayjay_i18n::menu::hide_sidebar()
    };
    let tooltip = KeyCaps::tooltip(title, &ToggleSidebar, cx);
    let toggle = focus_ring(
        group_item("tb-sidebar-toggle", tooltip, GroupEdge::Leading, t)
            .rounded_full()
            .child(
                svg()
                    .path(icons::SIDEBAR_LEADING_SVG)
                    .size(ui_size(TOOLBAR_SYMBOL_SIZE))
                    .text_color(rgb(t.fg_dim)),
            ),
        focused == Some(FocusStop::SidebarToggle),
        t,
    )
    .debug_selector(|| "toolbar-sidebar-toggle".to_owned())
    .on_click(cx.listener(|view, _ev: &ClickEvent, _w, cx| {
        view.toggle_sidebar(cx);
    }))
    .into_any_element();
    button_group::button_group(t, vec![toggle]).into_any_element()
}

pub(super) fn sync_cluster(
    activity: ToolbarActivity,
    focused: Option<FocusStop>,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    button_group::button_group(
        t,
        vec![
            refresh_button(
                activity.is_refreshing,
                activity.refresh,
                focused,
                GroupEdge::Leading,
                t,
                cx,
            ),
            sync_button(
                SyncAction::FetchOrigin,
                SyncState {
                    read_only: activity.read_only,
                    animating: activity.is_fetching,
                    status: activity.pull_status,
                    badged: activity.has_remote_updates,
                },
                focused,
                GroupEdge::Inner,
                t,
                cx,
            ),
            sync_button(
                SyncAction::PushDefault,
                SyncState {
                    read_only: activity.read_only,
                    animating: activity.is_pushing,
                    ..Default::default()
                },
                focused,
                GroupEdge::Trailing,
                t,
                cx,
            ),
        ],
    )
    .id("sync-cluster")
    .debug_selector(|| "toolbar-sync-cluster".to_owned())
    .into_any_element()
}

pub(super) fn tools_cluster(
    editor: ToolButton,
    terminal: ToolButton,
    focused: Option<FocusStop>,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    button_group::button_group(
        t,
        vec![
            repo_tool_button(
                RepoToolAction::Editor,
                editor,
                focused,
                GroupEdge::Leading,
                t,
                cx,
            ),
            repo_tool_button(
                RepoToolAction::Terminal,
                terminal,
                focused,
                GroupEdge::Trailing,
                t,
                cx,
            ),
        ],
    )
    .into_any_element()
}

pub(crate) fn operation_log_toggle(
    shown: bool,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let tooltip = KeyCaps::tooltip(operation_log_title(shown), &ToggleOperationLog, cx);
    button_group::button_group(
        t,
        vec![
            group_item("tb-operation-log", tooltip, GroupEdge::Leading, t)
                .rounded_full()
                .debug_selector(|| "toolbar-operation-log".to_owned())
                .on_click(cx.listener(|view, _ev: &ClickEvent, _w, cx| {
                    view.toggle_operation_log(cx);
                }))
                .child(icons::icon(glyph::HISTORY, TOOLBAR_ICON_SIZE, t.fg_dim))
                .into_any_element(),
        ],
    )
    .into_any_element()
}

fn refresh_button(
    is_refreshing: bool,
    mode: RefreshMode,
    focused: Option<FocusStop>,
    edge: GroupEdge,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let mut content = div()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .w_full()
        .h_full()
        .child(refresh_icon(is_refreshing, t));
    if mode.shows_badge() {
        content = content.child(badge("toolbar-refresh-stale-badge", t));
    }
    focus_ring(
        group_item("tb-refresh", mode.tooltip(), edge, t),
        focused == Some(FocusStop::Refresh),
        t,
    )
    .debug_selector(|| "toolbar-refresh".to_owned())
    .on_click(cx.listener(|view, _ev: &ClickEvent, _w, cx| {
        view.vm.update(cx, |vm, cx| vm.run_refresh(cx));
    }))
    .child(content)
    .into_any_element()
}

fn badge(selector: &'static str, t: &Theme) -> Div {
    div()
        .absolute()
        .top(ui_size(4.))
        .right(ui_size(5.))
        .size(ui_size(7.))
        .rounded_full()
        .bg(rgb(t.warning_fg))
        .debug_selector(move || selector.to_owned())
}

#[derive(Default)]
struct SyncState {
    read_only: bool,
    animating: bool,
    status: Vec<String>,
    badged: bool,
}

fn sync_button(
    action: SyncAction,
    state: SyncState,
    focused: Option<FocusStop>,
    edge: GroupEdge,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let id = action.id();
    let disabled = state.read_only && matches!(action, SyncAction::PushDefault);
    let tooltip = if state.read_only {
        if disabled {
            jayjay_i18n::repo::server_browser()
        } else {
            jayjay_i18n::repo::refresh_from_server()
        }
    } else {
        std::iter::once(action.label())
            .chain(state.status)
            .collect::<Vec<_>>()
            .join("\n")
    };
    let button = focus_ring(
        group_item(id, tooltip, edge, t),
        focused == Some(action.focus_stop()),
        t,
    );
    let button = if disabled {
        button.opacity(0.4).cursor_default()
    } else {
        button.on_click(
            cx.listener(move |view, _ev: &ClickEvent, _w, cx| match action {
                SyncAction::FetchOrigin => view.pull_or_cancel(cx),
                SyncAction::PushDefault => view.push_or_cancel(cx),
            }),
        )
    };
    button
        .debug_selector(move || action.id().to_owned())
        .child(sync_icon(action, state.animating, t, cx))
        .children(state.badged.then(|| badge("toolbar-pull-updates-badge", t)))
        .into_any_element()
}

fn sync_icon(action: SyncAction, animating: bool, t: &Theme, cx: &App) -> AnyElement {
    let icon = svg()
        .path(action.icon_path())
        .size(ui_size(action.icon_size()))
        .text_color(rgb(t.fg_dim));
    let direction = action.direction();
    if !animating || cx.reduce_motion() {
        return icon.into_any_element();
    }
    icon.with_animation(
        action.id(),
        Animation::new(Duration::from_millis(900)).repeat(),
        move |icon, delta| {
            let nudge = 1.5 * (std::f32::consts::PI * (delta / 0.78).min(1.)).sin();
            icon.with_transformation(Transformation::translate(point(
                px(0.),
                px(direction * nudge),
            )))
        },
    )
    .into_any_element()
}

fn repo_tool_button(
    action: RepoToolAction,
    button: ToolButton,
    focused: Option<FocusStop>,
    edge: GroupEdge,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let selector = format!(
        "toolbar-mark-{}",
        button.mark.map_or("generic", |mark| mark.name)
    );
    let mark = match button.mark {
        Some(mark) => svg()
            .path(SharedString::from(format!(
                "{}{}",
                icons::MARK_PREFIX,
                mark.name
            )))
            .size(ui_size(MARK_SIZE * mark.scale))
            .text_color(rgb(t.fg_dim))
            .into_any_element(),
        None => icons::icon(action.fallback_glyph(), MARK_SIZE, t.fg_dim).into_any_element(),
    };
    focus_ring(
        group_item(action.id(), button.tooltip, edge, t).child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(ui_size(MARK_TILE))
                .rounded(ui_size(MARK_TILE * 0.27))
                .bg(rgba(with_alpha(t.fg, 0x1a)))
                .debug_selector(move || selector.clone())
                .child(mark),
        ),
        focused == Some(action.focus_stop()),
        t,
    )
    .on_click(
        cx.listener(move |view, _ev: &ClickEvent, _w, cx| match action {
            RepoToolAction::Editor => view.open_repo_in_editor(cx),
            RepoToolAction::Terminal => view.open_repo_in_terminal(cx),
        }),
    )
    .into_any_element()
}

fn refresh_icon(is_refreshing: bool, t: &Theme) -> AnyElement {
    let icon = svg()
        .path(icons::REFRESH_SVG)
        .size(ui_size(TOOLBAR_SYMBOL_SIZE))
        .text_color(rgb(t.fg_dim));
    if is_refreshing {
        icon.with_animation(
            "refresh-spinner",
            Animation::new(Duration::from_secs(1)).repeat(),
            |icon, delta| icon.with_transformation(Transformation::rotate(percentage(delta))),
        )
        .into_any_element()
    } else {
        icon.into_any_element()
    }
}
