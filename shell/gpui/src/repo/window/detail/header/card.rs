use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, ClickEvent, Context, Div, ElementId, InteractiveElement, IntoElement,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, div, px, rgb, svg,
};
use jayjay_core::{BookmarkInfo, ChangeInfo, CommitAuthor, ShortId};

use super::DetailHeaderState;
use super::metadata::cells::{diff_stats, identity};
use crate::app::fonts::CodeText as _;
use crate::app::theme::{FONT_ID, Theme, ui_size};
use crate::repo::RepoWindow;
use crate::repo::window::context_menu::{ContextAction, ContextMenuItem};
use crate::repo::window::dag_row::{change_date, id_cell};
use crate::repo::window::ref_chips::copy_feedback_button;
use crate::ui::icons::{self, glyph, icon};
use crate::ui::primitives::HelpTag;

const WIDTH: f32 = 340.;
const PADDING_X: f32 = 14.;
const PADDING_Y: f32 = 8.;
const LINE_HEIGHT: f32 = 20.;
const LINE_GAP: f32 = 2.;
const ICON_SIZE: f32 = 14.;

pub(in crate::repo::window::detail) fn width(t: &Theme) -> f32 {
    WIDTH * t.details_scale()
}

/// The height of the card, whose lines never wrap.
pub(in crate::repo::window::detail) fn height(change: &ChangeInfo, t: &Theme) -> f32 {
    let optional = [&change.parents, &change.bookmarks, &change.tags];
    let lines = 4
        + usize::from(!change.co_authors.is_empty())
        + optional.iter().filter(|values| !values.is_empty()).count();
    lines as f32 * line_height(t)
        + (lines - 1) as f32 * t.scaled_font_size(LINE_GAP)
        + 2. * t.scaled_font_size(PADDING_Y)
        + 2.
}

fn line_height(t: &Theme) -> f32 {
    LINE_HEIGHT * t.details_scale()
}

/// The expanded header's details: a card with a line each beside the description, plain wrapping rows below it.
pub(super) fn details(
    state: &DetailHeaderState<'_>,
    beside_text: bool,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let change = state.change;
    let mut people = vec![person(&change.author, "detail-author", t)];
    if let Some((first, others)) = change.co_authors.split_first() {
        let others = others.iter().map(identity).collect();
        people.push(person(first, "detail-co-author", t).children(more_values(
            "co-authors",
            others,
            t,
            cx,
        )));
    }
    let date = row(svg_icon(icons::CLOCK_SVG, t), t).child(
        div()
            .flex_none()
            .text_size(ui_size(FONT_ID))
            .text_color(rgb(t.fg_dim))
            .child(SharedString::from(change_date(change))),
    );
    let stats = state.stats.and_then(|stats| diff_stats(stats, t));
    let references = references(state, t, cx);

    let details = div()
        .debug_selector(|| "detail-card".to_owned())
        .flex()
        .flex_col()
        .flex_none()
        .gap(ui_size(LINE_GAP));
    if beside_text {
        details
            .w(px(width(t)))
            .px(ui_size(PADDING_X))
            .py(ui_size(PADDING_Y))
            .rounded(ui_size(14.))
            .border_1()
            .border_color(rgb(t.border))
            .bg(rgb(t.row_alt_bg))
            .children(people)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(ui_size(8.))
                    .child(date)
                    .children(stats),
            )
            .children(references)
            .into_any_element()
    } else {
        let line = || {
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(ui_size(18.))
                .gap_y(ui_size(LINE_GAP))
        };
        details
            .child(line().children(people).child(date).children(stats))
            .child(line().children(references))
            .into_any_element()
    }
}

fn references(state: &DetailHeaderState<'_>, t: &Theme, cx: &mut Context<RepoWindow>) -> Vec<Div> {
    let DetailHeaderState {
        change,
        recently_copied,
        bookmarks,
        ..
    } = *state;
    let circle = div()
        .size(ui_size(10.))
        .rounded_full()
        .border_1()
        .border_color(rgb(t.fg_dim));
    let mut references = vec![
        identifier(
            circle,
            "change-id",
            &change.change_id,
            t.change_id_prefix,
            recently_copied,
            t,
            cx,
        ),
        identifier(
            svg_icon(icons::CHANGE_COMMIT_SVG, t),
            "commit-id",
            &change.commit_id,
            t.commit_id_prefix,
            recently_copied,
            t,
            cx,
        ),
    ];
    if let Some((parent, others)) = change.parents.split_first() {
        references.push(
            row(icon(glyph::ARROW_UP, 12., t.fg_dim), t)
                .child(
                    code(parent.chars().take(8).collect(), t.fg_dim, t)
                        .id("detail-parent")
                        .help(parent.clone()),
                )
                .children(more_values("parents", others.to_vec(), t, cx)),
        );
    }
    // A conflicted bookmark leads so the cap never hides it.
    let (conflicted, settled): (Vec<String>, Vec<String>) = change
        .bookmarks
        .iter()
        .cloned()
        .partition(|name| BookmarkInfo::is_conflicted_name(bookmarks, name));
    let has_conflict = !conflicted.is_empty();
    if let Some((name, others)) = [conflicted, settled].concat().split_first() {
        let (glyph, color) = if has_conflict {
            (glyph::WARNING, t.tag_divergent_fg)
        } else {
            (glyph::BOOKMARK, t.fg_dim)
        };
        let copy_id = SharedString::from(format!("bookmark:{name}"));
        references.push(
            row(icon(glyph, 12., color), t)
                .child(code(name.clone(), t.fg, t).truncate())
                .child(copy_feedback_button(
                    copy_id.clone(),
                    name.clone(),
                    recently_copied == Some(&copy_id),
                    t.fg_faint,
                    t,
                    cx,
                ))
                .children(more_values("bookmarks", others.to_vec(), t, cx)),
        );
    }
    if let Some((name, others)) = change.tags.split_first() {
        references.push(
            row(icon(glyph::TAG, 12., t.fg_dim), t)
                .child(code(name.clone(), t.fg, t).truncate())
                .children(more_values("tags", others.to_vec(), t, cx)),
        );
    }
    references
}

fn row(icon: impl IntoElement, t: &Theme) -> Div {
    div()
        .flex()
        .items_center()
        .min_w_0()
        .max_w_full()
        .h(px(line_height(t)))
        .gap(ui_size(7.))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .w(ui_size(ICON_SIZE))
                .child(icon),
        )
}

fn svg_icon(path: &'static str, t: &Theme) -> impl IntoElement {
    svg()
        .path(path)
        .size(ui_size(12.))
        .text_color(rgb(t.fg_dim))
}

fn code(text: String, color: u32, t: &Theme) -> Div {
    div()
        .min_w_0()
        .code_text(FONT_ID, t)
        .text_color(rgb(color))
        .child(SharedString::from(text))
}

fn person(person: &CommitAuthor, id: impl Into<ElementId>, t: &Theme) -> gpui::Stateful<Div> {
    row(crate::ui::avatar::element(person, ICON_SIZE), t)
        .id(id)
        .help(identity(person))
        .child(
            div()
                .flex_none()
                .text_size(ui_size(12.))
                .text_color(rgb(t.fg))
                .child(SharedString::from(person.display_name().to_owned())),
        )
        .when(!person.email.is_empty(), |row| {
            row.child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(ui_size(FONT_ID))
                    .text_color(rgb(t.fg_dim))
                    .child(SharedString::from(format!("<{}>", person.email))),
            )
        })
}

fn identifier(
    icon: impl IntoElement,
    copy_id: &'static str,
    id: &ShortId,
    prefix_color: u32,
    recently_copied: Option<&SharedString>,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> Div {
    let copy_id = SharedString::new_static(copy_id);
    row(icon, t)
        .child(
            div()
                .debug_selector(|| format!("detail-full-{copy_id}"))
                .child(id_cell(&id.id, id.short_len, prefix_color, FONT_ID, t)),
        )
        .child(copy_feedback_button(
            copy_id.clone(),
            id.id.clone(),
            recently_copied == Some(&copy_id),
            t.fg_faint,
            t,
            cx,
        ))
}

/// The values a line has no room for; choosing one copies it.
fn more_values(
    id: &'static str,
    values: Vec<String>,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> Option<AnyElement> {
    if values.is_empty() {
        return None;
    }
    let help = values.join("\n");
    Some(
        div()
            .id(SharedString::from(format!("detail-more-{id}")))
            .debug_selector(|| format!("detail-more-{id}"))
            .flex_none()
            .text_size(ui_size(FONT_ID))
            .text_color(rgb(t.fg_dim))
            .cursor_pointer()
            .hover(|s| s.text_color(rgb(t.fg)))
            .child(jayjay_i18n::repo::more_values(&values.len().to_string()))
            .help(help)
            .on_click(cx.listener(move |view, event: &ClickEvent, _, cx| {
                let items = values
                    .iter()
                    .map(|value| {
                        ContextMenuItem::new(
                            value.clone(),
                            glyph::COPY,
                            ContextAction::CopyText(value.clone().into()),
                        )
                    })
                    .collect();
                view.open_context_menu(event.position(), items, cx);
            }))
            .into_any_element(),
    )
}
