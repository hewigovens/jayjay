use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, InteractiveElement, IntoElement, ParentElement,
    Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, px, rgb, svg,
};
use jayjay_core::DiffProjection;
use jayjay_core::image_diff::ImageDiffMode;

use super::super::DiffViewMode;
use crate::app::config;
use crate::app::theme::{Theme, ui_size};
use crate::diff::projection;
use crate::repo::window::ref_chips::copy_feedback_button;
use crate::repo::window::{RepoWindow, focus_ring};
use crate::ui::icons::{self, glyph};
use crate::ui::primitives::{HelpTag, MIN_HIT_TARGET};

pub(super) fn file_editor_button(
    compact: bool,
    focused: bool,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    focus_ring(
        header_action(
            "edit-working-copy-file",
            glyph::PENCIL,
            (!compact).then(jayjay_i18n::diff::edit_file),
            false,
            t,
        )
        .help(jayjay_i18n::diff::edit_this_working_copy_file())
        .on_click(cx.listener(|view, _, _, cx| {
            view.enter_selected_file_editor(None, cx);
        })),
        focused,
        t,
    )
    .into_any_element()
}

/// The click target runs back across `leading_reach` (in `ui_size` units) to the row's edge and spans `row_height` pixels.
pub(crate) fn collapse_chevron(
    id: impl Into<gpui::ElementId>,
    collapsed: bool,
    leading_reach: f32,
    row_height: f32,
    t: &Theme,
) -> Stateful<Div> {
    const GLYPH: f32 = 10.;
    const TRAILING_REACH: f32 = (MIN_HIT_TARGET - GLYPH) / 2.;
    let glyph_str = if collapsed {
        glyph::CARET_RIGHT
    } else {
        glyph::CARET_DOWN
    };
    let glyph_height = t.scaled_font_size(GLYPH);
    let height = row_height.max(t.scaled_font_size(MIN_HIT_TARGET));
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .justify_end()
        .w(ui_size(leading_reach + GLYPH + TRAILING_REACH))
        .pr(ui_size(TRAILING_REACH))
        .ml(ui_size(-leading_reach))
        .mr(ui_size(-TRAILING_REACH))
        .h(px(height))
        .my(px((glyph_height - height) / 2.))
        .cursor_pointer()
        // Icon fonts sit high, like the file icon beside it.
        .child(icons::icon(glyph_str, GLYPH, t.fg_faint).relative().top(px(1.)))
}

pub(crate) fn file_collapse_buttons(
    compact: bool,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> [AnyElement; 2] {
    let button = |id: &'static str, path: &'static str, label: String| {
        let icon = svg()
            .path(path)
            .size(ui_size(12.))
            .text_color(rgb(t.fg_dim));
        header_action_with(id, icon, (!compact).then(|| label.clone()), false, t).help(label)
    };
    [
        button(
            "stack-expand-all",
            icons::EXPAND_VERTICAL_SVG,
            jayjay_i18n::repo::expand_all(),
        )
        .on_click(cx.listener(|view, _, _, cx| view.expand_all_stacked_files(cx)))
        .into_any_element(),
        button(
            "stack-collapse-all",
            icons::COLLAPSE_VERTICAL_SVG,
            jayjay_i18n::repo::collapse_all(),
        )
        .on_click(cx.listener(|view, _, _, cx| view.collapse_all_stacked_files(cx)))
        .into_any_element(),
    ]
}

pub(crate) fn edit_diff_button(
    compact: bool,
    focused: bool,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    focus_ring(
        header_action(
            "edit-diff",
            glyph::EDIT_CODE,
            (!compact).then(jayjay_i18n::diff::edit_diff),
            false,
            t,
        )
        .help(jayjay_i18n::diff::open_dedicated_diff_edit_mode())
        .on_click(cx.listener(|view, _, _, cx| view.enter_diff_edit(cx))),
        focused,
        t,
    )
    .into_any_element()
}

pub(super) fn mark_reviewed_button(
    reviewed: bool,
    compact: bool,
    focused: bool,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let help = if reviewed {
        jayjay_i18n::menu::mark_files_unreviewed(1)
    } else {
        jayjay_i18n::menu::mark_files_reviewed(1)
    };
    focus_ring(
        header_action(
            "mark-reviewed",
            glyph::CHECK,
            (!compact).then(jayjay_i18n::repo::reviewed),
            reviewed,
            t,
        )
        .help(help)
        .on_click(cx.listener(|view, _, _, cx| view.toggle_reviewed_for_selected_file(cx))),
        focused,
        t,
    )
    .into_any_element()
}

pub(crate) fn view_mode_button(
    mode: DiffViewMode,
    compact: bool,
    focused: bool,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    focus_ring(
        header_action(
            "toggle-mode",
            mode_glyph(mode),
            (!compact).then(|| mode_label(mode)),
            false,
            t,
        )
        .help(match mode {
            DiffViewMode::Unified => jayjay_i18n::diff::switch_to_side_by_side(),
            DiffViewMode::SideBySide => jayjay_i18n::diff::switch_to_unified(),
        })
        .on_click(cx.listener(|view, _event: &ClickEvent, _window, cx| {
            view.toggle_view_mode(cx);
        })),
        focused,
        t,
    )
    .into_any_element()
}

pub(super) fn projection_button(
    projection: &DiffProjection,
    active: bool,
    compact: bool,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    preview_button(
        "toggle-projection-preview",
        projection::icon(Some(projection)),
        if active {
            projection::active_help(Some(projection))
        } else {
            projection::help(Some(projection))
        },
        active,
        compact,
        t,
        cx.listener(|view, _event: &ClickEvent, _window, cx| {
            view.toggle_projection_rich_preview(cx);
        }),
    )
}

pub(super) fn source_button(
    active: bool,
    compact: bool,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    header_action(
        "toggle-projection-source",
        glyph::FILE_CODE,
        (!compact).then(jayjay_i18n::diff::source),
        active,
        t,
    )
    .help(if active {
        jayjay_i18n::diff::show_notebook_diff()
    } else {
        jayjay_i18n::diff::show_source_diff()
    })
    .on_click(cx.listener(|view, _event: &ClickEvent, _window, cx| {
        view.toggle_projection_source(cx);
    }))
    .into_any_element()
}

pub(super) fn svg_preview_button(
    active: bool,
    compact: bool,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    preview_button(
        "toggle-svg-preview",
        glyph::EYE,
        if active {
            jayjay_i18n::diff::show_source_diff()
        } else {
            jayjay_i18n::diff::show_rendered_svg_preview()
        },
        active,
        compact,
        t,
        cx.listener(|view, _event: &ClickEvent, _window, cx| {
            view.toggle_svg_rich_preview(cx);
        }),
    )
}

pub(super) fn markdown_preview_button(
    active: bool,
    compact: bool,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    preview_button(
        "toggle-markdown-preview",
        glyph::EYE,
        jayjay_i18n::diff::show_rendered_markdown(),
        active,
        compact,
        t,
        cx.listener(|view, _event: &ClickEvent, _window, cx| {
            view.toggle_markdown_rich_preview(cx);
        }),
    )
}

pub(crate) fn image_mode_buttons(t: &Theme, cx: &App) -> Div {
    let current = ImageDiffMode::from_id(&config::current(cx).diff.image_mode);
    div()
        .flex()
        .flex_none()
        .flex_row()
        .items_center()
        .gap(ui_size(2.))
        .children(ImageDiffMode::ALL.map(|mode| {
            let (id, path) = match mode {
                ImageDiffMode::SideBySide => {
                    ("image-mode-side-by-side", icons::IMAGE_SIDE_BY_SIDE_SVG)
                }
                ImageDiffMode::Swipe => ("image-mode-swipe", icons::IMAGE_SWIPE_SVG),
                ImageDiffMode::OnionSkin => ("image-mode-onion-skin", icons::IMAGE_ONION_SKIN_SVG),
            };
            let active = mode == current;
            let icon = svg()
                .path(path)
                .size(ui_size(12.))
                .text_color(rgb(if active { t.toggle_active_fg } else { t.fg_dim }));
            header_action_with(id, icon, None, active, t)
                .focusable()
                .tab_stop(true)
                .role(Role::Button)
                .aria_label(mode.label())
                .aria_toggled(active.into())
                .help(mode.label())
                .on_click(move |_, window, cx| {
                    config::update(cx, |cfg| cfg.diff.image_mode = mode.id().into());
                    window.refresh();
                })
        }))
}

pub(super) fn html_external_open_button(url: String, t: &Theme) -> AnyElement {
    header_action("open-html-external", glyph::EXTERNAL_LINK, None, false, t)
        .help(jayjay_i18n::diff::open_working_copy_html_in_default())
        .on_click(move |_, _, cx| crate::app::links::open_url(cx, &url))
        .into_any_element()
}

pub(super) fn exit_annotate_button(t: &Theme, cx: &mut Context<RepoWindow>) -> AnyElement {
    div()
        .id(SharedString::from("exit-annotate"))
        .flex()
        .flex_row()
        .items_center()
        .gap(ui_size(4.))
        .px(ui_size(8.))
        .py(ui_size(3.))
        .rounded_md()
        .bg(rgb(t.toggle_active_bg))
        .text_size(ui_size(11.))
        .text_color(rgb(t.toggle_active_fg))
        .cursor_pointer()
        .on_click(cx.listener(|view, _event: &ClickEvent, _w, cx| {
            view.toggle_annotate(cx);
        }))
        .child(icons::icon(glyph::X, 11., t.toggle_active_fg))
        .child(jayjay_i18n::repo::exit_annotate())
        .into_any_element()
}

pub(crate) fn path_copy_button(
    id: SharedString,
    value: String,
    just_copied: bool,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    copy_feedback_button(id, value, just_copied, t.fg_dim, t, cx)
        .debug_selector(|| "diff-copy-path".to_owned())
        .relative()
        .top(px(1.))
        .into_any_element()
}

fn preview_button<F>(
    id: &'static str,
    glyph_str: &'static str,
    help: impl Into<SharedString>,
    active: bool,
    compact: bool,
    t: &Theme,
    on_click: F,
) -> AnyElement
where
    F: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    let help = help.into();
    header_action(
        id,
        glyph_str,
        (!compact).then(jayjay_i18n::common::preview),
        active,
        t,
    )
    .help(help)
    .on_click(on_click)
    .into_any_element()
}

fn header_action(
    id: &'static str,
    glyph_str: &'static str,
    label: Option<String>,
    active: bool,
    t: &Theme,
) -> Stateful<Div> {
    let fg = if active { t.toggle_active_fg } else { t.fg_dim };
    header_action_with(id, icons::icon(glyph_str, 12., fg), label, active, t)
}

fn header_action_with(
    id: &'static str,
    icon: impl IntoElement,
    label: Option<String>,
    active: bool,
    t: &Theme,
) -> Stateful<Div> {
    const GROUP: &str = "header-action";
    let fg = if active { t.toggle_active_fg } else { t.fg_dim };
    let height = t.scaled_control_height(22., 11.);
    let target = height.max(t.scaled_font_size(MIN_HIT_TARGET));
    let pill = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(ui_size(4.))
        .px(ui_size(6.))
        .h(px(height))
        .rounded_md()
        .text_size(ui_size(11.))
        .text_color(rgb(fg))
        .group_hover(GROUP, |s| s.bg(rgb(t.row_alt_bg)).text_color(rgb(t.fg)))
        .child(icon)
        .when_some(label, |el, label| el.child(label));
    div()
        .id(SharedString::from(id))
        .debug_selector(move || id.to_owned())
        .group(GROUP)
        .flex()
        .flex_none()
        .items_center()
        .h(px(target))
        .my(px((height - target) / 2.))
        .cursor_pointer()
        .child(pill)
}

fn mode_glyph(mode: DiffViewMode) -> &'static str {
    match mode {
        DiffViewMode::Unified => glyph::ROWS,
        DiffViewMode::SideBySide => glyph::COLUMNS,
    }
}

pub(crate) fn mode_label(mode: DiffViewMode) -> String {
    match mode {
        DiffViewMode::Unified => jayjay_i18n::diff::unified(),
        DiffViewMode::SideBySide => jayjay_i18n::diff::side_by_side(),
    }
}
