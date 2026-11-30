use std::collections::HashSet;

use gpui::{
    AnyElement, App, AppContext, ClickEvent, Div, InteractiveElement, IntoElement, ParentElement,
    Rgba, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, px, rgb, rgba,
};
use jayjay_core::DiffHunk;
use jayjay_core::theme::mix;
use jayjay_review::ReviewFileRollup;

use super::view::FileDragSource;
use crate::app::fonts::CodeText as _;
use crate::app::theme::{Theme, ui_size, with_alpha};
use crate::diff::file_status;
use crate::repo::window::dag_drag::{DagDrag, DagDragGhost};
use crate::ui::icons::{self, glyph};
use crate::ui::primitives::{CheckSquareState, HelpTag, check_square};

#[derive(Clone, Copy)]
pub(super) struct FileRowState<'a> {
    pub(super) hunk: &'a DiffHunk,
    pub(super) is_selected: bool,
    pub(super) pane_active: bool,
    pub(super) review_rollup: ReviewFileRollup,
    pub(super) agent_marked: bool,
    pub(super) show_review: bool,
    pub(super) has_conflict: bool,
    pub(super) note_count: usize,
    pub(super) ix: usize,
    pub(super) theme: &'a Theme,
}

pub(super) struct FileRowHandlers<F, FR, FRev> {
    pub(super) menu_anchor: Option<crate::repo::window::PanelBoundsSlot>,
    pub(super) drag: Option<DagDrag>,
    pub(super) on_click: F,
    pub(super) on_right_click: FR,
    pub(super) on_review_click: FRev,
}

pub(super) fn file_row_drag(
    drag_source: Option<&FileDragSource>,
    hunk: &DiffHunk,
    multi_selected: &HashSet<usize>,
    hunk_ix: usize,
) -> Option<DagDrag> {
    let source = drag_source?;
    if multi_selected.len() > 1 && multi_selected.contains(&hunk_ix) {
        return source.selection_drag.clone();
    }
    DagDrag::for_files(
        source.source_commit_id.clone(),
        source.source_rev.clone(),
        &[hunk],
    )
}

pub(super) fn attach_file_drag(row: Stateful<Div>, drag: Option<DagDrag>) -> Stateful<Div> {
    match drag {
        Some(drag) => row.on_drag(drag, |drag: &DagDrag, _offset, _window, cx| {
            cx.new(|_| DagDragGhost::new(drag.clone()))
        }),
        None => row,
    }
}

pub(super) fn row_bg(is_selected: bool, pane_active: bool, t: &Theme) -> Rgba {
    if is_selected {
        t.selection_bg(pane_active)
    } else {
        rgb(t.detail_bg)
    }
}

pub(super) fn file_name_opacity(show_review: bool, rollup: ReviewFileRollup) -> f32 {
    if show_review && rollup == ReviewFileRollup::Reviewed {
        0.5
    } else {
        1.0
    }
}

pub(super) fn review_checkbox<FRev>(
    id: (&'static str, usize),
    rollup: ReviewFileRollup,
    agent_marked: bool,
    t: &Theme,
    on_click: FRev,
) -> AnyElement
where
    FRev: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    let selector = format!("{}-{}", id.0, id.1);
    let (state, accent, label) = match rollup {
        ReviewFileRollup::Unreviewed => (
            CheckSquareState::Off,
            t.fg_faint,
            jayjay_i18n::repo::unreviewed(),
        ),
        ReviewFileRollup::Partial => (
            CheckSquareState::Dash,
            t.fg_dim,
            jayjay_i18n::repo::partially_reviewed(),
        ),
        ReviewFileRollup::Reviewed => (
            CheckSquareState::On,
            t.file_added_color,
            jayjay_i18n::repo::reviewed(),
        ),
        ReviewFileRollup::ChangedSinceReview => (
            CheckSquareState::Dot,
            mix(t.detail_bg, t.warning_fg, 0.75),
            jayjay_i18n::repo::changed_since_review(),
        ),
    };
    let label = if agent_marked {
        jayjay_i18n::diff::includes_agent_marks(&label)
    } else {
        label.to_owned()
    };
    check_square(id, state, accent, t)
        .debug_selector(move || selector.clone())
        .help(label)
        .on_click(move |ev, w, cx| {
            cx.stop_propagation();
            on_click(ev, w, cx);
        })
        .into_any_element()
}

pub(super) fn file_text_content(
    name: impl Into<SharedString>,
    hunk: &DiffHunk,
    path_chars: usize,
    name_opacity: f32,
    agent_badge: Option<AnyElement>,
    t: &Theme,
) -> Div {
    let path_line = hunk.path_detail().map(|detail| {
        let selector = format!("file-detail-{}={detail}", hunk.path);
        div()
            .debug_selector(move || selector.clone())
            .code_text(10., t)
            .line_height(px(t.scaled_code_font_size(PATH_LINE_HEIGHT)))
            .text_color(rgb(t.fg_dim))
            .truncate()
            .child(SharedString::from(elided_path_detail(
                hunk, &detail, path_chars,
            )))
    });
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .flex_1()
        .min_w_0()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(ui_size(6.))
                .line_height(px(t.scaled_font_size(16.)))
                .child(
                    div()
                        .text_size(ui_size(12.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(rgb(t.fg))
                        .opacity(name_opacity)
                        .truncate()
                        .child(name.into()),
                )
                .children(agent_badge),
        )
        .children(path_line)
}

/// A move elides each side on its own, so the arrow and the destination never fall into the elided middle.
fn elided_path_detail(hunk: &DiffHunk, detail: &str, path_chars: usize) -> String {
    match hunk.moved_from() {
        Some(old) => {
            let side = path_chars.saturating_sub(3) / 2;
            format!(
                "{} → {}",
                super::flat::middle_elide(old, side),
                super::flat::middle_elide(&hunk.path, side)
            )
        }
        None => super::flat::middle_elide(detail, path_chars),
    }
}

fn file_text_block_height(t: &Theme) -> f32 {
    t.scaled_font_size(16.) + 2. + t.scaled_font_size(13.)
}

const PATH_LINE_HEIGHT: f32 = 13.;

/// The path line is code text, so its share of the row follows the code size.
pub(crate) fn file_row_height(t: &Theme) -> f32 {
    t.scaled_font_size(46. - PATH_LINE_HEIGHT) + t.scaled_code_font_size(PATH_LINE_HEIGHT)
}

pub(super) fn file_text_limits(width: f32, t: &Theme) -> (usize, usize) {
    (
        ((width / t.scaled_font_size(7.2)) as usize).max(8),
        ((width / t.scaled_font_size(6.)) as usize).max(10),
    )
}

pub(super) const FILE_TEXT_INSET: f32 = 14.;

pub(super) fn row_separator(inset: f32, t: &Theme) -> AnyElement {
    div()
        .absolute()
        .bottom_0()
        .left(px(t.scaled_font_size(inset)))
        .right_0()
        .h(px(1.))
        .bg(rgb(t.row_border))
        .into_any_element()
}

fn status_indicator(hunk: &DiffHunk, has_conflict: bool, t: &Theme) -> Stateful<Div> {
    let block = div()
        .id(SharedString::from(format!("file-status-{}", hunk.path)))
        .flex_none();
    let block = if hunk.path_detail().is_some() {
        block.h(px(file_text_block_height(t)))
    } else {
        block
    };
    let block = if has_conflict {
        block.child(icons::icon(glyph::WARNING, 11., t.file_removed_color))
    } else {
        block.child(file_status::badge(hunk.hunk_type, 18., t))
    };
    block.help(if has_conflict {
        jayjay_i18n::diff::conflicted()
    } else {
        file_status::label(hunk.hunk_type)
    })
}

/// The status badge leads whether or not review marks show, so the name never shifts; the review mark trails.
pub(super) fn finish_file_row(
    row: impl ParentElement + IntoElement,
    state: &FileRowState,
    content: impl IntoElement,
    review_mark: Option<AnyElement>,
) -> AnyElement {
    let t = state.theme;
    let mut row = row
        .child(status_indicator(state.hunk, state.has_conflict, t))
        .child(super::file_name_container(content));
    if state.note_count > 0 {
        row = row.child(note_badge(state.note_count, t));
    }
    row.children(review_mark).into_any_element()
}

pub(super) fn agent_badge(path: &str, t: &Theme) -> AnyElement {
    let selector = format!("agent-reviewed-{path}");
    div()
        .id(SharedString::from(selector.clone()))
        .flex_none()
        .px(ui_size(5.))
        .py(ui_size(1.))
        .rounded_full()
        .bg(rgba(with_alpha(
            t.fg_dim,
            if t.is_dark { 0x2a } else { 0x1f },
        )))
        .text_size(ui_size(9.))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(rgb(t.fg_dim))
        .debug_selector(move || selector.clone())
        .help(jayjay_i18n::repo::includes_changes_marked_by_an_agent())
        .child(SharedString::from(jayjay_i18n::repo::agent()))
        .into_any_element()
}

/// Counts only notes with status == Current — callers must pre-filter before passing count.
fn note_badge(count: usize, t: &Theme) -> AnyElement {
    div()
        .flex_none()
        .px(ui_size(5.))
        .py(ui_size(1.))
        .rounded_full()
        .bg(rgba(with_alpha(
            t.note_accent,
            if t.is_dark { 0x2a } else { 0x1f },
        )))
        .text_size(ui_size(9.))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(rgb(t.note_accent))
        .child(SharedString::from(format!("\u{25cf}{count}")))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use jayjay_core::HunkType;
    use jayjay_core::mock::diff_hunk;

    #[test]
    fn an_elided_move_keeps_its_arrow_and_both_file_names() {
        let hunk = jayjay_core::DiffHunk {
            old_path: Some("docs/guides/getting-started.md".to_owned()),
            hunk_type: HunkType::Renamed,
            ..diff_hunk("docs/reference/getting-started.md")
        };
        let detail = hunk.path_detail().expect("move detail");
        let elided = super::elided_path_detail(&hunk, &detail, 40);
        assert!(elided.chars().count() <= 40, "{elided}");
        let (old, new) = elided.split_once(" → ").expect("arrow kept");
        assert!(old.starts_with("docs/") && old.ends_with(".md"), "{elided}");
        assert!(new.starts_with("docs/") && new.ends_with(".md"), "{elided}");
    }
}
