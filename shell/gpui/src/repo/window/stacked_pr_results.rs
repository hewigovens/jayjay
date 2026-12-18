use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, rgb, rgba,
};
use jayjay_core::StackLayerOutcome;

use super::RepoWindow;
use crate::app::fonts::CodeText as _;
use crate::app::theme::{Theme, ui_size};
use crate::ui::primitives::button;

pub(super) fn results_body(
    result: &jayjay_core::StackedPrResult,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let mut list = div()
        .id("stacked-pr-results")
        .flex()
        .flex_col()
        .gap(ui_size(6.))
        .max_h(ui_size(300.))
        .overflow_y_scroll();
    for (index, layer) in result.layers.iter().enumerate() {
        let (label, color) = match layer.outcome {
            StackLayerOutcome::Created => (jayjay_i18n::repo::created(), t.success_fg),
            StackLayerOutcome::Updated => (jayjay_i18n::repo::updated(), t.toggle_active_fg),
            StackLayerOutcome::Failed => (jayjay_i18n::repo::failed(), t.error_fg),
        };
        let mut title = div()
            .flex()
            .items_center()
            .gap(ui_size(7.))
            .child(
                div()
                    .px(ui_size(5.))
                    .py(ui_size(2.))
                    .rounded_sm()
                    .bg(rgba((color << 8) | 0x22))
                    .text_size(ui_size(9.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(rgb(color))
                    .child(label),
            )
            .child(if layer.title.is_empty() {
                layer.bookmark.clone()
            } else {
                layer.title.clone()
            });
        if !layer.pr_url.is_empty() {
            let url = layer.pr_url.clone();
            title = title.child(
                div()
                    .id(("stacked-pr-url", index))
                    .debug_selector(move || format!("stacked-pr-url-{index}"))
                    .cursor_pointer()
                    .text_color(rgb(t.toggle_active_fg))
                    .child(format!(
                        "#{}",
                        jayjay_core::pull_request_identifier(layer.pr_number, &url)
                    ))
                    .on_click(move |_, _, cx| crate::app::links::open_url(cx, &url)),
            );
        }
        list = list.child(
            div()
                .id(("stacked-pr-result", index))
                .debug_selector(move || format!("stacked-pr-result-{index}"))
                .flex()
                .flex_col()
                .gap(ui_size(4.))
                .px(ui_size(10.))
                .py(ui_size(8.))
                .rounded_md()
                .bg(rgb(t.row_alt_bg))
                .text_size(ui_size(12.))
                .child(title)
                .child(
                    div()
                        .code_text(10., t)
                        .text_color(rgb(t.fg_dim))
                        .child(SharedString::from(layer.detail.clone())),
                ),
        );
    }
    div()
        .flex()
        .flex_col()
        .gap(ui_size(10.))
        .child(list)
        .child(
            div()
                .text_size(ui_size(11.))
                .text_color(rgb(t.fg_dim))
                .child(SharedString::from(result.message.clone())),
        )
        .child(
            div().flex().justify_end().child(
                button("stacked-pr-done", jayjay_i18n::repo::done(), t, true)
                    .on_click(cx.listener(|view, _, _, cx| view.complete_stacked_pr(cx))),
            ),
        )
        .into_any_element()
}

pub(super) fn error_body(error: &str, t: &Theme, cx: &mut Context<RepoWindow>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(ui_size(12.))
        .child(
            div()
                .px(ui_size(9.))
                .py(ui_size(8.))
                .rounded_md()
                .bg(rgba((t.error_fg << 8) | 0x18))
                .text_size(ui_size(11.))
                .text_color(rgb(t.error_fg))
                .child(SharedString::from(error.to_owned())),
        )
        .child(
            div()
                .flex()
                .justify_end()
                .gap(ui_size(8.))
                .child(
                    button("stacked-pr-close", jayjay_i18n::common::close(), t, false)
                        .on_click(cx.listener(|view, _, _, cx| view.close_stacked_pr(cx))),
                )
                .child(
                    button("stacked-pr-retry", jayjay_i18n::repo::retry(), t, true)
                        .on_click(cx.listener(|view, _, _, cx| view.retry_stacked_pr(cx))),
                ),
        )
        .into_any_element()
}

pub(super) fn centered_message(message: impl Into<SharedString>, t: &Theme) -> AnyElement {
    div()
        .h(ui_size(80.))
        .flex()
        .items_center()
        .justify_center()
        .text_size(ui_size(12.))
        .text_color(rgb(t.fg_dim))
        .child(message.into())
        .into_any_element()
}
