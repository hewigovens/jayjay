use gpui::{
    AnyElement, App, InteractiveElement, IntoElement, ParentElement, Styled, Window, div, px, rgb,
};

use super::image_adjustment::{AdjustmentKind, ImageAdjustment};
use crate::app::theme::Theme;

pub(super) fn split(
    path: &str,
    before: AnyElement,
    after: AnyElement,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let state = ImageAdjustment::state(path, AdjustmentKind::Split, window, cx);
    let fraction = state.read(cx).fraction;

    let padding = theme.scaled_font_size(16.);
    let divider_width = ImageAdjustment::width(theme);
    div()
        .relative()
        .flex()
        .flex_row()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .p(px(padding))
        .bg(rgb(theme.detail_bg))
        .child(
            div()
                .flex()
                .flex_basis(px(0.))
                .flex_grow(fraction)
                .min_w_0()
                .min_h_0()
                .debug_selector(|| "image-before-column".to_owned())
                .child(before),
        )
        .child(ImageAdjustment::handle(&state, theme, cx))
        .child(
            div()
                .flex()
                .flex_basis(px(0.))
                .flex_grow(1. - fraction)
                .min_w_0()
                .min_h_0()
                .debug_selector(|| "image-after-column".to_owned())
                .child(after),
        )
        .child(ImageAdjustment::events(state, 2. * padding + divider_width))
        .into_any_element()
}
