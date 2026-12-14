use gpui::{
    AnyElement, Context, Div, Entity, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Stateful, Styled, Window, div, px, rgb,
};

use super::drag::drag_end;
use super::item::{LABEL_DROP, TAB_HEIGHT, TAB_MIN_WIDTH, Tab};
use super::overflow::visible_tabs;
use super::{RepoTabs, TabCommand};
use crate::app::theme::{Theme, ui_size};
use crate::repo::window::RepoWindow;
use crate::repo::window::context_menu::{ContextAction, ContextMenuItem};
use crate::ui::icons::{self, glyph};
use crate::ui::primitives::HelpTag;
use crate::ui::title_bar;

pub(super) const ROW_HEIGHT: f32 = 40.;
const TAB_GAP: f32 = 2.;
const BUTTON_WIDTH: f32 = 30.;
const BUTTON_HEIGHT: f32 = 24.;
const MORE_WIDTH: f32 = 84.;
const LEADING_INSET: f32 = if cfg!(target_os = "macos") { 90. } else { 6. };
const CAPTION_BUTTONS_WIDTH: f32 = 138.;

pub(crate) fn tab_strip(
    view: &RepoWindow,
    host: &Entity<RepoTabs>,
    t: &Theme,
    window: &Window,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let tabs = Tab::all(view, host, cx);
    let active = tabs.iter().position(|tab| tab.active).unwrap_or_default();
    let visible = visible_tabs(tabs.len(), active, capacity(tabs.len(), t, window));
    let hidden: Vec<&Tab> = tabs[..visible.start]
        .iter()
        .chain(&tabs[visible.end..])
        .collect();

    let mut row = if title_bar::DRAWN {
        title_bar::drag_strip("repo-tab-strip")
    } else {
        div().id("repo-tab-strip").flex().flex_row().w_full()
    }
    .debug_selector(|| "repo-tab-strip".to_owned())
    .flex_none()
    .items_end()
    .h(ui_size(ROW_HEIGHT))
    .gap(ui_size(TAB_GAP))
    .pl(ui_size(LEADING_INSET))
    .bg(rgb(t.toolbar_group_bg))
    .border_b_1()
    .border_color(rgb(t.border));

    #[cfg(not(target_os = "macos"))]
    {
        row = row.child(tab_height_slot(
            crate::repo::window::app_menu_button::menu_button(view, t, cx),
        ));
    }

    let mut strip = div()
        .flex()
        .flex_row()
        .items_end()
        .gap(ui_size(TAB_GAP))
        .min_w_0()
        .mb(px(-1.));
    let dragged = host.read(cx).dragged();
    for ix in visible {
        strip = strip.child(tabs[ix].render(ix, tabs.len(), dragged, host, t, cx));
    }
    if dragged.is_some() {
        strip = strip.child(drag_end(host.clone()));
    }
    row = row.child(strip);
    if !hidden.is_empty() {
        row = row.child(tab_height_slot(more_button(&hidden, t, cx)));
    }
    row = row
        .child(tab_height_slot(new_tab_button(t, cx)))
        .child(div().flex_1());
    if title_bar::DRAWN {
        row = row.child(
            div()
                .flex_none()
                .self_stretch()
                .child(title_bar::caption_buttons(t, window)),
        );
    }
    row.into_any_element()
}

/// Centres a title-row button on the line of the tab labels.
fn tab_height_slot(button: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(ui_size(TAB_HEIGHT))
        .mb(px(-1.))
        .relative()
        .top(px(LABEL_DROP))
        .child(button)
}

fn capacity(count: usize, t: &Theme, window: &Window) -> usize {
    let fixed = LEADING_INSET
        + if cfg!(target_os = "macos") {
            0.
        } else {
            BUTTON_WIDTH + 6. + TAB_GAP
        }
        + BUTTON_WIDTH
        + TAB_GAP;
    let captions = if title_bar::DRAWN {
        CAPTION_BUTTONS_WIDTH
    } else {
        0.
    };
    let room = |fixed: f32| {
        let width = f32::from(window.viewport_size().width) - captions - t.scaled_font_size(fixed);
        (width / t.scaled_font_size(TAB_MIN_WIDTH + TAB_GAP)).floor() as usize
    };
    if room(fixed) >= count {
        count
    } else {
        room(fixed + MORE_WIDTH + TAB_GAP)
    }
}

fn strip_button(id: &'static str, t: &Theme) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(ui_size(BUTTON_HEIGHT))
        .rounded_md()
        .text_size(ui_size(13.))
        .text_color(rgb(t.fg_dim))
        .cursor_pointer()
        .occlude()
        .hover(|style| style.bg(rgb(t.toolbar_hover_bg)))
}

fn new_tab_button(t: &Theme, cx: &mut Context<RepoWindow>) -> Stateful<Div> {
    strip_button("repo-tab-open", t)
        .w(ui_size(BUTTON_WIDTH))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|view, event: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                let items = view.new_tab_menu(cx);
                view.open_context_menu(event.position, items, cx);
            }),
        )
        .child(icons::icon(glyph::PLUS, 13., t.fg_dim))
        .help(jayjay_i18n::menu::new_tab())
}

fn more_button(hidden: &[&Tab], t: &Theme, cx: &mut Context<RepoWindow>) -> Stateful<Div> {
    let items: Vec<ContextMenuItem> = hidden
        .iter()
        .map(|tab| {
            ContextMenuItem::new(
                tab.title(),
                glyph::APP_WINDOW,
                ContextAction::Tab(TabCommand::Activate(tab.id)),
            )
        })
        .collect();
    strip_button("repo-tab-more", t)
        .gap(ui_size(4.))
        .px(ui_size(10.))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |view, event: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                view.open_context_menu(event.position, items.clone(), cx);
            }),
        )
        .child(jayjay_i18n::menu::more_tabs(&hidden.len().to_string()))
        .child(icons::icon(glyph::CARET_DOWN, 10., t.fg_dim))
}
