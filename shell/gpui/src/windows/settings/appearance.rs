use crate::app::config::{AppConfig, AppearanceMode};
use gpui::{AnyElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div};
use jayjay_i18n::settings;

use super::SettingsView;
use super::dropdown_field::DropdownField;
use super::search::SettingsItem;
use super::theme_section::theme_section;
use crate::app::config;
use crate::app::theme::{Theme, ui_size};
use crate::ui::form::{field_row, form_group};
use crate::ui::icons::glyph;
use crate::ui::segmented::{segment, segmented};

pub(super) fn appearance_section(
    view: &SettingsView,
    cfg: &AppConfig,
    t: &Theme,
    window: &gpui::Window,
    cx: &mut gpui::Context<SettingsView>,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(ui_size(24.))
        .child(form_group(
            [field_row(
                glyph::CONTRAST,
                settings::page_appearance(),
                appearance_segmented(cfg.appearance, t),
                t,
            )],
            t,
        ))
        .child(form_group(
            [field_row(
                glyph::GLOBE,
                SettingsItem::Language.label(t),
                DropdownField::Language.button(cfg, t, cx),
                t,
            )],
            t,
        ))
        .child(theme_section(view, cfg, t, window, cx))
        .into_any_element()
}

fn appearance_segmented(current: AppearanceMode, t: &Theme) -> AnyElement {
    let segments = [
        (
            AppearanceMode::System,
            settings::appearance_system(),
            "appearance-system",
        ),
        (
            AppearanceMode::Light,
            settings::appearance_light(),
            "appearance-light",
        ),
        (
            AppearanceMode::Dark,
            settings::appearance_dark(),
            "appearance-dark",
        ),
    ]
    .map(|(mode, label, id)| {
        segment(id, label, mode == current, t)
            .on_click(move |_, _, cx| config::update(cx, move |c| c.appearance = mode))
    });
    segmented(segments, t).into_any_element()
}
