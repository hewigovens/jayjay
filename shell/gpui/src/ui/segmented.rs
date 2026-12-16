use gpui::{
    Div, InteractiveElement, ParentElement, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled, div, rgb, transparent_black,
};

use crate::app::theme::{Theme, ui_size};
use crate::ui::form::ROW_FONT_SIZE;

/// The shared track behind a row of `segment`s.
pub(crate) fn segmented(segments: impl IntoIterator<Item = Stateful<Div>>, t: &Theme) -> Div {
    div()
        .flex()
        .flex_row()
        .flex_none()
        .gap(ui_size(1.))
        .p(ui_size(2.))
        .rounded_md()
        .bg(rgb(t.toggle_inactive_bg))
        .children(segments)
}

/// One choice of a `segmented` control; the caller attaches `on_click`, or `on_activate` to make it a tab stop.
pub(crate) fn segment(
    id: &'static str,
    label: impl Into<SharedString>,
    selected: bool,
    t: &Theme,
) -> Stateful<Div> {
    let label = label.into();
    let (bg, fg) = if selected {
        (t.toggle_active_bg, t.toggle_active_fg)
    } else {
        (t.toggle_inactive_bg, t.toggle_inactive_fg)
    };
    let focus_ring = rgb(t.selected_accent);
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .role(Role::Button)
        .aria_label(label.clone())
        .aria_toggled(selected.into())
        .flex()
        .justify_center()
        .px(ui_size(9.))
        .py(ui_size(2.))
        .rounded_md()
        .border_1()
        .border_color(transparent_black())
        .focus(move |style| style.border_color(focus_ring))
        .bg(rgb(bg))
        .text_size(ui_size(ROW_FONT_SIZE))
        .text_color(rgb(fg))
        .cursor_pointer()
        .child(label)
}
