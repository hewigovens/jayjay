use gpui::{Div, ParentElement, SharedString, Styled, div, px, rgb};
use jayjay_core::diff::side_by_side::{RowSide, SideBySideRow};
use jayjay_core::diff::{ConflictLineKind, DiffSpanStyle, LinePosition};

use crate::app::fonts::CodeText as _;
use crate::app::theme::Theme;

use super::find_highlights::FindRowMatch;
use super::line::{CODE_INSET, GutterWidths, code_colors, conflict_stripe_overlay, line_bg_color};
use super::spans::line_text;

pub fn sbs_row_is_separator(row: &SideBySideRow) -> bool {
    row.old.style == DiffSpanStyle::Separator
}

fn sbs_separator_label(row: &SideBySideRow) -> String {
    let label: String = row.old.spans.iter().map(|s| s.text.as_str()).collect();
    if label.is_empty() {
        String::from("…")
    } else {
        label
    }
}

pub fn sbs_old_gutter(row: &SideBySideRow, theme: &Theme, widths: GutterWidths) -> Div {
    if sbs_row_is_separator(row) {
        return separator_gutter(theme, widths);
    }
    side_gutter(
        row.old.line_position,
        row.old.style,
        row.old.conflict_kind,
        theme,
        widths,
    )
}

pub fn sbs_new_gutter(row: &SideBySideRow, theme: &Theme, widths: GutterWidths) -> Div {
    if sbs_row_is_separator(row) {
        return separator_gutter(theme, widths);
    }
    side_gutter(
        row.new.line_position,
        row.new.style,
        row.new.conflict_kind,
        theme,
        widths,
    )
}

pub fn sbs_old_content(row: &SideBySideRow, theme: &Theme, matches: &[FindRowMatch]) -> Div {
    if sbs_row_is_separator(row) {
        return separator_content(sbs_separator_label(row), theme);
    }
    side_content(&row.old, theme, matches)
}

pub fn sbs_new_content(row: &SideBySideRow, theme: &Theme, matches: &[FindRowMatch]) -> Div {
    if sbs_row_is_separator(row) {
        return separator_content(sbs_separator_label(row), theme);
    }
    side_content(&row.new, theme, matches)
}

fn side_gutter(
    line_position: Option<LinePosition>,
    style: DiffSpanStyle,
    conflict_kind: ConflictLineKind,
    theme: &Theme,
    widths: GutterWidths,
) -> Div {
    let bg = line_bg_color(style, conflict_kind, theme);
    widths
        .number_cell(line_position, theme, bg)
        .code_text(12., theme)
}

fn side_content(side: &RowSide, theme: &Theme, matches: &[FindRowMatch]) -> Div {
    let (bg, base_text_fg) = code_colors(side.style, side.conflict_kind, side.reflowed, theme);

    div()
        .relative()
        .flex()
        .flex_1()
        .min_w_0()
        .h(px(theme.code_line_height()))
        .pl(px(CODE_INSET))
        .bg(rgb(bg))
        .code_text(12., theme)
        .line_height(px(theme.code_line_height()))
        .whitespace_nowrap()
        .children(conflict_stripe_overlay(side.conflict_kind, theme))
        .child(line_text(
            &side.spans,
            base_text_fg,
            side.style,
            side.reflowed,
            theme,
            matches,
        ))
}

fn separator_gutter(theme: &Theme, widths: GutterWidths) -> Div {
    div()
        .w(px(widths.number))
        .h(px(theme.code_line_height()))
        .bg(rgb(theme.diff_separator_bg))
}

fn separator_content(label: String, theme: &Theme) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .flex_1()
        .min_w_0()
        .h(px(theme.code_line_height()))
        .bg(rgb(theme.diff_separator_bg))
        .code_font()
        .text_size(px(theme.compact_code_font_size()))
        .line_height(px(theme.code_line_height()))
        .text_color(rgb(theme.diff_text_dim))
        .px(px(theme.scaled_code_font_size(20.)))
        .child(SharedString::from(label))
}
