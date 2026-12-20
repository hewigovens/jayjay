use std::ops::RangeInclusive;

use gpui::{
    AnyElement, App, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app::fonts::CodeText as _;
use crate::app::theme::{Theme, ui_size};
use crate::ui::icons;
use crate::ui::primitives::Enabled as _;

pub(crate) const ROW_FONT_SIZE: f32 = 13.;
pub(crate) const DETAIL_FONT_SIZE: f32 = 11.;

pub(crate) fn form_section(
    title: impl IntoElement,
    rows: impl IntoIterator<Item = AnyElement>,
    t: &Theme,
) -> Div {
    div()
        .flex()
        .flex_col()
        .w_full()
        .min_w_0()
        .gap(ui_size(8.))
        .child(
            div()
                .px(ui_size(12.))
                .text_size(ui_size(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(t.fg_dim))
                .child(title),
        )
        .child(form_group(rows, t))
}

pub(crate) fn form_footer(text: impl Into<SharedString>, t: &Theme) -> Div {
    div()
        .px(ui_size(12.))
        .text_size(ui_size(DETAIL_FONT_SIZE))
        .text_color(rgb(t.fg_dim))
        .child(text.into())
}

pub(crate) fn form_group(rows: impl IntoIterator<Item = AnyElement>, t: &Theme) -> Div {
    let mut group = div()
        .flex()
        .flex_col()
        .w_full()
        .min_w_0()
        .px(ui_size(12.))
        .rounded(ui_size(10.))
        .bg(rgb(t.row_alt_bg));
    for (index, row) in rows.into_iter().enumerate() {
        if index > 0 {
            group = group.child(div().flex_none().h(px(1.)).bg(rgb(t.row_border)));
        }
        group = group.child(div().flex_none().w_full().min_w_0().child(row));
    }
    group
}

pub(crate) fn form_row() -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .w_full()
        .min_w_0()
        .min_h(ui_size(40.))
        .text_size(ui_size(ROW_FONT_SIZE))
        .gap(ui_size(8.))
}

pub(crate) fn detail_row(
    glyph_str: &'static str,
    label: impl IntoElement,
    detail: impl Into<SharedString>,
    detail_color: u32,
    t: &Theme,
) -> Div {
    form_row()
        .py(ui_size(5.))
        .child(icons::icon(glyph_str, 14., t.fg_dim).w(ui_size(16.)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                // Padding the clip box leaves room for a revealed label's highlight.
                .px(ui_size(6.))
                .mx(ui_size(-6.))
                .py(ui_size(3.))
                .my(ui_size(-3.))
                .text_color(rgb(t.fg))
                .child(label),
        )
        .child(
            div()
                .flex_shrink_1()
                .max_w(gpui::relative(0.55))
                .min_w_0()
                .truncate()
                // Monospaced diagnostics belong to the interface and must not resize with the code font.
                .code_font()
                .text_size(ui_size(DETAIL_FONT_SIZE))
                .text_color(rgb(detail_color))
                .child(detail.into()),
        )
}

pub(crate) fn field_row(
    glyph_str: &'static str,
    label: impl IntoElement,
    value: AnyElement,
    t: &Theme,
) -> AnyElement {
    form_row()
        .py(ui_size(6.))
        .gap(ui_size(6.))
        .child(icons::icon(glyph_str, 14., t.fg_dim).w(ui_size(16.)))
        .child(div().flex_1().min_w_0().text_color(rgb(t.fg)).child(label))
        .child(
            div()
                .max_w(gpui::relative(0.6))
                .min_w_0()
                .ml(ui_size(6.))
                .child(value),
        )
        .into_any_element()
}

/// A value with − and + buttons; `on_step` receives -1 or 1 and the buttons stop at the ends of `bounds`.
pub(crate) fn stepper(
    id: &'static str,
    label: impl Into<SharedString>,
    value: f32,
    bounds: RangeInclusive<f32>,
    t: &Theme,
    on_step: impl Fn(f32, &mut App) + Copy + 'static,
) -> AnyElement {
    let step_button = |suffix: &'static str, label: &'static str, sign: f32, enabled: bool| {
        let id = format!("{id}-{suffix}");
        div()
            .id(SharedString::from(id.clone()))
            .debug_selector(move || id.clone())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(px(t.scaled_control_height(28., 14.)))
            .h(px(t.scaled_control_height(28., 14.)))
            .bg(rgb(t.toggle_inactive_bg))
            .text_size(ui_size(14.))
            .text_color(rgb(t.fg))
            .child(label)
            .enabled(enabled, |button| {
                button
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(t.row_alt_bg)))
                    .on_click(move |_, _, cx| on_step(sign, cx))
            })
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(ui_size(8.))
        .child(
            div()
                .max_w(ui_size(360.))
                .min_w_0()
                .truncate()
                .text_size(ui_size(ROW_FONT_SIZE))
                .text_color(rgb(t.fg_dim))
                .child(label.into()),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(ui_size(1.))
                .p(ui_size(1.))
                .rounded_md()
                .overflow_hidden()
                .bg(rgb(t.border))
                .child(step_button("decrease", "−", -1., value > *bounds.start()))
                .child(step_button("increase", "+", 1., value < *bounds.end())),
        )
        .into_any_element()
}
