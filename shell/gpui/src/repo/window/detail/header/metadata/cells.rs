use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Div, InteractiveElement, IntoElement, ParentElement, SharedString, Styled,
    div, px, rgb,
};
use jayjay_core::{ChangeInfo, CommitAuthor, DiffStats};

use crate::app::fonts::{self, CodeText as _};
use crate::app::theme::{FONT_ID, Theme, ui_size};
use crate::repo::window::ref_chips;
use crate::ui::primitives::HelpTag;
use crate::ui::primitives::dot_separator;

const BYLINE_AVATARS: usize = 3;
const AVATAR_SIZE: f32 = 14.;
const AVATAR_OVERLAP: f32 = 4.;

pub(super) fn byline_avatars_width(change: &ChangeInfo, t: &Theme) -> f32 {
    let count = (1 + change.co_authors.len()).min(BYLINE_AVATARS) as f32;
    t.scaled_font_size(count * (AVATAR_SIZE + 2.) - (count - 1.) * AVATAR_OVERLAP)
}

pub(super) fn byline_authors(change: &ChangeInfo, t: &Theme) -> AnyElement {
    let people: Vec<&CommitAuthor> = std::iter::once(&change.author)
        .chain(&change.co_authors)
        .collect();
    let avatars = people
        .iter()
        .take(BYLINE_AVATARS)
        .enumerate()
        .map(|(index, person)| {
            div()
                .flex_none()
                .rounded_full()
                .border_1()
                .border_color(rgb(t.detail_bg))
                .when(index > 0, |avatar| avatar.ml(ui_size(-AVATAR_OVERLAP)))
                .child(crate::ui::avatar::element(person, AVATAR_SIZE))
        });
    div()
        .id("detail-author")
        .flex()
        .flex_row()
        .flex_none()
        .items_center()
        .gap(ui_size(5.))
        .child(
            div()
                .flex()
                .flex_row()
                .flex_none()
                // Overlapping children do not contribute a reliable intrinsic width to the credit row.
                .w(px(byline_avatars_width(change, t)))
                .children(avatars),
        )
        .child(
            div()
                .flex_none()
                .text_size(ui_size(FONT_ID))
                .text_color(rgb(t.fg))
                .child(SharedString::from(change.credit_line())),
        )
        .help(
            people
                .into_iter()
                .map(CommitAuthor::tooltip)
                .collect::<Vec<_>>()
                .join("\n"),
        )
        .into_any_element()
}

pub(super) fn separator(t: &Theme) -> AnyElement {
    dot_separator(t)
        .text_size(ui_size(FONT_ID))
        .into_any_element()
}

pub(crate) fn diff_stats(stats: &DiffStats, t: &Theme) -> Option<AnyElement> {
    let counts = [
        ("+", stats.insertions, t.added_fg),
        ("-", stats.deletions, t.removed_fg),
    ];
    if counts.iter().all(|(_, count, _)| *count == 0) {
        return None;
    }
    let counts =
        counts
            .into_iter()
            .filter(|(_, count, _)| *count > 0)
            .map(|(sign, count, color)| {
                div()
                    .code_text(FONT_ID, t)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(rgb(color))
                    .child(SharedString::from(format!("{sign}{count}")))
            });
    Some(
        div()
            .flex()
            .flex_row()
            .flex_none()
            .items_baseline()
            .gap(ui_size(4.))
            .children(counts)
            .into_any_element(),
    )
}

pub(crate) fn diff_stats_width(stats: &DiffStats, t: &Theme, cx: &App) -> f32 {
    let character = f32::from(fonts::mono_advance(
        cx,
        px(t.scaled_code_font_size(FONT_ID)),
    ));
    let number = |n: u32| {
        if n == 0 {
            0.
        } else {
            (2 + n.ilog10()) as f32 * character
        }
    };
    let gap = if stats.insertions > 0 && stats.deletions > 0 {
        t.scaled_font_size(4.)
    } else {
        0.
    };
    number(stats.insertions) + gap + number(stats.deletions)
}

pub(crate) fn bookmark_chip(name: &str, conflicted: bool, t: &Theme) -> Div {
    ref_chips::bookmark_chip(name.to_owned().into(), conflicted, false, FONT_ID, t)
}

pub(super) fn tag_chip(name: &str, t: &Theme) -> Div {
    ref_chips::tag_chip(name.to_owned().into(), FONT_ID, t)
}
