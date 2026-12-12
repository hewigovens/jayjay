use std::collections::BTreeMap;

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, div, list, rgb,
};
use jayjay_core::bookmark_tree::BookmarkTreeRow;
use jayjay_core::{BookmarkInfo, RemoteBookmarkTarget, RemoteSyncStatus};

use super::BookmarkManagerView;
use crate::app::config;
use crate::app::fonts::CodeText as _;
use crate::app::theme::{FONT_ID, Theme, ui_size};
use crate::repo::window::{compact_id, id_cell};
use crate::ui::button_group::action;
use crate::ui::icons::{self, glyph};
use crate::ui::primitives::capsule;

fn row_padding(depth: u32) -> gpui::Rems {
    ui_size(16. + 18. * depth.min(12) as f32)
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(super) enum Section {
    Tracked,
    Local,
    Remote,
    Deleted,
}

impl From<&BookmarkInfo> for Section {
    fn from(bookmark: &BookmarkInfo) -> Self {
        if bookmark.is_deleted {
            Self::Deleted
        } else if !bookmark.has_local_target {
            Self::Remote
        } else if bookmark.is_tracking_remote {
            Self::Tracked
        } else {
            Self::Local
        }
    }
}

enum Row {
    Header(Section, usize),
    Bookmark(usize, Option<BookmarkTreeRow>),
    Group(Section, BookmarkTreeRow),
}

pub(super) fn bookmark_list(
    view: &mut BookmarkManagerView,
    sections: BTreeMap<Section, Vec<usize>>,
    searching: bool,
    t: &Theme,
    cx: &mut Context<BookmarkManagerView>,
) -> AnyElement {
    let tree = config::current(cx).layout.tree_bookmark_list;
    let bookmarks = view.bookmarks.clone();
    let mut rows = Vec::new();
    for (section, mut visible) in sections {
        rows.push(Row::Header(section, visible.len()));
        if section == Section::Remote && !view.remote_expanded && !searching {
            continue;
        }
        visible.sort_by_cached_key(|&i| bookmarks[i].name.to_lowercase());
        if tree {
            let names = visible
                .iter()
                .map(|&i| bookmarks[i].name.as_str())
                .collect::<Vec<_>>();
            let toggled = view.toggled(cx).entry(section).or_default();
            for row in jayjay_core::bookmark_tree::rows(&names, toggled, searching) {
                rows.push(match row.bookmark_index {
                    Some(i) => Row::Bookmark(visible[i as usize], Some(row)),
                    None => Row::Group(section, row),
                });
            }
        } else {
            rows.extend(visible.into_iter().map(|i| Row::Bookmark(i, None)));
        }
    }
    let theme = t.clone();
    if view.list.item_count() != rows.len() {
        let top = view.list.logical_scroll_top();
        view.list.reset(rows.len());
        view.list.scroll_to(top);
    }
    list(
        view.list.clone(),
        cx.processor(move |view, ix: usize, _, cx| match &rows[ix] {
            Row::Header(section, count) => section_header(
                *section,
                *count,
                (!searching).then_some(view.remote_expanded),
                &theme,
                cx,
            ),
            Row::Bookmark(i, row) => bookmark_row(&bookmarks[*i], row.as_ref(), &theme, cx),
            Row::Group(section, row) => group_row(*section, row, &theme, cx),
        }),
    )
    .flex_1()
    .min_h_0()
    .w_full()
    .into_any_element()
}

fn section_header(
    section: Section,
    count: usize,
    remote_expanded: Option<bool>,
    t: &Theme,
    cx: &mut Context<BookmarkManagerView>,
) -> AnyElement {
    let label = match section {
        Section::Tracked => jayjay_i18n::repo::tracked(),
        Section::Local => jayjay_i18n::repo::local_only(),
        Section::Remote => jayjay_i18n::repo::remote_only(),
        Section::Deleted => jayjay_i18n::bookmarks::deleted_section(),
    };
    let header = div()
        .flex()
        .items_center()
        .w_full()
        .h(ui_size(30.))
        .px(ui_size(16.))
        .gap(ui_size(6.))
        .text_size(ui_size(12.))
        .bg(rgb(t.row_alt_bg))
        .text_color(rgb(t.fg))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .child(label.clone())
        .child(capsule(count.to_string(), t.border, t.fg_dim, 11.));
    if section == Section::Remote
        && let Some(expanded) = remote_expanded
    {
        let caret = if expanded {
            glyph::CARET_DOWN
        } else {
            glyph::CARET_RIGHT
        };
        return action(
            header
                .id("bookmark-remote")
                .debug_selector(|| "bookmark-remote".to_owned())
                .aria_label(label)
                .aria_expanded(expanded)
                .cursor_pointer(),
            cx,
            |view, cx| {
                view.remote_expanded = !view.remote_expanded;
                cx.notify();
            },
        )
        .child(div().flex_1())
        .child(icons::icon(caret, 12., t.fg_dim))
        .into_any_element();
    }
    header.into_any_element()
}

fn group_row(
    section: Section,
    row: &BookmarkTreeRow,
    t: &Theme,
    cx: &mut Context<BookmarkManagerView>,
) -> AnyElement {
    let path = row.path.clone();
    let id = format!("bookmark-group-{section:?}-{path}");
    let caret = if row.expanded {
        glyph::CARET_DOWN
    } else {
        glyph::CARET_RIGHT
    };

    action(
        div()
            .id(SharedString::from(id.clone()))
            .debug_selector(move || id.clone())
            .aria_label(format!("{} ({})", row.path, row.count))
            .aria_expanded(row.expanded),
        cx,
        move |view, cx| {
            let toggled = view.toggled(cx).entry(section).or_default();
            if !toggled.remove(&path) {
                toggled.insert(path.clone());
            }
            cx.notify();
        },
    )
    .flex()
    .items_center()
    .w_full()
    .cursor_pointer()
    .h(ui_size(34.))
    .pl(row_padding(row.depth))
    .gap(ui_size(6.))
    .border_b_1()
    .border_color(rgb(t.row_border))
    .hover(|s| s.bg(rgb(t.row_alt_bg)))
    .child(icons::icon(caret, 12., t.fg_dim))
    .child(icons::icon(glyph::FOLDER, 15., t.selected_accent))
    .child(
        div()
            .text_size(ui_size(13.))
            .truncate()
            .child(row.name.clone()),
    )
    .child(
        div()
            .text_size(ui_size(12.))
            .text_color(rgb(t.fg_dim))
            .child(row.count.to_string()),
    )
    .into_any_element()
}

fn bookmark_row(
    bookmark: &BookmarkInfo,
    row: Option<&BookmarkTreeRow>,
    t: &Theme,
    cx: &mut Context<BookmarkManagerView>,
) -> AnyElement {
    let remote_suffix = bookmark
        .available_remotes
        .first()
        .filter(|_| !bookmark.has_local_target)
        .map(|remote| format!("@{remote}"))
        .unwrap_or_default();
    let label = row.map_or(&bookmark.name, |row| &row.name);
    let name = format!("{label}{remote_suffix}");
    let row_selector = format!("bookmark-row-{}", bookmark.name);
    let bookmark_for_menu = bookmark.clone();

    div()
        .id(SharedString::from(row_selector.clone()))
        .debug_selector(move || row_selector.clone())
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .gap(ui_size(10.))
        .pr(ui_size(16.))
        .pl(row_padding(row.map_or(0, |r| r.depth)))
        .h(ui_size(56.))
        .border_b_1()
        .border_color(rgb(t.row_border))
        .hover(|s| s.bg(rgb(t.row_alt_bg)))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |view, ev: &MouseDownEvent, _window, cx| {
                view.open_context_menu(ev.position, bookmark_for_menu.clone(), cx);
            }),
        )
        .child(status_icon(bookmark, t))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(ui_size(3.))
                .min_w_0()
                .flex_1()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(ui_size(6.))
                        .child(
                            div()
                                .code_text(13., t)
                                .text_color(rgb(t.fg))
                                .child(SharedString::from(name)),
                        )
                        .children(bookmark.is_conflicted.then(|| {
                            capsule(
                                jayjay_i18n::bookmarks::conflicted(),
                                t.tag_conflict_bg,
                                t.tag_conflict_fg,
                                9.,
                            )
                        })),
                )
                .child(bookmark_meta(bookmark, t)),
        )
        .children((!bookmark.change_id.is_empty()).then(|| change_id(bookmark, t)))
        .into_any_element()
}

fn status_icon(bookmark: &BookmarkInfo, t: &Theme) -> AnyElement {
    let color = if bookmark.is_deleted {
        t.file_removed_color
    } else if bookmark.is_conflicted {
        t.tag_divergent_fg
    } else if !bookmark.has_local_target || bookmark.is_tracking_remote {
        t.selected_accent
    } else {
        t.fg_dim
    };
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .w(ui_size(16.))
        .child(icons::icon(glyph::BOOKMARK, 13., color))
        .into_any_element()
}

fn bookmark_meta(bookmark: &BookmarkInfo, t: &Theme) -> AnyElement {
    let mut meta = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(ui_size(6.))
        .min_w_0();
    if !bookmark.description.trim().is_empty() {
        meta = meta.child(
            div()
                .min_w_0()
                .text_ellipsis()
                .text_size(ui_size(11.))
                .text_color(rgb(t.fg_dim))
                .child(SharedString::from(bookmark.description.clone())),
        );
    }
    for target in &bookmark.remote_targets {
        meta = meta.child(remote_badge(target, t));
    }
    meta.into_any_element()
}

fn remote_badge(target: &RemoteBookmarkTarget, t: &Theme) -> AnyElement {
    let (label, bg, fg) = match target.status {
        RemoteSyncStatus::Deleted => (
            jayjay_i18n::repo::deleted_on(&target.remote),
            t.tag_bg,
            t.tag_fg,
        ),
        RemoteSyncStatus::Synced => (
            format!("{} ✓", target.remote),
            t.tag_bookmark_bg,
            t.tag_bookmark_icon,
        ),
        RemoteSyncStatus::Ahead => (
            jayjay_i18n::bookmarks::ahead_of(&target.remote),
            t.tag_divergent_bg,
            t.tag_divergent_fg,
        ),
        RemoteSyncStatus::Behind => (
            jayjay_i18n::bookmarks::behind(&target.remote),
            t.tag_divergent_bg,
            t.tag_divergent_fg,
        ),
        RemoteSyncStatus::Diverged => (
            jayjay_i18n::bookmarks::diverged_from(&target.remote),
            t.tag_conflict_bg,
            t.tag_conflict_fg,
        ),
    };
    capsule(label, bg, fg, 9.).into_any_element()
}

fn change_id(bookmark: &BookmarkInfo, t: &Theme) -> AnyElement {
    let shown = compact_id(&bookmark.change_id);
    id_cell(
        &shown,
        bookmark.change_id.short_len,
        t.change_id_prefix,
        FONT_ID,
        t,
    )
    .into_any_element()
}
