use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, SharedString, Styled, div,
    px, rgb,
};
use jayjay_core::{BookmarkInfo, ChangeInfo, DiffStats};

use super::cells::{bookmark_chip, diff_stats, person, tag_chip};
use crate::app::fonts::CodeText as _;
use crate::app::theme::{FONT_ID, Theme, ui_size};
use crate::diff::DETAIL_INSET;
use crate::repo::RepoWindow;
use crate::repo::window::dag_row::{format_when, id_cell};
use crate::repo::window::ref_chips::copy_feedback_button;

pub(super) fn grid(
    change: &ChangeInfo,
    stats: Option<&DiffStats>,
    recently_copied: Option<&SharedString>,
    bookmarks: &[BookmarkInfo],
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let mut col = div()
        .debug_selector(|| "detail-metadata-grid".to_owned())
        .px(px(t.scaled_font_size(DETAIL_INSET)))
        .flex()
        .flex_col()
        .gap(ui_size(5.))
        .child(grid_row(
            &jayjay_i18n::repo::author_colon(),
            person(&change.author, "detail-author", t),
            GridAlign::Center,
            t,
        ))
        .when(!change.co_authors.is_empty(), |col| {
            col.child(grid_row(
                &jayjay_i18n::repo::co_authors_colon(),
                div()
                    .flex()
                    .flex_col()
                    .gap(ui_size(5.))
                    .children(
                        change
                            .co_authors
                            .iter()
                            .enumerate()
                            .map(|(index, co_author)| {
                                person(co_author, ("detail-co-author", index), t)
                            }),
                    )
                    .into_any_element(),
                GridAlign::Center,
                t,
            ))
        })
        .child(grid_row(
            &jayjay_i18n::repo::date_colon(),
            div()
                .text_size(ui_size(FONT_ID))
                .text_color(rgb(t.fg))
                .child(SharedString::from(format_when(
                    change.author.timestamp_millis,
                )))
                .into_any_element(),
            GridAlign::Baseline,
            t,
        ))
        .child(id_row(
            &jayjay_i18n::repo::change_colon(),
            "change-id",
            &change.change_id,
            t.change_id_prefix,
            recently_copied,
            t,
            cx,
        ))
        .child(id_row(
            &jayjay_i18n::repo::commit_colon(),
            "commit-id",
            &change.commit_id,
            t.commit_id_prefix,
            recently_copied,
            t,
            cx,
        ));

    if !change.parents.is_empty() {
        let parents = change
            .parents
            .iter()
            .map(|p| p.chars().take(12).collect::<String>())
            .collect::<Vec<_>>()
            .join(", ");
        col = col.child(grid_row(
            &jayjay_i18n::repo::parents_colon(),
            div()
                .min_w_0()
                .truncate()
                .code_text(FONT_ID, t)
                .text_color(rgb(t.fg_dim))
                .child(SharedString::from(parents))
                .into_any_element(),
            GridAlign::Baseline,
            t,
        ));
    }

    col = bookmark_metadata(change, recently_copied, bookmarks, t, cx, col);

    if !change.tags.is_empty() {
        let mut value = div().flex().flex_row().items_center().gap(ui_size(6.));
        for name in &change.tags {
            value = value.child(tag_chip(name, t));
        }
        col = col.child(grid_row(
            &jayjay_i18n::repo::tags_colon(),
            value.into_any_element(),
            GridAlign::Center,
            t,
        ));
    }

    if let Some(stats) = stats.and_then(|stats| diff_stats(stats, true, t)) {
        col = col.child(grid_row(
            &jayjay_i18n::repo::changes_colon(),
            stats,
            GridAlign::Baseline,
            t,
        ));
    }

    col.into_any_element()
}

fn bookmark_metadata(
    change: &ChangeInfo,
    recently_copied: Option<&SharedString>,
    bookmarks: &[BookmarkInfo],
    t: &Theme,
    cx: &mut Context<RepoWindow>,
    mut col: gpui::Div,
) -> gpui::Div {
    if !change.bookmarks.is_empty() {
        let mut value = div().flex().flex_row().items_center().gap(ui_size(6.));
        for name in &change.bookmarks {
            value = value.child(bookmark_chip(
                name,
                BookmarkInfo::is_conflicted_name(bookmarks, name),
                true,
                recently_copied,
                t,
                cx,
            ));
        }
        col = col.child(grid_row(
            &jayjay_i18n::repo::bookmarks_colon(),
            value.into_any_element(),
            GridAlign::Center,
            t,
        ));
    }
    col
}

#[derive(Clone, Copy)]
enum GridAlign {
    Baseline,
    Center,
}

fn grid_row(label: &str, value: AnyElement, align: GridAlign, t: &Theme) -> AnyElement {
    let row = div()
        .flex()
        .flex_row()
        .gap(ui_size(8.))
        .child(label_cell(label, t))
        .child(value);
    match align {
        GridAlign::Baseline => row.items_baseline(),
        GridAlign::Center => row.items_center(),
    }
    .into_any_element()
}

fn label_cell(label: &str, t: &Theme) -> AnyElement {
    div()
        .flex_none()
        .flex()
        .justify_end()
        .w(px(t.scaled_font_size(FONT_ID) * 6.5))
        .child(
            div()
                .text_size(ui_size(FONT_ID))
                .text_color(rgb(t.fg_dim))
                .child(SharedString::from(label.to_owned())),
        )
        .into_any_element()
}

fn id_row(
    label: &str,
    copy_id: &'static str,
    id: &jayjay_core::ShortId,
    prefix_color: u32,
    recently_copied: Option<&SharedString>,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let copy_id = SharedString::new_static(copy_id);
    let value = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(ui_size(6.))
        .child(id_cell(&id.id, id.short_len, prefix_color, FONT_ID, t))
        .child(copy_feedback_button(
            copy_id.clone(),
            id.id.clone(),
            recently_copied == Some(&copy_id),
            t.fg_faint,
            t,
            cx,
        ));
    grid_row(label, value.into_any_element(), GridAlign::Baseline, t)
}
