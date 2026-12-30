use std::ops::Range;

use gpui::{
    Div, FontWeight, InteractiveElement, ParentElement, Pixels, SharedString, Styled, div, px, rgb,
};
use jayjay_core::diff::{ConflictLineKind, DiffLine, DiffSpanStyle, conflict_display_text};

use crate::app::fonts::CodeText as _;
use crate::app::theme::Theme;

use super::super::spans::line_text;
use super::super::wrap::selection_cols_in_fragment;
use super::colors::code_colors;
use crate::ui::input::selection_bg;

/// Keeps the first column clear of the 3px conflict stripe; column↔pixel math adds it back.
pub const CODE_INSET: f32 = 6.;

pub fn content_row(
    line: &DiffLine,
    theme: &Theme,
    find_query: Option<&str>,
    selection_cols: Option<Range<usize>>,
    advance: Pixels,
) -> Div {
    if line.style == DiffSpanStyle::Separator {
        return separator_content(line, theme, selection_cols.is_some());
    }
    let (bg, base_text_fg) = code_colors(line.style, line.conflict_kind, line.reflowed, theme);

    if let Some(label) = conflict_label(line) {
        let mut row = div()
            .relative()
            .flex()
            .items_center()
            .w_full()
            .h(px(theme.code_line_height()))
            .bg(rgb(bg))
            .code_text(12., theme)
            .line_height(px(theme.code_line_height()))
            .text_color(rgb(base_text_fg))
            .font_weight(FontWeight::MEDIUM)
            .px(px(theme.scaled_code_font_size(16.)))
            .children(conflict_stripe_overlay(line.conflict_kind, theme))
            .child(SharedString::from(conflict_display_line(
                label,
                line.conflict_kind,
            )));
        if let Some(cols) = selection_cols {
            row = row.child(selection_overlay(cols, advance, theme));
        }
        return row;
    }

    let mut row = div()
        .relative()
        .flex()
        .w_full()
        .h(px(theme.code_line_height()))
        .pl(px(CODE_INSET))
        .bg(rgb(bg))
        .code_text(12., theme)
        .line_height(px(theme.code_line_height()))
        .whitespace_nowrap()
        .children(conflict_stripe_overlay(line.conflict_kind, theme))
        .child(line_text(
            &line.spans,
            base_text_fg,
            line.style,
            line.reflowed,
            theme,
            find_query,
        ));
    if let Some(cols) = selection_cols {
        row = row.child(selection_overlay(cols, advance, theme));
    }
    row
}

pub fn conflict_stripe_overlay(kind: ConflictLineKind, theme: &Theme) -> Option<Div> {
    (kind != ConflictLineKind::None).then(|| {
        div()
            .absolute()
            .left(px(0.))
            .top(px(0.))
            .w(px(3.))
            .h_full()
            .bg(rgb(theme.diff_conflict_stripe))
    })
}

// MUST be the row's last child — siblings paint in declaration order.
pub fn selection_overlay(cols: Range<usize>, advance: Pixels, theme: &Theme) -> Div {
    let left = CODE_INSET + cols.start as f32 * f32::from(advance);
    let width = (cols.end.saturating_sub(cols.start)) as f32 * f32::from(advance);
    div()
        .absolute()
        .left(px(left))
        .top(px(0.))
        .w(px(width.max(2.)))
        .h(px(theme.code_line_height()))
        .bg(selection_bg(theme))
}

/// Underlines `cols` of a source line in the `fragment` of it that a row shows.
pub fn link_underline(
    cols: &Range<usize>,
    fragment: Range<usize>,
    advance: Pixels,
    theme: &Theme,
) -> Option<Div> {
    let cols = selection_cols_in_fragment(cols.clone(), fragment.start, fragment.end)?;
    Some(
        div()
            .debug_selector(|| "diff-symbol-link".to_owned())
            .absolute()
            .left(px(CODE_INSET + cols.start as f32 * f32::from(advance)))
            .bottom(px(1.))
            .w(px(cols.len() as f32 * f32::from(advance)))
            .h(px(1.))
            .bg(rgb(theme.fg)),
    )
}

pub(super) fn conflict_label(line: &DiffLine) -> Option<String> {
    match line.conflict_kind {
        ConflictLineKind::Start | ConflictLineKind::End | ConflictLineKind::Section => {
            conflict_display_text(line.conflict_kind, &line.text())
        }
        _ => None,
    }
}

fn conflict_display_line(label: String, kind: ConflictLineKind) -> String {
    match kind {
        ConflictLineKind::Section => format!("    {label}"),
        _ => format!("  {label}"),
    }
}

fn separator_content(line: &DiffLine, theme: &Theme, is_selected: bool) -> Div {
    let label = line.text();
    let label = if label.is_empty() {
        String::from("…")
    } else {
        label
    };
    let bg = if is_selected {
        theme.selected_bg
    } else {
        theme.diff_separator_bg
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .w_full()
        .h(px(theme.code_line_height()))
        .bg(rgb(bg))
        .code_font()
        .text_size(px(theme.compact_code_font_size()))
        .line_height(px(theme.code_line_height()))
        .text_color(rgb(theme.diff_text_dim))
        .px(px(theme.scaled_code_font_size(20.)))
        .child(SharedString::from(label))
}
