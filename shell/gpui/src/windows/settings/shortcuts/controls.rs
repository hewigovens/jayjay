use super::view::ShortcutSettings;
use crate::app::theme::{Theme, ui_size};
use crate::ui::icons;
use crate::ui::primitives::Activate as _;
use gpui::{
    Context, Div, InteractiveElement, ParentElement, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Window, div, rgb,
};

impl ShortcutSettings {
    pub(super) fn button(
        id: impl Into<SharedString>,
        label: String,
        t: &Theme,
        cx: &Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        Self::control(id.into(), label.clone(), t, cx, action)
            .px(ui_size(8.))
            .py(ui_size(5.))
            .text_size(ui_size(12.))
            .child(label)
    }

    pub(super) fn icon_button(
        id: impl Into<SharedString>,
        glyph_str: &'static str,
        aria_label: String,
        t: &Theme,
        cx: &Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        Self::control(id.into(), aria_label, t, cx, action)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(ui_size(20.))
            .border_color(gpui::transparent_black())
            .child(icons::icon(glyph_str, 12., t.fg_dim))
    }

    pub(super) fn control(
        id: SharedString,
        aria_label: String,
        t: &Theme,
        cx: &Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        let selector = id.to_string();
        div()
            .id(id)
            .debug_selector(move || selector.clone())
            .aria_label(aria_label)
            .rounded_sm()
            .border_1()
            .border_color(rgb(t.border))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(t.selected_bg)))
            .focus(|s| s.border_color(rgb(t.selected_accent)))
            .on_activate(cx.listener(move |this, _, window, cx| action(this, window, cx)))
    }
}
