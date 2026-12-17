use std::collections::HashSet;

use gpui::{
    AnyElement, AppContext, InteractiveElement, IntoElement, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use jayjay_core::{BookmarkInfo, ChangeInfo, WorkspaceInfo};
use unicode_width::UnicodeWidthStr;

use super::row::{ChipMenus, ChipRightClick};
use super::text::{compact_id, id_cell};
use crate::app::theme::{FONT_ID, FONT_TAG, Theme, ui_size};
use crate::repo::view_model::RefreshMode;
use crate::repo::window::dag_drag::{DagDrag, DagDragGhost};
use crate::repo::window::ref_chips;
use crate::ui::icons::{glyph, icon};
use crate::ui::primitives::{HelpTag, capsule};

const CHIP_GAP: f32 = 5.;
const CHAR_WIDTH_FACTOR: f32 = 0.6;

enum DagChip {
    WorkingCopy { stale: bool },
    Conflict,
    Divergent,
    Bookmark(usize),
    GitTag(usize),
    Workspace { ix: usize, stale: bool },
}

impl DagChip {
    fn label(&self, change: &ChangeInfo) -> String {
        match self {
            DagChip::WorkingCopy { .. } => "@".to_owned(),
            DagChip::Conflict => jayjay_i18n::repo::conflict_badge(),
            DagChip::Divergent => jayjay_i18n::repo::divergent_badge(),
            DagChip::Bookmark(ix) => change.bookmarks[*ix].clone(),
            DagChip::GitTag(ix) => change.tags[*ix].clone(),
            DagChip::Workspace { ix, .. } => format!("{}@", change.workspaces[*ix]),
        }
    }

    fn has_icon(&self) -> bool {
        matches!(
            self,
            DagChip::WorkingCopy { stale: true }
                | DagChip::Workspace { stale: true, .. }
                | DagChip::Bookmark(_)
                | DagChip::GitTag(_)
        )
    }
}

pub(crate) struct ChipState {
    refresh: RefreshMode,
    stale_siblings: HashSet<String>,
}

impl ChipState {
    pub(crate) fn new(refresh: RefreshMode, workspaces: &[WorkspaceInfo]) -> Self {
        let stale_siblings = workspaces
            .iter()
            .filter(|ws| ws.is_stale && !ws.is_current)
            .map(|ws| ws.name.clone())
            .collect();
        Self {
            refresh,
            stale_siblings,
        }
    }
}

fn dag_chips(change: &ChangeInfo, state: &ChipState) -> Vec<DagChip> {
    let mut chips = Vec::new();
    if change.is_working_copy {
        chips.push(DagChip::WorkingCopy {
            stale: state.refresh == RefreshMode::UpdateWorkspace,
        });
    }
    if change.has_conflict {
        chips.push(DagChip::Conflict);
    }
    if change.is_divergent {
        chips.push(DagChip::Divergent);
    }
    chips.extend((0..change.bookmarks.len()).map(DagChip::Bookmark));
    chips.extend((0..change.tags.len()).map(DagChip::GitTag));
    chips.extend(
        change
            .workspaces
            .iter()
            .enumerate()
            .map(|(ix, name)| DagChip::Workspace {
                ix,
                stale: state.stale_siblings.contains(name),
            }),
    );
    chips
}

pub(crate) fn chip_width(label: &str, has_icon: bool, t: &Theme) -> f32 {
    let text = label.width() as f32 * t.scaled_font_size(FONT_TAG) * CHAR_WIDTH_FACTOR;
    text + t.scaled_font_size(12.)
        + if has_icon {
            t.scaled_font_size(FONT_TAG) + t.scaled_font_size(3.)
        } else {
            0.
        }
}

pub(crate) fn visible_chip_count(
    widths: &[f32],
    budget: f32,
    gap: f32,
    overflow_width: impl Fn(usize) -> f32,
) -> usize {
    if widths.is_empty() {
        return 0;
    }
    (1..=widths.len())
        .rev()
        .find(|&k| {
            let shown = widths[..k].iter().sum::<f32>() + gap * (k - 1) as f32;
            let hidden = widths.len() - k;
            let overflow = if hidden > 0 {
                gap + overflow_width(hidden)
            } else {
                0.
            };
            shown + overflow <= budget
        })
        .unwrap_or(1)
}

pub(super) fn tags_row(
    change: &ChangeInfo,
    row_ix: usize,
    t: &Theme,
    bookmarks: &[BookmarkInfo],
    refs_budget: f32,
    state: &ChipState,
    menus: &ChipMenus,
) -> impl IntoElement {
    let short_id = compact_id(&change.change_id);
    let change_id_width =
        short_id.chars().count() as f32 * t.scaled_font_size(FONT_ID) * CHAR_WIDTH_FACTOR;
    let chip_gap = t.scaled_font_size(CHIP_GAP);
    let chips_budget = (refs_budget - change_id_width - chip_gap).max(0.);
    let chips = dag_chips(change, state);
    let widths: Vec<f32> = chips
        .iter()
        .map(|chip| chip_width(&chip.label(change), chip.has_icon(), t))
        .collect();
    let overflow_width = |hidden: usize| chip_width(&format!("+{hidden}"), false, t);
    let visible = visible_chip_count(&widths, chips_budget, chip_gap, overflow_width);
    let hidden = chips.len() - visible;
    let shown_budget = if hidden > 0 {
        (chips_budget - chip_gap - overflow_width(hidden)).max(0.)
    } else {
        chips_budget
    };
    let squeeze_first = visible == 1 && widths[0] > shown_budget;

    let mut row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(chip_gap))
        .child(id_cell(
            &short_id,
            change.change_id.short_len,
            if change.is_immutable {
                t.fg_dim
            } else {
                t.change_id_prefix
            },
            FONT_ID,
            t,
        ));

    for (c_ix, chip) in chips.iter().take(visible).enumerate() {
        let element = chip_element(chip, change, row_ix, t, bookmarks, menus);
        if c_ix == 0 && squeeze_first {
            row = row.child(
                div()
                    .flex_none()
                    .max_w(px(shown_budget))
                    .overflow_hidden()
                    .child(element),
            );
        } else {
            row = row.child(element);
        }
    }
    if hidden > 0 {
        let names = chips[visible..]
            .iter()
            .map(|chip| chip.label(change))
            .collect::<Vec<_>>()
            .join(", ");
        row = row.child(
            capsule(format!("+{hidden}"), t.sidebar_row_alt_bg, t.fg, FONT_TAG)
                .id(("overflow", row_ix))
                .help(names),
        );
    }
    row
}

fn chip_element(
    chip: &DagChip,
    change: &ChangeInfo,
    row_ix: usize,
    t: &Theme,
    bookmarks: &[BookmarkInfo],
    menus: &ChipMenus,
) -> AnyElement {
    match *chip {
        DagChip::WorkingCopy { stale } => working_copy_chip(row_ix, stale, t).into_any_element(),
        DagChip::Conflict => capsule(
            jayjay_i18n::repo::conflict_badge(),
            t.tag_conflict_bg,
            t.tag_conflict_fg,
            FONT_TAG,
        )
        .into_any_element(),
        DagChip::Divergent => capsule(
            jayjay_i18n::repo::divergent_badge(),
            t.tag_divergent_bg,
            t.tag_divergent_fg,
            FONT_TAG,
        )
        .into_any_element(),
        DagChip::Bookmark(ix) => {
            let name = change.bookmarks[ix].clone();
            bookmark_chip(
                row_ix,
                ix,
                name.clone(),
                BookmarkInfo::is_conflicted_name(bookmarks, &name),
                t,
                menus.bookmark.clone(),
            )
            .into_any_element()
        }
        DagChip::GitTag(ix) => {
            tag_chip(row_ix, ix, change.tags[ix].clone(), t, menus.tag.clone()).into_any_element()
        }
        DagChip::Workspace { ix, stale } => workspace_chip(
            row_ix,
            ix,
            change.workspaces[ix].clone(),
            stale,
            t,
            menus.workspace.clone(),
        )
        .into_any_element(),
    }
}

fn bookmark_chip(
    row_ix: usize,
    b_ix: usize,
    name: String,
    conflicted: bool,
    t: &Theme,
    on_right_click: ChipRightClick,
) -> impl IntoElement {
    let drag_name = name.clone();
    let debug_name = name.clone();
    ref_chips::bookmark_chip(name.clone().into(), conflicted, true, FONT_TAG, t)
        .id(("bm", row_ix * 16 + b_ix))
        .debug_selector(move || format!("dag-bookmark-{debug_name}"))
        .cursor_move()
        .on_drag(
            DagDrag::Bookmark {
                name: drag_name.clone(),
                conflicted,
            },
            move |drag: &DagDrag, _offset, _w, cx| cx.new(|_| DagDragGhost::new(drag.clone())),
        )
        .on_mouse_down(MouseButton::Right, move |ev, w, cx| {
            cx.stop_propagation();
            on_right_click(&name, ev, w, cx);
        })
}

fn workspace_chip_row(chip: impl IntoElement) -> gpui::Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(ui_size(3.))
        .child(chip)
}

fn working_copy_chip(row_ix: usize, stale: bool, t: &Theme) -> impl IntoElement {
    let chip = div()
        .id(("wc", row_ix))
        .debug_selector(|| "dag-working-copy".to_owned())
        .cursor_move()
        .on_drag(
            DagDrag::WorkingCopy,
            move |drag: &DagDrag, _offset, _w, cx| cx.new(|_| DagDragGhost::new(drag.clone())),
        )
        .child(capsule("@", t.tag_wc_bg, t.tag_wc_fg, FONT_TAG));
    let row = workspace_chip_row(chip);
    if !stale {
        return row;
    }
    row.child(
        icon(glyph::WARNING, FONT_TAG + 2., t.warning_fg)
            .id(("stale", row_ix))
            .debug_selector(|| "dag-stale-working-copy".to_owned())
            .help(jayjay_i18n::repo::working_copy_is_stale_another_workspace()),
    )
}

fn workspace_chip(
    row_ix: usize,
    w_ix: usize,
    name: String,
    stale: bool,
    t: &Theme,
    on_right_click: ChipRightClick,
) -> impl IntoElement {
    let debug_name = name.clone();
    let stale_name = stale.then(|| name.clone());
    let chip = div()
        .id(("ws", row_ix * 16 + w_ix))
        .debug_selector(move || format!("dag-workspace-{debug_name}"))
        .child(capsule(
            format!("{name}@"),
            t.tag_wc_bg,
            t.tag_wc_fg,
            FONT_TAG,
        ))
        .on_mouse_down(MouseButton::Right, move |ev, w, cx| {
            cx.stop_propagation();
            on_right_click(&name, ev, w, cx);
        });
    let row = workspace_chip_row(chip);
    let Some(stale_name) = stale_name else {
        return row;
    };
    let help = jayjay_i18n::repo::workspace_is_stale(&format!("{stale_name}@"));
    row.child(
        icon(glyph::WARNING, FONT_TAG + 2., t.warning_fg)
            .id(("ws-stale", row_ix * 16 + w_ix))
            .debug_selector(move || format!("dag-stale-workspace-{stale_name}"))
            .help(help),
    )
}

fn tag_chip(
    row_ix: usize,
    t_ix: usize,
    name: String,
    t: &Theme,
    on_right_click: ChipRightClick,
) -> impl IntoElement {
    let debug_name = name.clone();
    ref_chips::tag_chip(name.clone().into(), FONT_TAG, t)
        .id(("tag", row_ix * 16 + t_ix))
        .debug_selector(move || format!("dag-tag-{debug_name}"))
        .on_mouse_down(MouseButton::Right, move |ev, w, cx| {
            cx.stop_propagation();
            on_right_click(&name, ev, w, cx);
        })
}

#[cfg(test)]
mod tests {
    use super::visible_chip_count;

    #[test]
    fn visible_chips_fill_the_budget_then_collapse_to_one_overflow_chip() {
        let widths = [20., 20., 20., 20., 20.];
        let overflow = |hidden: usize| 10. + hidden as f32;
        assert_eq!(visible_chip_count(&widths, 120., 5., overflow), 5);
        assert_eq!(visible_chip_count(&widths, 119., 5., overflow), 4);
        assert_eq!(visible_chip_count(&widths, 80., 5., overflow), 2);
        assert_eq!(visible_chip_count(&widths, 10., 5., overflow), 1);
        assert_eq!(visible_chip_count(&[], 10., 5., overflow), 0);
    }
}
