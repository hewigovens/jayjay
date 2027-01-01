use std::sync::Arc;

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Pixels, Styled, div, px,
    rgb, rgba, uniform_list,
};

use super::gutter::{DiffEditLineRowState, diff_edit_line_row};
use super::header::{header_bg, header_row};
use super::rows::{DiffEditRow, DiffEditRowModel};
use crate::app::fonts;
use crate::app::theme::{Theme, ui_size};
use crate::diff::bounds_capture;
use crate::diff::line::GutterWidths;
use crate::repo::window::RepoWindow;
use crate::ui::icons::{self, glyph};
use crate::ui::loading::loading_label;
use crate::ui::scrollbar::vertical_uniform_scrollbar;

pub(super) fn diff_edit_body(
    view: &mut RepoWindow,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    view.ensure_diff_edit_files(cx);
    let model = view.diff_edit_row_model(cx);
    let count = model.rows.len();
    let theme = Arc::new(t.clone());
    let advance = fonts::mono_advance(cx, px(t.code_font_size()));
    let scroll = view.diff_edit.scroll.clone();
    let bounds = view.diff_edit.bounds.clone();
    let list = uniform_list(
        "diff-edit-rows",
        count,
        cx.processor(move |view, range: std::ops::Range<usize>, _window, cx| {
            range
                .map(|ix| row_at(view, &model, ix, &theme, advance, cx))
                .collect()
        }),
    )
    .track_scroll(&scroll);
    div()
        .id("diff-edit-body")
        .relative()
        .flex_1()
        .min_h_0()
        .child(bounds_capture(bounds))
        .child(list.h_full())
        .children(vertical_uniform_scrollbar(
            &scroll,
            px(count as f32 * t.code_line_height()),
            t,
            cx,
        ))
        .into_any_element()
}

fn row_at(
    view: &mut RepoWindow,
    model: &Arc<DiffEditRowModel>,
    ix: usize,
    t: &Theme,
    advance: Pixels,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    match &model.rows[ix] {
        DiffEditRow::Notice => notice_row(t),
        DiffEditRow::Gap => div().h(px(t.code_line_height())).into_any_element(),
        DiffEditRow::HeaderPad { top } => header_pad_row(*top, t),
        DiffEditRow::Header(file) => header_row(view, &model.files[*file], t, cx),
        DiffEditRow::Line {
            file,
            position: collapsed_line,
            full_position,
        } => {
            let card = &model.files[*file];
            let Some(line) = card
                .diff
                .as_ref()
                .and_then(|diff| diff.lines.get(collapsed_line.index() as usize))
            else {
                return div().h(px(t.code_line_height())).into_any_element();
            };
            let checked = full_position
                .is_some_and(|full| view.diff_edit.session.is_selected(card.path.as_ref(), full));
            diff_edit_line_row(
                DiffEditLineRowState {
                    path: &card.path,
                    line,
                    collapsed_line: *collapsed_line,
                    editable: full_position.is_some(),
                    checked,
                    advance,
                    widths: GutterWidths::new(card.largest_line_position, advance),
                },
                t,
                cx,
            )
        }
        DiffEditRow::Placeholder { loading, .. } => placeholder_row(
            if *loading {
                loading_label(jayjay_i18n::repo::loading_file_diff_ellipsis(), t).into_any_element()
            } else {
                jayjay_i18n::repo::no_textual_preview_available_for_this().into_any_element()
            },
            t,
        ),
    }
}

fn notice_row(t: &Theme) -> AnyElement {
    div()
        .flex()
        .w_full()
        .items_center()
        .gap(ui_size(8.))
        .h(px(t.code_line_height()))
        .px(px(t.scaled_code_font_size(18.)))
        .text_size(ui_size(11.))
        .text_color(rgb(t.fg_dim))
        .child(icons::icon(glyph::INFO, 11., t.fg_dim))
        .child(jayjay_i18n::repo::projected_renamed_and_non_text_files())
        .into_any_element()
}

fn header_pad_row(top: bool, t: &Theme) -> AnyElement {
    let mut pad = div().size_full().bg(rgba(header_bg(t)));
    if top {
        pad = pad.rounded_t_lg();
    } else {
        pad = pad.rounded_b_lg();
    }
    div()
        .w_full()
        .h(px(t.code_line_height()))
        .px(px(t.scaled_code_font_size(18.)))
        .child(pad)
        .into_any_element()
}

fn placeholder_row(content: AnyElement, t: &Theme) -> AnyElement {
    div()
        .flex()
        .w_full()
        .items_center()
        .h(px(t.code_line_height()))
        .px(px(t.scaled_code_font_size(36.)))
        .text_size(ui_size(11.))
        .text_color(rgb(t.fg_dim))
        .child(content)
        .into_any_element()
}
