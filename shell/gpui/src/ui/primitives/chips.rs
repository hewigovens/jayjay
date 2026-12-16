use gpui::{Div, FontWeight, ParentElement, SharedString, Styled, div, rgb, rgba};

use crate::app::fonts::CodeText as _;
use crate::app::theme::{Theme, ui_size, with_alpha};
use crate::ui::icons;

pub(crate) fn capsule(label: impl Into<SharedString>, bg: u32, fg: u32, font_size: f32) -> Div {
    div()
        .flex_none()
        .px(ui_size(6.))
        .py(ui_size(1.))
        .rounded_full()
        .bg(rgb(bg))
        .text_color(rgb(fg))
        .text_size(ui_size(font_size))
        .child(label.into())
}

/// A small count or state label on a translucent fill of its own `color`.
pub(crate) fn tinted_badge(label: impl Into<SharedString>, color: u32, t: &Theme) -> Div {
    div()
        .flex_none()
        .px(ui_size(5.))
        .py(ui_size(1.))
        .rounded_full()
        .bg(rgba(with_alpha(color, if t.is_dark { 0x2a } else { 0x1f })))
        .text_size(ui_size(9.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(color))
        .child(label.into())
}

pub(crate) fn key_cap(label: impl Into<SharedString>, t: &Theme) -> Div {
    div()
        .flex_none()
        .min_w(ui_size(18.))
        .px(ui_size(6.))
        .py(ui_size(2.))
        .rounded(ui_size(5.))
        .border_1()
        .border_color(rgb(t.border))
        .bg(rgb(t.row_alt_bg))
        .code_font()
        .text_size(ui_size(12.))
        .text_color(rgb(t.fg))
        .text_center()
        .child(label.into())
}

/// Returns `Div`, not `impl IntoElement`, so callers can chain `.id()` / `.on_mouse_down()`.
pub(crate) fn icon_chip(
    glyph_str: &'static str,
    label: impl Into<SharedString>,
    bg: u32,
    fg: u32,
    icon_color: u32,
    font_size: f32,
) -> Div {
    div()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .gap(ui_size(3.))
        .px(ui_size(6.))
        .py(ui_size(1.))
        .rounded_full()
        .bg(rgb(bg))
        .text_color(rgb(fg))
        .text_size(ui_size(font_size))
        .child(icons::icon(glyph_str, font_size, icon_color))
        .child(label.into())
}

pub(crate) fn icon_label(
    glyph_str: &'static str,
    label: impl Into<SharedString>,
    icon_size: f32,
    icon_color: u32,
) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(ui_size(6.))
        .child(icons::icon(glyph_str, icon_size, icon_color))
        .child(label.into())
}
