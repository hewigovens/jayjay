use gpui::{
    AnyElement, ClickEvent, Context, FocusHandle, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px, rgb,
};

use super::FindState;
use crate::app::fonts::CodeText as _;
use crate::app::theme::{Theme, ui_size};
use crate::repo::window::RepoWindow;
use crate::ui::icons::{self, glyph};
use crate::ui::input::{LineInput, line_input_content};

pub(crate) fn render_find_bar(
    query: &LineInput,
    find: &FindState<'_>,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let (match_count, match_current) = (find.match_count, find.match_current);
    let count_label = if query.is_empty() {
        String::new()
    } else if match_count == 0 {
        jayjay_i18n::repo::no_matches()
    } else {
        jayjay_i18n::repo::match_position(match_current.number(), match_count)
    };
    div()
        .debug_selector(|| "find-bar".to_owned())
        .flex()
        .flex_row()
        .items_center()
        .gap(ui_size(8.))
        .px(ui_size(12.))
        .py(ui_size(6.))
        .bg(rgb(t.header_bg))
        .border_b_1()
        .border_color(rgb(t.border))
        .child(icons::icon(glyph::SEARCH, 12., t.fg_dim))
        .child(search_input(query, find.ime_focus.clone(), t, cx))
        .child(
            div()
                .flex_none()
                .text_size(ui_size(10.))
                .text_color(rgb(t.fg_dim))
                .child(SharedString::from(count_label)),
        )
        .child(nav_controls(match_count > 0, t, cx))
        .into_any_element()
}

fn search_input(
    query: &LineInput,
    ime_focus: Option<FocusHandle>,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    div()
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .gap(ui_size(2.))
        .flex_1()
        .min_w_0()
        .code_text(12., t)
        .child(LineInput::ime_layer(
            cx.entity(),
            ime_focus,
            RepoWindow::find_input,
            RepoWindow::find_query_edited,
        ))
        .child(line_input_content(
            query,
            jayjay_i18n::diff::type_to_find_ellipsis(),
            t,
            None,
        ))
        .into_any_element()
}

fn nav_controls(enabled: bool, t: &Theme, cx: &mut Context<RepoWindow>) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(ui_size(2.))
        .child(nav_button("<", true, enabled, t, cx))
        .child(nav_button(">", false, enabled, t, cx))
        .child(done_button(t, cx))
        .into_any_element()
}

fn nav_button(
    symbol: &'static str,
    previous: bool,
    enabled: bool,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let fg = if enabled { t.fg_dim } else { t.fg_faint };
    let hover_bg = t.row_alt_bg;
    let mut button = div()
        .id(if previous {
            "find-nav-previous"
        } else {
            "find-nav-next"
        })
        .flex()
        .items_center()
        .justify_center()
        .w(px(t.scaled_control_height(20., 11.)))
        .h(px(t.scaled_control_height(20., 11.)))
        .rounded_md()
        .code_text(11., t)
        .text_color(rgb(fg))
        .child(symbol);

    if enabled {
        button = button
            .cursor_pointer()
            .hover(move |s| s.bg(rgb(hover_bg)))
            .on_click(
                cx.listener(move |view, _ev: &ClickEvent, _w: &mut Window, cx| {
                    view.find_advance(previous, cx);
                }),
            );
    }

    button.into_any_element()
}

fn done_button(t: &Theme, cx: &mut Context<RepoWindow>) -> AnyElement {
    let hover_bg = t.row_alt_bg;
    div()
        .id("find-done")
        .flex()
        .items_center()
        .justify_center()
        .h(px(t.scaled_control_height(20., 11.)))
        .px(ui_size(6.))
        .rounded_md()
        .text_size(ui_size(11.))
        .text_color(rgb(t.fg_dim))
        .child(jayjay_i18n::repo::done())
        .cursor_pointer()
        .hover(move |s| s.bg(rgb(hover_bg)))
        .on_click(cx.listener(|view, _ev: &ClickEvent, _w: &mut Window, cx| {
            view.close_find(cx);
        }))
        .into_any_element()
}
