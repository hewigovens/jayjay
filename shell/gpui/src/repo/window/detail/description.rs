use super::description_layout::{BODY_FONT, COLUMN_GAP};
use super::header::DetailHeaderState;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px, rgb, svg,
};
use jayjay_core::ChangeInfo;

use crate::app::theme::{HEADER_HEIGHT, Theme, ui_size};
use crate::diff::DETAIL_INSET;
use crate::diff::file_row_height;
use crate::repo::window::dag_row::first_line;
use crate::repo::window::{FocusStop, RepoWindow, focus_ring};
use crate::ui::icons::{self, glyph, icon};
use crate::ui::primitives::HelpTag;

const COLLAPSED_HEIGHT: f32 = 80.;

fn whole_lines(cap: f32, line_height: f32) -> f32 {
    (cap / line_height).floor().max(1.) * line_height
}

pub(super) fn description_block(
    state: &DetailHeaderState<'_>,
    details: Option<AnyElement>,
    actions: Option<AnyElement>,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let DetailHeaderState {
        change,
        body,
        line_height,
        ..
    } = *state;
    let layout = state.expanded.as_ref();
    let has_body = !body.is_empty();
    let expanded = layout.is_some();
    let card_beside_text = layout.is_some_and(|layout| layout.card_beside_text);

    let collapsed_cap = whole_lines(COLLAPSED_HEIGHT.min(file_row_height(t) - 12.), line_height);
    let cap = layout.map_or(collapsed_cap, |layout| {
        whole_lines(layout.body_height, line_height)
    });

    let scroll = div()
        .id(format!(
            "description-body-{}-{expanded}",
            change.commit_id.id
        ))
        .debug_selector(|| "description-body".to_owned())
        .flex()
        .flex_col()
        .min_w_0()
        .min_h(px(line_height))
        .max_h(px(cap))
        .when(card_beside_text, |el| el.flex_1())
        .overflow_y_scroll()
        .child(
            div()
                .text_size(ui_size(BODY_FONT))
                .line_height(px(line_height))
                .text_color(rgb(t.fg))
                .debug_selector(|| "description-text".to_owned())
                .child(body.clone()),
        );
    // Below the text, the details keep their height and the text gives way when the pane is short.
    let content = div()
        .flex()
        .min_h_0()
        .py(ui_size(6.))
        .map(|el| {
            if card_beside_text {
                el.items_start().gap(ui_size(COLUMN_GAP))
            } else {
                el.flex_col().gap(ui_size(12.))
            }
        })
        .when(has_body, |el| el.child(scroll))
        .children(details);

    div()
        .flex()
        .flex_col()
        .min_h_0()
        .debug_selector(|| "detail-description".to_owned())
        .px(px(t.scaled_font_size(DETAIL_INSET)))
        .child(title_row(state, actions, t, cx))
        .when(has_body || expanded, |el| el.child(content))
        .into_any_element()
}

fn title_row(
    state: &DetailHeaderState<'_>,
    actions: Option<AnyElement>,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> Div {
    let DetailHeaderState {
        change, focused, ..
    } = *state;
    let expanded = state.expanded.is_some();
    let title = first_line(&change.description);
    let has_description = !change.description.trim().is_empty();
    let toggle = focus_ring(
        div().id("description-expansion"),
        focused == Some(FocusStop::ExpandDescription),
        t,
    )
    .debug_selector(|| "description-expansion".to_owned())
    .size(ui_size(22.))
    .flex_shrink_0()
    .flex()
    .items_center()
    .justify_center()
    .cursor_pointer()
    .child(
        svg()
            .path(if expanded {
                icons::COLLAPSE_VERTICAL_SVG
            } else {
                icons::EXPAND_VERTICAL_SVG
            })
            .size(ui_size(18.))
            .text_color(rgb(t.fg_dim)),
    )
    .help(if expanded {
        jayjay_i18n::repo::collapse_description()
    } else {
        jayjay_i18n::repo::expand_description()
    })
    .on_click(cx.listener(|view, _, window, cx| {
        if view.description.panel_blocked {
            if view.find.query.is_some() {
                view.close_find(cx);
            }
            if view.file_filter_focus.is_focused(window) {
                view.focus_handle.focus(window, cx);
            }
            view.description.expanded = true;
            cx.notify();
        } else {
            view.toggle_description(cx);
        }
    }));

    div()
        .flex()
        .items_center()
        .gap(ui_size(8.))
        .flex_shrink_0()
        .py(ui_size(6.))
        .min_h(px(t.scaled_font_size(HEADER_HEIGHT)))
        .when(has_description, |el| {
            el.child(
                div()
                    .debug_selector(|| "description-title".to_owned())
                    .min_w_0()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_size(ui_size(20.))
                    .line_height(px(t.scaled_font_size(HEADER_HEIGHT - 12.)))
                    .text_color(rgb(t.fg))
                    .child(SharedString::from(title)),
            )
        })
        .when(!has_description, |el| {
            el.child(
                div()
                    .debug_selector(|| "description-empty".to_owned())
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_size(ui_size(20.))
                    .line_height(px(t.scaled_font_size(HEADER_HEIGHT - 12.)))
                    .text_color(rgb(t.fg_faint))
                    .child(jayjay_i18n::repo::no_description()),
            )
        })
        .when_some(edit_button(change, focused, t, cx), |el, button| {
            el.child(button)
        })
        .child(toggle)
        .when_some(actions, |el, actions| {
            el.child(div().flex_1().min_w(ui_size(8.))).child(actions)
        })
}

fn edit_button(
    change: &ChangeInfo,
    focused: Option<FocusStop>,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> Option<AnyElement> {
    if !change.edits_description_in_header() {
        return None;
    }

    let is_empty = change.description.trim().is_empty();
    Some(
        focus_ring(
            div().id(SharedString::from("edit-description")),
            focused == Some(FocusStop::EditDescription),
            t,
        )
        .debug_selector(|| "edit-description".to_owned())
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .gap(ui_size(4.))
        .text_size(ui_size(12.))
        .text_color(rgb(t.fg_dim))
        .rounded_md()
        .child(icon(glyph::PENCIL, 12., t.fg_dim))
        .child(if is_empty {
            jayjay_i18n::repo::add_description()
        } else {
            jayjay_i18n::menu::edit()
        })
        .cursor_pointer()
        .hover(|s| s.bg(rgb(t.row_alt_bg)))
        .help(if is_empty {
            jayjay_i18n::repo::add_description()
        } else {
            jayjay_i18n::repo::edit_description_sentence()
        })
        .on_click(cx.listener(|view, _, _, cx| view.edit_selected_description(cx)))
        .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::whole_lines;

    #[test]
    fn whole_lines_snap_the_cap_down_to_full_lines() {
        assert_eq!(whole_lines(34., 19.5), 19.5);
        assert_eq!(whole_lines(300., 19.5), 292.5);
        assert_eq!(whole_lines(10., 19.5), 19.5);
    }
}
