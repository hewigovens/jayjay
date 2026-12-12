use gpui::{
    AnyElement, Context, Div, InteractiveElement, KeyDownEvent, MouseButton, ParentElement, Role,
    SharedString, Stateful, StatefulInteractiveElement, Styled, div, rgb,
};
use std::rc::Rc;

use crate::app::theme::{Theme, ui_size};
use crate::ui::primitives::{HelpTag, TOOLBAR_BUTTON_HEIGHT, TOOLBAR_BUTTON_WIDTH};

/// Leading/trailing get the capsule's fully rounded outer caps; inner segments stay flat-sided.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GroupEdge {
    Leading,
    Inner,
    Trailing,
}

/// No background or border of its own at rest — `button_group` supplies the shared fill; hover and press light a pill inset in this segment.
pub(crate) fn group_item(
    id: impl Into<SharedString>,
    tooltip: impl Into<SharedString>,
    edge: GroupEdge,
    theme: &Theme,
) -> Stateful<Div> {
    let id = id.into();
    let hover = theme.toolbar_hover_bg;
    let pressed = theme.selected_bg;
    let el = div()
        .id(id.clone())
        .group(id.clone())
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(ui_size(TOOLBAR_BUTTON_WIDTH))
        .h_full()
        .cursor_pointer()
        .child(
            div()
                .id("hover")
                .absolute()
                .inset(ui_size(3.))
                .rounded_full()
                .group_hover(id.clone(), move |s| s.bg(rgb(hover)))
                .group_active(id, move |s| s.bg(rgb(pressed))),
        )
        .help(tooltip.into())
        // Keeps a double click from zooming the window and, like a native toolbar button, leaves focus put.
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default());
    match edge {
        GroupEdge::Leading => el.rounded_l_full(),
        GroupEdge::Trailing => el.rounded_r_full(),
        GroupEdge::Inner => el,
    }
}

/// Supplies the shared background for `group_item`s and rounds only the outer ends.
pub(crate) fn button_group(theme: &Theme, children: Vec<AnyElement>) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .h(ui_size(TOOLBAR_BUTTON_HEIGHT))
        .rounded_full()
        .overflow_hidden()
        .bg(rgb(theme.toolbar_group_bg))
        .children(children)
}

pub(crate) fn action<T: 'static>(
    control: Stateful<Div>,
    cx: &Context<T>,
    action: impl Fn(&mut T, &mut Context<T>) + 'static,
) -> Stateful<Div> {
    let action = Rc::new(action);
    let click = action.clone();
    control
        .tab_index(0)
        .role(Role::Button)
        .on_click(cx.listener(move |view, _, _, cx| click(view, cx)))
        .on_key_down(cx.listener(move |view, event: &KeyDownEvent, _, cx| {
            if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                cx.stop_propagation();
                action(view, cx);
            }
        }))
}
