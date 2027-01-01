use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, ElementId, InteractiveElement, IntoElement,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, div, px, rgb, svg,
};
use jayjay_core::{BookmarkInfo, CommitAuthor, DetailsCell, ShortId};

use super::super::DetailHeaderState;
use super::super::metadata::cells::{bookmark_chip, diff_stats, diff_stats_width};
use super::line_height;
use crate::app::fonts::{self, CodeText as _};
use crate::app::theme::{FONT_ID, Theme, ui_size};
use crate::repo::RepoWindow;
use crate::repo::window::context_menu::{ContextAction, ContextMenuItem};
use crate::repo::window::dag_row::{change_date, id_cell};
use crate::repo::window::ref_chips::copy_feedback_button;
use crate::ui::icons::{self, glyph, icon};
use crate::ui::primitives::{HelpTag, capsule};

const ICON_SIZE: f32 = 14.;
const ICON_GAP: f32 = 7.;
const SUMMARY_GAP: f32 = 12.;
const COPY_BUTTON: f32 = 18.;

/// One value with its icon; its `size` decides how many columns fit.
pub(super) struct Cell {
    pub content: AnyElement,
    pub size: DetailsCell,
}

impl Cell {
    fn new(content: impl IntoElement, width: f32) -> Self {
        Self {
            content: content.into_any_element(),
            size: DetailsCell {
                width,
                starts_line: false,
                can_shorten: false,
            },
        }
    }

    fn person(content: impl IntoElement, width: f32) -> Self {
        let mut cell = Self::new(content, width);
        cell.size.can_shorten = true;
        cell
    }

    fn starting_line(content: impl IntoElement, width: f32) -> Self {
        let mut cell = Self::new(content, width);
        cell.size.starts_line = true;
        cell
    }
}

/// The change's details in reading order.
pub(super) fn cells(
    state: &DetailHeaderState<'_>,
    in_card: bool,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> Vec<Cell> {
    let mut cells = people(state, t, cx);
    cells.push(date(state, in_card, t, cx));
    cells.extend(identifiers(state, t, cx));
    cells.extend(parents(state, t, cx));
    cells.extend(bookmarks(state, t, cx));
    cells.extend(tags(state, t, cx));
    cells
}

fn people(state: &DetailHeaderState<'_>, t: &Theme, cx: &mut Context<RepoWindow>) -> Vec<Cell> {
    let change = state.change;
    let mut cells = vec![Cell::person(
        person(&change.author, "detail-author", t),
        person_width(&change.author, t, cx),
    )];
    if let Some((first, others)) = change.co_authors.split_first() {
        let width = person_width(first, t, cx) + more_width(others.len(), t, cx);
        let others = others.iter().map(CommitAuthor::identity).collect();
        cells.push(Cell::person(
            person(first, "detail-co-author", t).children(more_values("co-authors", others, t, cx)),
            width,
        ));
    }
    cells
}

fn date(state: &DetailHeaderState<'_>, in_card: bool, t: &Theme, cx: &App) -> Cell {
    let date = change_date(state.change);
    let stats_width = state
        .stats
        .map_or(0., |stats| diff_stats_width(stats, t, cx));
    let date_width = icon_width(t)
        + text_width(&date, FONT_ID, t, cx)
        + if stats_width > 0. {
            t.scaled_font_size(SUMMARY_GAP) + stats_width
        } else {
            0.
        };
    let date = row(svg_icon(icons::CLOCK_SVG, t), t).child(
        div()
            .debug_selector(|| "detail-date".to_owned())
            .flex_none()
            .text_size(ui_size(FONT_ID))
            .text_color(rgb(t.fg_dim))
            .child(SharedString::from(date)),
    );
    Cell::new(
        div()
            .flex()
            .items_center()
            .gap(ui_size(SUMMARY_GAP))
            .when(in_card, |line| line.justify_between())
            .child(date)
            .children(state.stats.and_then(|stats| diff_stats(stats, t))),
        date_width,
    )
}

fn identifiers(
    state: &DetailHeaderState<'_>,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> [Cell; 2] {
    let DetailHeaderState {
        change,
        recently_copied,
        ..
    } = *state;
    let circle = div()
        .size(ui_size(10.))
        .rounded_full()
        .border_1()
        .border_color(rgb(t.fg_dim));
    let change_id = Cell::starting_line(
        identifier(
            circle,
            "change-id",
            &change.change_id,
            t.change_id_prefix,
            recently_copied,
            t,
            cx,
        ),
        icon_width(t) + code_width(change.change_id.id.len(), t, cx) + copy_width(t),
    );
    let commit_id = Cell::new(
        identifier(
            svg_icon(icons::CHANGE_COMMIT_SVG, t),
            "commit-id",
            &change.commit_id,
            t.commit_id_prefix,
            recently_copied,
            t,
            cx,
        ),
        icon_width(t) + code_width(change.commit_id.id.len(), t, cx) + copy_width(t),
    );
    [change_id, commit_id]
}

fn parents(state: &DetailHeaderState<'_>, t: &Theme, cx: &mut Context<RepoWindow>) -> Option<Cell> {
    let (parent, others) = state.change.parents.split_first()?;
    let short: String = parent.chars().take(8).collect();
    let width = icon_width(t) + code_width(short.len(), t, cx) + more_width(others.len(), t, cx);
    Some(Cell::new(
        row(icon(glyph::ARROW_UP, 12., t.fg_dim), t)
            .child(
                code(short, t.fg_dim, t)
                    .id("detail-parent")
                    .help(parent.clone()),
            )
            .children(more_values("parents", others.to_vec(), t, cx)),
        width,
    ))
}

fn bookmarks(
    state: &DetailHeaderState<'_>,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> Option<Cell> {
    let DetailHeaderState {
        change,
        recently_copied,
        bookmarks,
        ..
    } = *state;
    let is_conflicted = |name: &str| BookmarkInfo::is_conflicted_name(bookmarks, name);
    let names = change.bookmarks_conflicted_first(is_conflicted);
    let (name, others) = names.split_first()?;
    let conflicted = is_conflicted(name);
    let warning_width = if conflicted { FONT_ID + 3. } else { 0. };
    let width = icon_width(t)
        + text_width(name, FONT_ID, t, cx)
        + t.scaled_font_size(12. + warning_width)
        + copy_width(t)
        + more_width(others.len(), t, cx);
    let copy_id = SharedString::from(format!("bookmark:{name}"));
    Some(Cell::new(
        row(icon(glyph::BOOKMARK, 12., t.fg_dim), t)
            .child(
                bookmark_chip(name, conflicted, t)
                    .debug_selector(|| "detail-bookmark".to_owned())
                    .flex_shrink_1()
                    .min_w_0()
                    .truncate(),
            )
            .child(copy_feedback_button(
                copy_id.clone(),
                name.clone(),
                recently_copied == Some(&copy_id),
                t.fg_faint,
                t,
                cx,
            ))
            .children(more_values("bookmarks", others.to_vec(), t, cx)),
        width,
    ))
}

fn tags(state: &DetailHeaderState<'_>, t: &Theme, cx: &mut Context<RepoWindow>) -> Option<Cell> {
    let (name, others) = state.change.tags.split_first()?;
    let width = icon_width(t)
        + text_width(name, FONT_ID, t, cx)
        + t.scaled_font_size(12.)
        + more_width(others.len(), t, cx);
    Some(Cell::new(
        row(icon(glyph::TAG, 12., t.tag_tag_icon), t)
            .child(
                capsule(name.clone(), t.tag_tag_bg, t.tag_tag_fg, FONT_ID)
                    .flex_shrink_1()
                    .min_w_0()
                    .truncate(),
            )
            .children(more_values("tags", others.to_vec(), t, cx)),
        width,
    ))
}

fn icon_width(t: &Theme) -> f32 {
    t.scaled_font_size(ICON_SIZE + ICON_GAP)
}

fn copy_width(t: &Theme) -> f32 {
    t.scaled_font_size(ICON_GAP + COPY_BUTTON)
}

fn text_width(text: &str, size: f32, t: &Theme, cx: &App) -> f32 {
    fonts::ui_text_width(cx, text, px(t.scaled_font_size(size))).into()
}

fn code_width(characters: usize, t: &Theme, cx: &App) -> f32 {
    let advance = fonts::mono_advance(cx, px(t.scaled_code_font_size(FONT_ID)));
    characters as f32 * f32::from(advance)
}

fn more_width(others: usize, t: &Theme, cx: &App) -> f32 {
    if others == 0 {
        return 0.;
    }
    let label = jayjay_i18n::repo::more_values(&others.to_string());
    t.scaled_font_size(ICON_GAP) + text_width(&label, FONT_ID, t, cx)
}

fn person_width(person: &CommitAuthor, t: &Theme, cx: &App) -> f32 {
    let email = if person.name.is_empty() || person.email.is_empty() {
        0.
    } else {
        t.scaled_font_size(ICON_GAP) + text_width(&format!("<{}>", person.email), FONT_ID, t, cx)
    };
    icon_width(t) + text_width(person.display_name(), 12., t, cx) + email
}

fn row(icon: impl IntoElement, t: &Theme) -> Div {
    div()
        .flex()
        .items_center()
        .min_w_0()
        .max_w_full()
        .h(px(line_height(t)))
        .gap(ui_size(ICON_GAP))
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
        .help(person.tooltip())
        .child(
            div()
                .flex_none()
                .text_size(ui_size(12.))
                .text_color(rgb(t.fg))
                .child(SharedString::from(person.display_name().to_owned())),
        )
        .when(!person.name.is_empty() && !person.email.is_empty(), |row| {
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
