use gpui::{
    AnyElement, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, div, prelude::FluentBuilder as _, px, rgb,
};

use crate::app::theme::{Theme, ui_size};
use crate::repo::window::RepoWindow;
use crate::repo::window::app_menu::{AppMenuState, MenuTitleBounds, title_bounds};
use crate::repo::window::picker::{opener, opener_bounds};
use crate::ui::icons::{self, glyph};
use crate::ui::primitives::HelpTag;

/// Opens the application menus from the tab strip, where they have no bar of their own.
pub(crate) fn menu_button(
    view: &RepoWindow,
    t: &Theme,
    cx: &mut gpui::Context<RepoWindow>,
) -> AnyElement {
    let is_open = view.app_menu_open();
    let bar = || {
        div()
            .w(ui_size(12.))
            .h(px(1.5))
            .rounded_full()
            .bg(rgb(t.fg_dim))
    };
    let button = div()
        .id("app-menu-button")
        .debug_selector(|| "app-menu-button".to_owned())
        .relative()
        .flex()
        .flex_col()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(2.5))
        .w(ui_size(36.))
        .h(ui_size(24.))
        .mr(ui_size(2.))
        .rounded_md()
        .when(is_open, |button| button.bg(rgb(t.row_alt_bg)))
        .cursor_pointer()
        .occlude()
        .hover(|style| style.bg(rgb(t.row_alt_bg)))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|view, _: &MouseDownEvent, _, cx| view.open_app_menu_root(cx)),
        )
        .child(opener_bounds(view.app_menu_button_bounds.clone()))
        .child(bar())
        .child(bar())
        .child(bar())
        .help(jayjay_i18n::menu::application_menu());
    opener(
        button,
        RepoWindow::app_menu_open,
        RepoWindow::close_app_menu,
        cx,
    )
    .into_any_element()
}

/// The list of menus under the button; each opens beside its row.
pub(super) fn root_panel(
    state: &AppMenuState,
    titles: &MenuTitleBounds,
    t: &Theme,
    cx: &mut gpui::Context<RepoWindow>,
) -> AnyElement {
    let mut col = div()
        .debug_selector(|| "app-menu-root".to_owned())
        .occlude()
        .flex()
        .flex_col()
        .min_w(ui_size(180.))
        .p(ui_size(4.))
        .bg(rgb(t.detail_bg))
        .border_1()
        .border_color(rgb(t.border))
        .rounded_lg()
        .shadow_lg();
    for menu in cx.get_menus().unwrap_or_default() {
        let name = menu.name;
        let hovered = name.clone();
        let clicked = name.clone();
        col = col.child(
            div()
                .id(SharedString::from(format!("app-menu-root-{name}")))
                .debug_selector({
                    let name = name.clone();
                    move || format!("app-menu-root-{name}")
                })
                .relative()
                .flex()
                .items_center()
                .gap(ui_size(10.))
                .h(px(t.scaled_control_height(28., 12.)))
                .px(ui_size(10.))
                .rounded(ui_size(5.))
                .text_size(ui_size(12.))
                .text_color(rgb(t.fg))
                .when(state.menu_name == name, |row| row.bg(rgb(t.selected_bg)))
                .cursor_pointer()
                .on_hover(cx.listener(move |view, hovering: &bool, _, cx| {
                    if *hovering {
                        show_menu(view, &hovered, cx);
                    }
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |view, _: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        show_menu(view, &clicked, cx);
                    }),
                )
                .child(title_bounds((name.clone(), titles.clone())))
                .child(div().flex_1().min_w_0().truncate().child(name))
                .child(icons::icon(glyph::CARET_RIGHT, 10., t.fg_faint)),
        );
    }
    col.into_any_element()
}

fn show_menu(view: &mut RepoWindow, name: &SharedString, cx: &mut gpui::Context<RepoWindow>) {
    if view.open_app_menu_name() != Some(name) {
        view.open_named_app_menu(name.clone(), None, cx);
    }
}
