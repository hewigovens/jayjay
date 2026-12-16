use gpui::{
    AnyElement, ClipboardItem, Context, Div, InteractiveElement, IntoElement, SharedString,
    Stateful, StatefulInteractiveElement,
};

use crate::app::config;
use crate::app::theme::Theme;
use crate::ui::form::field_row;
use crate::ui::icons::glyph;
use crate::ui::primitives::{boolean_toggle_button, icon_button};

use super::SettingsView;

pub(super) fn feedback_copy_icon_button(
    id: &'static str,
    value: impl Into<String>,
    copied: bool,
    t: &Theme,
    cx: &mut Context<SettingsView>,
) -> Stateful<Div> {
    let selector = copy_feedback_selector(id, copied);
    copy_action(
        icon_button(
            id,
            if copied { glyph::CHECK } else { glyph::COPY },
            12.,
            24.,
            20.,
            if copied { t.success_fg } else { t.fg_faint },
            t,
        )
        .debug_selector(move || selector.clone()),
        id,
        value.into(),
        cx,
    )
}

fn copy_action(
    element: Stateful<Div>,
    id: &'static str,
    value: String,
    cx: &mut Context<SettingsView>,
) -> Stateful<Div> {
    element.on_click(cx.listener(move |view, _, _, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(value.clone()));
        view.mark_copied(id.into(), cx);
    }))
}

fn copy_feedback_selector(id: &str, copied: bool) -> String {
    if copied {
        format!("{id}-copied")
    } else {
        id.to_owned()
    }
}

pub(super) fn toggle_field(
    glyph_str: &'static str,
    label: impl IntoElement,
    active: bool,
    mutate: fn(&mut crate::app::config::AppConfig),
    id: &'static str,
    t: &Theme,
) -> AnyElement {
    let value = boolean_toggle_button(
        SharedString::from(format!("setting-{id}")),
        active,
        t,
        move |_, _, cx| {
            config::update(cx, mutate);
        },
    );

    field_row(glyph_str, label, value, t)
}
