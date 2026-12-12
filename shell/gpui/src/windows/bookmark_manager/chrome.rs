use gpui::{
    Animation, AnimationExt, AnyElement, ClickEvent, Context, InteractiveElement, IntoElement,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, div, ease_in_out, rgb,
};
use jayjay_core::BookmarkInfo;
use std::time::Duration;

use super::BookmarkManagerView;
use crate::app::config;
use crate::app::theme::{Theme, ui_size};
use crate::ui::button_group::action;
use crate::ui::icons::{self, glyph};
use crate::ui::primitives::{HelpTag, button, checkbox_row, dot_separator, toggle_icon_button};

#[derive(Clone, Copy, Default)]
pub(super) struct BookmarkStats {
    active: usize,
    deleted: usize,
    conflicted: usize,
}

impl BookmarkStats {
    pub(super) fn from_bookmarks(bookmarks: &[BookmarkInfo]) -> Self {
        let mut stats = Self::default();
        for bookmark in bookmarks {
            if bookmark.is_deleted {
                stats.deleted += 1;
            } else {
                stats.active += 1;
            }
            stats.conflicted += usize::from(bookmark.is_conflicted);
        }
        stats
    }
}

pub(super) fn header(
    view: &BookmarkManagerView,
    t: &Theme,
    cx: &mut Context<BookmarkManagerView>,
) -> AnyElement {
    let colors = |active| {
        if active {
            (t.toggle_active_bg, t.toggle_active_fg)
        } else {
            (t.toggle_inactive_bg, t.toggle_inactive_fg)
        }
    };
    let tree = config::current(cx).layout.tree_bookmark_list;
    let (mode_icon, mode_help) = if tree {
        (glyph::LIST_TREE, jayjay_i18n::bookmarks::flat())
    } else {
        (glyph::LIST, jayjay_i18n::bookmarks::tree())
    };
    let (search_icon, search_label) = if view.search_open {
        (glyph::X, jayjay_i18n::common::close())
    } else {
        (glyph::SEARCH, jayjay_i18n::repo::filter_bookmarks())
    };
    div()
        .flex()
        .flex_none()
        .flex_row()
        .items_center()
        .gap(ui_size(10.))
        .px(ui_size(16.))
        .min_h(ui_size(56.))
        .py(ui_size(8.))
        .bg(rgb(t.header_bg))
        .border_b_1()
        .border_color(rgb(t.border))
        .child(icons::icon(glyph::BOOKMARK, 15., t.fg))
        .child(
            div()
                .debug_selector(|| "bookmark-manager-title".to_owned())
                .text_size(ui_size(15.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child(jayjay_i18n::menu::bookmark_manager()),
        )
        .child(div().flex_1())
        .child(action(
            toggle_icon_button("bookmark-tree", mode_icon, colors(tree), t)
                .debug_selector(|| "bookmark-tree".to_owned())
                .aria_label(jayjay_i18n::bookmarks::view_mode())
                .aria_selected(tree)
                .help(mode_help),
            cx,
            |_, cx| config::update(cx, |c| c.layout.tree_bookmark_list ^= true),
        ))
        .children(view.search_open.then(|| {
            div()
                .overflow_hidden()
                .child(
                    div()
                        .id("bookmark-filter")
                        .debug_selector(|| "bookmark-filter".to_owned())
                        .w(ui_size(180.))
                        .child(view.filter.clone()),
                )
                .with_animation(
                    "bookmark-search-expand",
                    Animation::new(Duration::from_millis(180)).with_easing(ease_in_out),
                    |el, progress| el.w(ui_size(180. * progress)),
                )
        }))
        .child(action(
            toggle_icon_button("bookmark-search", search_icon, colors(view.search_open), t)
                .debug_selector(|| "bookmark-search".to_owned())
                .aria_label(search_label.clone())
                .aria_expanded(view.search_open)
                .help(search_label),
            cx,
            BookmarkManagerView::toggle_search,
        ))
        .into_any_element()
}

pub(super) fn footer(
    stats: BookmarkStats,
    show_deleted: bool,
    t: &Theme,
    cx: &mut Context<BookmarkManagerView>,
) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .flex_row()
        .items_center()
        .gap(ui_size(12.))
        .px(ui_size(16.))
        .min_h(ui_size(48.))
        .border_t_1()
        .border_color(rgb(t.border))
        .child(stat_label(
            "active",
            jayjay_i18n::bookmarks::active_count(stats.active),
            stats.active,
            t.fg_dim,
        ))
        .children((stats.deleted > 0).then(|| dot_separator(t)))
        .children((stats.deleted > 0).then(|| {
            stat_label(
                "deleted",
                jayjay_i18n::repo::deleted_count(stats.deleted),
                stats.deleted,
                t.fg_dim,
            )
        }))
        .children((stats.conflicted > 0).then(|| {
            stat_label(
                "conflicted",
                jayjay_i18n::repo::conflicted_count(stats.conflicted),
                stats.conflicted,
                t.tag_divergent_fg,
            )
        }))
        .child(div().flex_1())
        .child(
            checkbox_row(
                "bookmark-show-deleted",
                jayjay_i18n::repo::show_deleted(),
                show_deleted,
                t,
            )
            .on_click(cx.listener(|view, _: &ClickEvent, _, cx| {
                view.toggle_deleted(cx);
            })),
        )
        .child(
            button("bookmark-manager-done", jayjay_i18n::repo::done(), t, false)
                .debug_selector(|| "bookmark-manager-done".to_owned())
                .on_click(cx.listener(|_, _: &ClickEvent, window, _| {
                    window.remove_window();
                })),
        )
        .into_any_element()
}

fn stat_label(id: &'static str, text: String, count: usize, color: u32) -> AnyElement {
    let selector = SharedString::from(format!("bookmark-stat-{id}-{count}"));
    let debug_selector = selector.clone();
    div()
        .id(selector)
        .debug_selector(move || debug_selector.to_string())
        .flex_none()
        .text_size(ui_size(12.))
        .text_color(rgb(color))
        .child(SharedString::from(text))
        .into_any_element()
}
