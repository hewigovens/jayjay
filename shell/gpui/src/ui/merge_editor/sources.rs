use gpui::{
    AnyElement, Div, Entity, InteractiveElement, IntoElement, ParentElement, SharedString,
    Stateful, Styled, div, px, rgb,
};

use crate::app::theme::{Theme, ui_size};
use crate::ui::icons::{self, glyph};
use crate::ui::primitives::{button, button_container};
use crate::ui::text_area::TextArea;

pub(crate) fn merge_base_toggle(
    id: impl Into<SharedString>,
    shows_base: bool,
    t: &Theme,
) -> Stateful<Div> {
    let (icon_glyph, label) = if shows_base {
        (glyph::ARROW_UTURN_BACK, jayjay_i18n::merge::show_sides())
    } else {
        (glyph::EYE, jayjay_i18n::merge::show_base())
    };
    button_container(id, t, false)
        .gap(ui_size(6.))
        .child(icons::icon(icon_glyph, 13., t.toggle_inactive_fg))
        .child(label)
}

pub(crate) fn merge_source_row(
    panels: impl IntoIterator<Item = AnyElement>,
    height: f32,
    t: &Theme,
) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .flex_none()
        .h(ui_size(height))
        .border_b_1()
        .border_color(rgb(t.border))
        .children(panels)
        .into_any_element()
}

pub(crate) fn merge_source_panel(
    index: usize,
    scroll_id: SharedString,
    label: impl Into<SharedString>,
    content: Entity<TextArea>,
    action: AnyElement,
    t: &Theme,
) -> AnyElement {
    let selector = scroll_id.to_string();
    let mut panel = div().flex().flex_col().flex_1().min_w_0().h_full();
    if index > 0 {
        panel = panel.border_l_1().border_color(rgb(t.border));
    }
    panel
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(ui_size(8.))
                .h(px(t.scaled_control_height(38., 12.)))
                .px(ui_size(10.))
                .bg(rgb(t.header_bg))
                .border_b_1()
                .border_color(rgb(t.border))
                .child(
                    div()
                        .flex_1()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_size(ui_size(12.))
                        .min_w_0()
                        .truncate()
                        .child(label.into()),
                )
                .child(action),
        )
        .child(
            div()
                .id(scroll_id)
                .debug_selector(move || selector.clone())
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(content),
        )
        .into_any_element()
}

pub(crate) fn merge_result_mode_button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    selected: bool,
    t: &Theme,
) -> Stateful<Div> {
    let id = id.into();
    let selector = id.to_string();
    let mut result = button(id, label, t, false)
        .debug_selector(move || selector.clone())
        .text_size(ui_size(10.));
    if !selected {
        result = result.text_color(rgb(t.fg_dim));
    }
    result
}
