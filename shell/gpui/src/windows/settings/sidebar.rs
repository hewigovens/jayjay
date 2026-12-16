use gpui::{
    AnyElement, App, ClickEvent, Context, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, div, px, rgb,
};

use super::SettingsView;
use super::search::SettingsDestination;
use crate::app::theme::{Theme, ui_size};
use crate::ui::icons;
use crate::ui::resizable_pane::ResizablePane;
use crate::ui::search_field::search_field;
use crate::ui::text_area::{Down, Newline, Up};

pub(crate) const SETTINGS_SIDEBAR_DEFAULT: f32 = 230.;
const SIDEBAR_MIN: f32 = 160.;
const SIDEBAR_MAX: f32 = 360.;
const CONTENT_MIN: f32 = 420.;

pub(super) fn sidebar(
    view: &SettingsView,
    width: f32,
    t: &Theme,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    let destinations = view.destinations(cx);
    let current = view.current_destination();
    let list = div()
        .id("settings-nav-list")
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(&view.search.list_scroll)
        .px(ui_size(8.))
        .pb(ui_size(12.));
    let list = if destinations.is_empty() {
        list.child(
            div()
                .debug_selector(|| "settings-search-empty".to_owned())
                .p(ui_size(8.))
                .text_size(ui_size(12.))
                .text_color(rgb(t.fg_dim))
                .child(jayjay_i18n::repo::no_matches()),
        )
    } else {
        list.children(
            destinations
                .into_iter()
                .map(|destination| row(destination, destination == current, t, cx)),
        )
    };
    div()
        .id("settings-sidebar")
        .flex()
        .flex_col()
        .flex_none()
        .w(px(width))
        .h_full()
        .bg(rgb(t.row_alt_bg))
        .child(
            search_field("settings-search", view.search.query.clone(), t)
                .flex_none()
                .mx(ui_size(8.))
                .mt(ui_size(12.))
                .mb(ui_size(8.))
                .capture_action(cx.listener(|this, _: &Up, window, cx| {
                    cx.stop_propagation();
                    this.open_offset(-1, window, cx);
                }))
                .capture_action(cx.listener(|this, _: &Down, window, cx| {
                    cx.stop_propagation();
                    this.open_offset(1, window, cx);
                }))
                .on_action(cx.listener(|this, _: &Newline, window, cx| {
                    this.open_offset(0, window, cx);
                })),
        )
        .child(list)
        .into_any_element()
}

fn row(
    destination: SettingsDestination,
    selected: bool,
    t: &Theme,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    let section = destination.section();
    let selector = match destination {
        SettingsDestination::Section(section) => format!("settings-nav-{section:?}"),
        SettingsDestination::Item(item) => format!("settings-result-{item:?}"),
    };
    div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector.clone())
        .flex()
        .flex_none()
        .items_center()
        .gap(ui_size(8.))
        .px(ui_size(8.))
        .py(ui_size(8.))
        .rounded(ui_size(6.))
        .bg(rgb(if selected {
            t.selected_bg
        } else {
            t.row_alt_bg
        }))
        .text_size(ui_size(13.))
        .text_color(rgb(t.fg))
        .cursor_pointer()
        .hover(|s| {
            s.bg(rgb(if selected {
                t.selected_bg
            } else {
                t.toggle_inactive_bg
            }))
        })
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.open_destination(destination, window, cx);
        }))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(ui_size(20.))
                .rounded(ui_size(5.))
                .bg(rgb(section.color(t)))
                .child(icons::icon(section.glyph(), 12., t.detail_bg)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .child(div().truncate().child(destination.title()))
                .children(destination.item().map(|_| {
                    div()
                        .truncate()
                        .text_size(ui_size(11.))
                        .text_color(rgb(t.fg_dim))
                        .child(section.label())
                })),
        )
        .into_any_element()
}

impl SettingsView {
    pub(super) fn sidebar_pane(cx: &App) -> ResizablePane {
        let width = crate::app::config::current(cx)
            .layout
            .settings_sidebar_width;
        ResizablePane::new(width, SIDEBAR_MIN, SIDEBAR_MAX, CONTENT_MIN)
    }

    pub(super) fn start_sidebar_drag(
        &mut self,
        x: f32,
        viewport_width: f32,
        cx: &mut Context<Self>,
    ) {
        self.sidebar.start_drag(x, viewport_width);
        cx.notify();
    }

    pub(super) fn drag_sidebar_to(&mut self, x: f32, viewport_width: f32, cx: &mut Context<Self>) {
        if self.sidebar.drag_to(x, viewport_width) {
            cx.notify();
        }
    }

    pub(super) fn end_sidebar_drag(&mut self, cx: &mut Context<Self>) {
        if let Some(width) = self.sidebar.end_drag() {
            crate::app::config::update(cx, move |c| c.layout.settings_sidebar_width = width);
            cx.notify();
        }
    }
}
