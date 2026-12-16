use std::rc::Rc;

use gpui::{
    Anchor, AnyElement, App, BoxShadow, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, Pixels, Point, SharedString, StatefulInteractiveElement, Styled,
    Window, anchored, deferred, div, hsla, px, rgb,
};

use crate::app::theme::{Theme, ui_size};
use crate::ui::form::ROW_FONT_SIZE;
use crate::ui::icons::{self, glyph};

const MENU_MARGIN: f32 = 6.;

#[derive(Clone)]
pub(crate) struct DropdownOption {
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) group: Option<SharedString>,
}

/// The open menu of the `dropdown_button` with the same `id`.
#[derive(Clone)]
pub(crate) struct DropdownMenu {
    pub(crate) id: &'static str,
    pub(crate) anchor: Point<Pixels>,
    pub(crate) options: Vec<DropdownOption>,
}

impl DropdownMenu {
    pub(crate) fn render(
        self,
        selected: &str,
        t: &Theme,
        window: &Window,
        on_dismiss: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
        on_select: impl Fn(&String, &mut Window, &mut App) + 'static,
    ) -> AnyElement {
        let on_select: Rc<OnSelect> = Rc::new(on_select);
        let backdrop = div()
            .id("dropdown-backdrop")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .on_mouse_down(MouseButton::Left, on_dismiss);

        let mut panel = div()
            .id("dropdown-panel")
            .debug_selector(|| "dropdown-panel".to_owned())
            .flex()
            .flex_col()
            .max_h(window.viewport_size().height - px(2. * MENU_MARGIN))
            .overflow_y_scroll()
            .gap(ui_size(1.))
            .p(ui_size(8.))
            .bg(rgb(t.detail_bg))
            .border_1()
            .border_color(rgb(t.border))
            .rounded(ui_size(14.))
            .shadow(popup_shadow(t));

        let mut group = None;
        for option in self.options {
            if option.group != group {
                group = option.group.clone();
                panel = panel.children(group.clone().map(|title| group_header(title, t)));
            }
            let is_selected = selected == option.id;
            panel = panel.child(option_row(
                self.id,
                option,
                is_selected,
                t,
                on_select.clone(),
            ));
        }

        let menu = anchored()
            .anchor(Anchor::TopLeft)
            .position(self.anchor)
            .snap_to_window_with_margin(px(MENU_MARGIN))
            .child(panel);

        deferred(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .child(backdrop)
                .child(menu),
        )
        .with_priority(2)
        .into_any_element()
    }
}

type OnSelect = dyn Fn(&String, &mut Window, &mut App);

pub(crate) fn dropdown_button(
    id: &'static str,
    label: impl Into<SharedString>,
    t: &Theme,
    on_open: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id(SharedString::from(format!("dd-btn-{id}")))
        .debug_selector(move || format!("dd-btn-{id}"))
        .relative()
        .flex()
        .flex_shrink_1()
        .min_w_0()
        .max_w_full()
        .items_center()
        .justify_center()
        .h(px(t.scaled_control_height(32., ROW_FONT_SIZE)))
        .pl(ui_size(12.))
        .pr(ui_size(34.))
        .rounded_md()
        .bg(rgb(t.toggle_inactive_bg))
        .text_size(ui_size(ROW_FONT_SIZE))
        .text_color(rgb(t.fg))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(t.row_alt_bg)))
        .on_mouse_down(MouseButton::Left, on_open)
        .child(div().min_w_0().text_center().truncate().child(label.into()))
        .child(chevron(t))
        .into_any_element()
}

fn option_row(
    menu_id: &'static str,
    option: DropdownOption,
    is_selected: bool,
    t: &Theme,
    on_select: Rc<OnSelect>,
) -> AnyElement {
    let id = option.id;
    let row_id = format!("dd-{menu_id}-{id}");
    let row_bg = if is_selected {
        t.selected_accent
    } else {
        t.detail_bg
    };
    let hover_bg = if is_selected {
        t.selected_accent
    } else {
        t.selected_bg
    };
    let text_color = if is_selected { 0xffffff } else { t.fg };
    div()
        .id(SharedString::from(row_id.clone()))
        .debug_selector(move || row_id)
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .gap(ui_size(8.))
        .h(px(t.scaled_control_height(34., ROW_FONT_SIZE)))
        .px(ui_size(10.))
        .rounded_lg()
        .bg(rgb(row_bg))
        .text_size(ui_size(ROW_FONT_SIZE))
        .text_color(rgb(text_color))
        .cursor_pointer()
        .hover(move |s| s.bg(rgb(hover_bg)))
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            on_select(&id, window, cx);
        })
        .child(
            div()
                .flex_none()
                .w(ui_size(20.))
                .flex()
                .items_center()
                .justify_center()
                .children(is_selected.then(|| icons::icon(glyph::CHECK, 15., 0xffffff))),
        )
        .child(
            div()
                .flex_none()
                .truncate()
                .child(SharedString::from(option.label)),
        )
        .into_any_element()
}

fn group_header(title: SharedString, t: &Theme) -> AnyElement {
    div()
        .flex_none()
        .px(ui_size(10.))
        .pt(ui_size(8.))
        .pb(ui_size(2.))
        .text_size(ui_size(11.))
        .text_color(rgb(t.fg_dim))
        .child(title)
        .into_any_element()
}

fn popup_shadow(t: &Theme) -> Vec<BoxShadow> {
    let (wide, tight) = if t.is_dark {
        (0.32, 0.26)
    } else {
        (0.14, 0.08)
    };
    vec![
        BoxShadow::new(px(0.), px(10.), hsla(0., 0., 0., wide)).blur_radius(px(28.)),
        BoxShadow::new(px(0.), px(1.), hsla(0., 0., 0., tight)),
    ]
}

fn chevron(t: &Theme) -> AnyElement {
    div()
        .absolute()
        .right(ui_size(6.))
        .top(ui_size(5.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .w(ui_size(22.))
        .h(ui_size(22.))
        .rounded_full()
        .bg(rgb(t.row_alt_bg))
        .child(icons::icon(glyph::CARET_DOWN, 11., t.fg_dim))
        .into_any_element()
}
