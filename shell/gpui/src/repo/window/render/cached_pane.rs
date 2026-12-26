use gpui::{
    AnyElement, AppContext, Context, Entity, IntoElement, ParentElement, Render, StyleRefinement,
    Styled, WeakEntity, Window, div,
};

use super::super::operation_log::operation_log_pane;
use super::super::sidebar::sidebar;
use super::layout::file_column_wrapper;
use crate::app::theme::theme_for_window;
use crate::repo::window::RepoWindow;
use crate::repo::window::detail::detail_pane;

type DrawPane = fn(&mut RepoWindow, &mut Window, &mut Context<RepoWindow>) -> AnyElement;

/// Window notifications invalidate every pane. GPUI directs scroll and hover notifications to the individual pane.
struct CachedPane {
    window: WeakEntity<RepoWindow>,
    draw: DrawPane,
}

impl CachedPane {
    fn new(draw: DrawPane, cx: &mut Context<RepoWindow>) -> Entity<Self> {
        let window = cx.entity();
        cx.new(|cx| {
            cx.observe(&window, |_, _, cx| cx.notify()).detach();
            Self {
                window: window.downgrade(),
                draw,
            }
        })
    }
}

impl Render for CachedPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let draw = self.draw;
        self.window
            .update(cx, |view, cx| draw(view, window, cx))
            .unwrap_or_else(|_| gpui::Empty.into_any_element())
    }
}

pub(crate) struct CachedPanes {
    sidebar: Entity<CachedPane>,
    file_column: Entity<CachedPane>,
    detail: Entity<CachedPane>,
    operation_log: Entity<CachedPane>,
}

impl CachedPanes {
    pub(crate) fn new(cx: &mut Context<RepoWindow>) -> Self {
        Self {
            sidebar: CachedPane::new(draw_sidebar, cx),
            file_column: CachedPane::new(draw_file_column, cx),
            detail: CachedPane::new(draw_detail, cx),
            operation_log: CachedPane::new(draw_operation_log, cx),
        }
    }

    pub(super) fn sidebar(&self) -> AnyElement {
        filling(&self.sidebar)
    }

    pub(super) fn file_column(&self, width: f32) -> AnyElement {
        let style = StyleRefinement::default()
            .flex_none()
            .w(gpui::px(width))
            .h_full();
        self.file_column.clone().cached(style).into_any_element()
    }

    pub(super) fn detail(&self) -> AnyElement {
        filling(&self.detail)
    }

    pub(super) fn operation_log(&self) -> AnyElement {
        filling(&self.operation_log)
    }
}

fn filling(pane: &Entity<CachedPane>) -> AnyElement {
    pane.clone()
        .cached(StyleRefinement::default().size_full())
        .into_any_element()
}

fn draw_sidebar(
    view: &mut RepoWindow,
    window: &mut Window,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    view.selected_change_bounds.set(None);
    let t = theme_for_window(window, cx).clone();
    let width = view.layout.sidebar_pane_width(view.layout.viewport_width);
    sidebar(view, &t, width, cx)
}

fn draw_file_column(
    view: &mut RepoWindow,
    _: &mut Window,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    view.selected_file_bounds.set(None);
    let (_, width) = view.layout.fitted(view.layout.viewport_width);
    file_column_wrapper(view, width, cx)
}

fn draw_detail(
    view: &mut RepoWindow,
    window: &mut Window,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let t = theme_for_window(window, cx).clone();
    let content = view
        .history_preview(window, &t, cx)
        .unwrap_or_else(|| detail_pane(view, &t, window, cx));
    // A cached view lays its content out as a root, which only fills the pane when sized to.
    div().flex().size_full().child(content).into_any_element()
}

fn draw_operation_log(
    view: &mut RepoWindow,
    window: &mut Window,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let t = theme_for_window(window, cx).clone();
    let width = view
        .layout
        .operation_log_pane_width(view.layout.viewport_width)
        .unwrap_or_default();
    operation_log_pane(view, width, &t, cx)
}
