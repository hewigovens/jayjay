use gpui::{
    Div, InteractiveElement, ParentElement, SharedString, Stateful, StatefulInteractiveElement,
    Styled, div, px, rgb,
};

use jayjay_core::diff::TAB_SPACES;

use super::selection_bg;
use crate::app::theme::{Theme, ui_size};
use crate::ui::input::{LineBreaks, LineEdit, LineInput};

pub fn line_input_content(
    input: &LineInput,
    placeholder: impl Into<SharedString>,
    theme: &Theme,
    caret_id: Option<&'static str>,
) -> Stateful<Div> {
    let scroll_id = SharedString::from(format!("{}-scroll", caret_id.unwrap_or("line-input")));
    let scroll_selector = scroll_id.clone();
    line_edit_content(
        input.edit(),
        placeholder,
        input.caret_visible(),
        theme,
        caret_id,
    )
    .id(scroll_id)
    .debug_selector(move || scroll_selector.to_string())
    .flex_1()
    .w_full()
    .overflow_x_scroll()
    .track_scroll(input.scroll_handle())
}

pub fn line_edit_content(
    input: &LineEdit,
    placeholder: impl Into<SharedString>,
    caret_visible: bool,
    theme: &Theme,
    caret_id: Option<&'static str>,
) -> Div {
    let mut row = div()
        .flex()
        .flex_row()
        .items_center()
        .min_w_0()
        .overflow_hidden();

    if input.is_empty() {
        return row
            .child(caret_slot(caret_visible, theme, caret_id, false))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(rgb(theme.fg_faint))
                    .child(placeholder.into()),
            );
    }

    let text = input.text();
    let cursor = input.cursor_offset();
    let selection = input.selection_range();
    if selection.is_empty() {
        let after = &text[cursor..];
        return row
            .child(text_segment(&text[..cursor], theme.fg))
            .child(caret_slot(caret_visible, theme, caret_id, after.is_empty()))
            .child(text_segment(after, theme.fg));
    }

    if input.selection_reversed() {
        row = row
            .child(text_segment(&text[..selection.start], theme.fg))
            .child(caret_slot(caret_visible, theme, caret_id, false))
            .child(selection_segment(&text[selection.clone()], theme))
            .child(text_segment(&text[selection.end..], theme.fg));
    } else {
        let after = &text[selection.end..];
        row = row
            .child(text_segment(&text[..selection.start], theme.fg))
            .child(selection_segment(&text[selection.clone()], theme))
            .child(caret_slot(caret_visible, theme, caret_id, after.is_empty()))
            .child(text_segment(after, theme.fg));
    }
    row
}

fn shown_text(text: &str) -> SharedString {
    text.replace('\n', LineBreaks::SYMBOL)
        .replace('\t', TAB_SPACES)
        .into()
}

fn text_segment(text: &str, color: u32) -> Div {
    div()
        .flex_none()
        .text_color(rgb(color))
        .child(shown_text(text))
}

fn selection_segment(text: &str, theme: &Theme) -> Div {
    div()
        .debug_selector(|| "line-input-selection".to_owned())
        .flex_none()
        .bg(selection_bg(theme))
        .text_color(rgb(theme.fg))
        .child(shown_text(text))
}

fn caret_slot(visible: bool, theme: &Theme, id: Option<&'static str>, reserve_width: bool) -> Div {
    let mut slot = div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .w(px(1.))
        .h(ui_size(16.));
    if !reserve_width {
        slot = slot.mr(-px(1.));
    }
    if visible {
        let caret = div()
            .absolute()
            .left(px(0.))
            .top(px(0.))
            .w(px(1.))
            .h(ui_size(16.))
            .bg(rgb(theme.fg));
        slot = match id {
            Some(id) => slot.child(caret.id(id).debug_selector(move || id.to_owned())),
            None => slot.child(caret),
        };
    }
    slot
}

#[cfg(test)]
mod tests {
    use super::shown_text;

    #[test]
    fn line_breaks_and_tabs_are_visible_on_one_line() {
        assert_eq!(shown_text("if a {\n\tb();"), "if a {↵    b();");
    }
}
