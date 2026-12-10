use gpui::{
    AnyElement, ClickEvent, Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, WindowAppearance, div,
    px, rgb,
};

use super::SettingsView;
use super::font_preview::theme_preview;
use super::search::SettingsItem;
use super::shared::{DETAIL_FONT_SIZE, ROW_FONT_SIZE, field_row, form_section};
use crate::app::config::{self, AppConfig, AppearanceMode};
use crate::app::theme::{Theme, ui_size};
use crate::ui::icons::{self, glyph};
use crate::ui::navigation::{ListNav, ListNavKeys, list_nav_from_key};
use jayjay_core::{ColorTheme, color_themes};
use jayjay_i18n::settings;

const THEME_GRID_COLUMNS: usize = 2;

pub(super) fn theme_section(
    view: &SettingsView,
    cfg: &AppConfig,
    t: &Theme,
    window: &Window,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    let edited_dark = view.edited_theme_dark.unwrap_or(t.is_dark);
    let themes: Vec<ColorTheme> = color_themes()
        .into_iter()
        .filter(|theme| theme.is_dark == edited_dark)
        .collect();
    let current_id = cfg.diff.palette.resolve(edited_dark).id;
    let preview = preview_theme(cfg, edited_dark);
    let footnote = if edited_dark {
        settings::theme_used_dark()
    } else {
        settings::theme_used_light()
    };

    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(ui_size(8.))
        .child(form_section(
            settings::colors(),
            [
                field_row(
                    glyph::CONTRAST,
                    SettingsItem::Theme.label(t),
                    theme_side_segmented(edited_dark, t, cx),
                    t,
                ),
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .min_w_0()
                    .py(ui_size(10.))
                    .gap(ui_size(8.))
                    .child(theme_grid(
                        &themes,
                        &current_id,
                        edited_dark,
                        &view.theme_grid_focus,
                        view.theme_grid_focus.is_focused(window),
                        t,
                        cx,
                    ))
                    .child(theme_preview(&preview, cx))
                    .into_any_element(),
            ],
            t,
        ))
        .child(
            div()
                .px(ui_size(12.))
                .text_size(ui_size(DETAIL_FONT_SIZE))
                .text_color(rgb(t.fg_dim))
                .child(SharedString::from(footnote)),
        )
        .into_any_element()
}

fn theme_side_segmented(
    edited_dark: bool,
    t: &Theme,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .gap(ui_size(1.))
        .p(ui_size(2.))
        .rounded_md()
        .bg(rgb(t.toggle_inactive_bg))
        .child(theme_side_option(
            false,
            settings::appearance_light(),
            !edited_dark,
            "theme-side-light",
            t,
            cx,
        ))
        .child(theme_side_option(
            true,
            settings::appearance_dark(),
            edited_dark,
            "theme-side-dark",
            t,
            cx,
        ))
        .into_any_element()
}

fn theme_side_option(
    is_dark: bool,
    label: String,
    active: bool,
    id: &'static str,
    t: &Theme,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    let (bg, fg) = if active {
        (t.toggle_active_bg, t.toggle_active_fg)
    } else {
        (t.toggle_inactive_bg, t.toggle_inactive_fg)
    };
    div()
        .id(SharedString::from(id))
        .debug_selector(move || id.to_owned())
        .px(ui_size(10.))
        .py(ui_size(3.))
        .rounded_md()
        .bg(rgb(bg))
        .text_size(ui_size(ROW_FONT_SIZE))
        .text_color(rgb(fg))
        .cursor_pointer()
        .on_click(cx.listener(move |view, _: &ClickEvent, _w, cx| {
            view.edited_theme_dark = Some(is_dark);
            cx.notify();
        }))
        .child(label)
        .into_any_element()
}

fn theme_grid(
    themes: &[ColorTheme],
    current_id: &str,
    edited_dark: bool,
    focus: &FocusHandle,
    focused: bool,
    t: &Theme,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    let rows = themes.iter().map(|theme| {
        theme_row(
            theme,
            theme.id == current_id,
            edited_dark,
            focus.clone(),
            focused,
            t,
        )
    });

    div()
        .id("settings-theme-list")
        .debug_selector(|| "settings-theme-list".to_owned())
        .track_focus(focus)
        .on_key_down(cx.listener(|view, ev: &KeyDownEvent, _w, cx| {
            view.handle_theme_grid_key(ev, cx);
        }))
        .grid()
        .grid_cols(THEME_GRID_COLUMNS as u16)
        .w_full()
        .gap(ui_size(6.))
        .children(rows)
        .into_any_element()
}

fn theme_row(
    theme: &ColorTheme,
    is_selected: bool,
    edited_dark: bool,
    focus: FocusHandle,
    focused: bool,
    t: &Theme,
) -> AnyElement {
    let id = theme.id.clone();
    let selector = format!("theme-row-{id}");
    let (border, border_width) = if is_selected {
        (t.selected_accent, if focused { 2. } else { 1. })
    } else {
        (t.border, 1.)
    };
    let checkmark = if is_selected {
        icons::icon(glyph::CHECK, 13., t.selected_accent).into_any_element()
    } else {
        div().w(ui_size(13.)).into_any_element()
    };

    div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector.clone())
        .flex()
        .flex_row()
        .items_center()
        .min_w_0()
        .h(px(t.scaled_control_height(30., ROW_FONT_SIZE)))
        .px(ui_size(8.))
        .gap(ui_size(8.))
        .rounded(ui_size(6.))
        .border(ui_size(border_width))
        .border_color(rgb(border))
        .bg(rgb(if is_selected {
            t.selected_bg
        } else {
            t.detail_bg
        }))
        .text_size(ui_size(ROW_FONT_SIZE))
        .text_color(rgb(t.fg))
        .cursor_pointer()
        .hover(move |s| {
            s.bg(rgb(if is_selected {
                t.selected_bg
            } else {
                t.row_alt_bg
            }))
        })
        .on_click(move |_: &ClickEvent, window, cx| {
            window.focus(&focus, cx);
            let value = id.clone();
            config::update(cx, move |c| {
                if edited_dark {
                    c.diff.palette.dark = value.clone();
                } else {
                    c.diff.palette.light = value.clone();
                }
            });
        })
        .child(theme_swatch_tile(theme, t))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(SharedString::from(theme.name.clone())),
        )
        .child(checkmark)
        .into_any_element()
}

fn theme_swatch_tile(theme: &ColorTheme, t: &Theme) -> AnyElement {
    let bar = |color: u32| {
        div()
            .w(ui_size(3.))
            .h(ui_size(10.))
            .rounded(ui_size(1.))
            .bg(rgb(color))
    };
    div()
        .flex_none()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(ui_size(2.))
        .w(ui_size(22.))
        .h(ui_size(16.))
        .rounded(ui_size(4.))
        .border_1()
        .border_color(rgb(t.border))
        .bg(rgb(theme.seed.background))
        .child(bar(theme.repo.graph_line))
        .child(bar(theme.colors.gutter_added_fg))
        .child(bar(theme.colors.gutter_removed_fg))
        .into_any_element()
}

fn preview_theme(cfg: &AppConfig, is_dark: bool) -> Theme {
    let mode = if is_dark {
        AppearanceMode::Dark
    } else {
        AppearanceMode::Light
    };
    Theme::for_appearance(mode, WindowAppearance::Light, &cfg.diff.palette).with_typography(cfg)
}

impl SettingsView {
    fn handle_theme_grid_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        if self.open_dropdown.is_some() {
            return;
        }
        let plain = !ev.keystroke.modifiers.modified();
        let step = match ev.keystroke.key.as_str() {
            "left" if plain => -1,
            "right" if plain => 1,
            _ => match list_nav_from_key(ev, ListNavKeys::CONTENT_LIST) {
                Some(ListNav::Previous) => -(THEME_GRID_COLUMNS as isize),
                Some(ListNav::Next) => THEME_GRID_COLUMNS as isize,
                None => return,
            },
        };
        let edited_dark = self
            .edited_theme_dark
            .unwrap_or_else(|| crate::app::theme::theme(cx).is_dark);
        let themes: Vec<ColorTheme> = color_themes()
            .into_iter()
            .filter(|t| t.is_dark == edited_dark)
            .collect();
        let current_id = config::current(cx).diff.palette.resolve(edited_dark).id;
        let Some(next_ix) = themes
            .iter()
            .position(|t| t.id == current_id)
            .and_then(|ix| ix.checked_add_signed(step))
            .filter(|&ix| ix < themes.len())
        else {
            return;
        };
        let next_id = themes[next_ix].id.clone();
        config::update(cx, move |c| {
            if edited_dark {
                c.diff.palette.dark = next_id.clone();
            } else {
                c.diff.palette.light = next_id.clone();
            }
        });
    }
}
