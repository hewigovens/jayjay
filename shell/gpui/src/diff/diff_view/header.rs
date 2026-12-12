mod controls;
mod path;

use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px, rgb,
};
use jayjay_core::{DiffHunk, DiffProjection, FileDiffStats, HunkType};
use jayjay_review::ReviewFileRollup;

use self::controls::*;
pub(crate) use self::controls::{
    collapse_chevron, edit_diff_button, file_collapse_buttons, image_mode_buttons, mode_label,
    path_copy_button, view_mode_button,
};
pub(crate) use self::path::file_icon_width;
use self::path::*;
pub(crate) use self::path::{file_icon, file_path_label, source_path_label};
use crate::app::theme::{Theme, ui_size};
use crate::diff::image_diff::compares_images;
use crate::diff::line::tag_for_hunk_type;
use crate::diff::line_stats;
use crate::diff::projection::{self, ProjectionView};
use crate::repo::window::{FocusStop, RepoWindow};

const DIFF_HEADER_STATUS_FONT: f32 = 11.;
const PILL_FONT_SIZE: f32 = 10.;
/// Half of (ascent − descent) in ems: how far a centred line's baseline sits below its centre.
const BASELINE_BELOW_CENTER_EM: f32 = 0.355;
/// Below this the labelled actions would squeeze the file name to nothing, so they drop to icons.
pub(super) const COMPACT_HEADER_WIDTH: f32 = 600.;
pub(crate) const DETAIL_INSET: f32 = 20.;

pub(super) struct ProjectionHeaderState<'a> {
    pub(super) projection: Option<&'a DiffProjection>,
    pub(super) view: Option<ProjectionView>,
}

pub(super) struct FileHeaderState<'a> {
    pub(super) hunk: &'a DiffHunk,
    pub(super) line_stats: Option<&'a FileDiffStats>,
    pub(super) projection: ProjectionHeaderState<'a>,
    pub(super) active_markdown_preview: bool,
    pub(super) can_render_markdown_preview: bool,
    pub(super) active_svg_preview: bool,
    pub(super) can_render_svg_preview: bool,
    pub(super) is_annotating: bool,
    pub(super) just_copied: bool,
    pub(super) html_external_url: Option<&'a str>,
    pub(super) can_edit_file: bool,
    pub(super) file_review: Option<ReviewFileRollup>,
    /// `None` outside a stack, where files do not fold.
    pub(super) collapsed: Option<bool>,
    pub(super) detail_width: f32,
    pub(super) focused: Option<FocusStop>,
}

impl FileHeaderState<'_> {
    fn shows_image_modes(&self) -> bool {
        self.collapsed != Some(true) && compares_images(self.hunk)
    }
}

pub(super) fn file_header(
    state: FileHeaderState<'_>,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let hunk = state.hunk;
    let (label, _, _) = tag_for_hunk_type(hunk.hunk_type, t);
    let old_path = hunk
        .old_path
        .as_ref()
        .filter(|old_path| *old_path != &hunk.path);
    let show_projection_button = state
        .projection
        .projection
        .is_some_and(|projection| !projection::opens_automatically(projection));
    let reserved = header_reserved_width(
        &state,
        &label,
        show_projection_button,
        old_path.is_some(),
        t,
    );

    let compact = state.detail_width < COMPACT_HEADER_WIDTH;
    let mut row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(ui_size(6.))
        .px(ui_size(DETAIL_INSET))
        .h(px(crate::diff::file_column::file_row_height(t)))
        .debug_selector(|| "diff-header".to_owned())
        .bg(rgb(t.header_bg))
        .border_b_1()
        .border_color(rgb(t.border));
    if let Some(collapsed) = state.collapsed {
        let path = hunk.path.clone();
        let selector = format!("stack-file-chevron-{path}");
        row = row.child(
            collapse_chevron(
                "stack-file-chevron",
                collapsed,
                DETAIL_INSET,
                crate::diff::file_column::file_row_height(t),
                t,
            )
            .debug_selector(move || selector.clone())
            .on_click(
                cx.listener(move |view, _, _, cx| view.toggle_stacked_file_collapse(&path, cx)),
            ),
        );
    }
    row = row.child(file_icon(&hunk.path, t));
    if let Some(old_path) = old_path {
        row = row.child(source_path_label(
            old_path,
            hunk.hunk_type == HunkType::Renamed,
            t,
            cx,
        ));
    }

    let mut path_group = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(ui_size(6.))
        .flex_1()
        .min_w_0()
        .child(file_path_label(
            &hunk.path,
            path_budget_chars(state.detail_width, reserved, t),
            t,
        ))
        .child(path_copy_button(
            "path".into(),
            hunk.path.clone(),
            state.just_copied,
            t,
            cx,
        ))
        .child(hunk_status_pill(hunk.hunk_type, t));
    if let Some(stats) = state.line_stats.and_then(|stats| {
        line_stats(
            stats,
            DIFF_HEADER_STATUS_FONT,
            t.diff_gutter_added_fg,
            t.diff_gutter_removed_fg,
            t,
        )
    }) {
        path_group = path_group.child(
            stats
                .relative()
                .top(on_path_baseline(DIFF_HEADER_STATUS_FONT, t))
                .debug_selector(|| "diff-line-stats".to_owned()),
        );
    }

    let actions = header_actions(state, t, cx, compact);
    row.child(path_group).child(actions).into_any_element()
}

fn header_actions(
    state: FileHeaderState<'_>,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
    compact: bool,
) -> gpui::Div {
    let mut actions = div()
        .flex()
        .flex_none()
        .flex_row()
        .items_center()
        .gap(ui_size(2.));
    if state.is_annotating {
        actions = actions.child(exit_annotate_button(t, cx));
    }
    if let Some(projection) = state.projection.projection
        && !projection::opens_automatically(projection)
    {
        actions = actions.child(projection_button(
            projection,
            state.projection.view == Some(ProjectionView::Rendered),
            compact,
            t,
            cx,
        ));
        if projection::shows_source_toggle(projection) {
            actions = actions.child(source_button(
                state.projection.view == Some(ProjectionView::Source),
                compact,
                t,
                cx,
            ));
        }
    }
    if let Some(url) = state.html_external_url {
        actions = actions.child(html_external_open_button(url.to_owned(), t));
    }
    if state.can_render_markdown_preview {
        actions = actions.child(markdown_preview_button(
            state.active_markdown_preview,
            compact,
            t,
            cx,
        ));
    }
    if state.can_render_svg_preview {
        actions = actions.child(svg_preview_button(state.active_svg_preview, compact, t, cx));
    }
    if state.shows_image_modes() {
        actions = actions.child(image_mode_buttons(t, cx));
    }
    if state.can_edit_file {
        actions = actions.child(file_editor_button(
            compact,
            state.focused == Some(FocusStop::EditFile),
            t,
            cx,
        ));
    }
    if let Some(rollup) = state.file_review {
        actions = actions.child(mark_reviewed_button(
            rollup == ReviewFileRollup::Reviewed,
            compact,
            state.focused == Some(FocusStop::MarkReviewed),
            t,
            cx,
        ));
    }
    actions
}

/// Row items are centred, so smaller text would sit above the path's baseline.
fn on_path_baseline(size: f32, t: &Theme) -> gpui::Pixels {
    px((t.scaled_font_size(PATH_FONT_SIZE) - t.scaled_font_size(size)) * BASELINE_BELOW_CENTER_EM)
}

pub(crate) fn hunk_status_pill(hunk_type: HunkType, t: &Theme) -> impl IntoElement {
    let (label, bg, fg) = tag_for_hunk_type(hunk_type, t);
    div()
        .flex_none()
        .relative()
        .top(on_path_baseline(PILL_FONT_SIZE, t))
        .px(ui_size(7.))
        .py(ui_size(1.))
        .rounded_full()
        .bg(rgb(bg))
        .text_color(rgb(fg))
        .text_size(ui_size(PILL_FONT_SIZE))
        .font_weight(FontWeight::MEDIUM)
        .child(SharedString::from(label))
}
