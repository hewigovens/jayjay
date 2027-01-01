use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Styled, Window, div, rgb,
};

use super::super::diff_stack::diff_stack;
use super::super::{ConflictResolution, DiffRichPreviewKind, RepoWindow};
use super::description;
use super::header::{DetailHeaderState, DiffActions, detail_header};
use crate::app::theme::{Theme, ui_size};
use crate::diff::{
    DiffViewState, FindState, SvgPreviewContent, diff_view, render_find_bar, stale_notes_banner,
};
use crate::ui::icons::{self, glyph};

pub(crate) fn detail_pane(
    view: &RepoWindow,
    t: &Theme,
    window: &mut Window,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let viewport_width = f32::from(window.viewport_size().width);
    let (_, file_column_width) = view.layout.fitted(viewport_width);
    let file_column = if view.shows_file_column(cx) {
        file_column_width + crate::ui::resize_handle::RESIZE_HANDLE_WIDTH
    } else {
        0.
    };
    let detail_width = (view.layout.centre_width(viewport_width) - file_column).max(0.);
    let vm = view.vm.read(cx);
    if let Some(count) = vm.selection_without_diff_count() {
        return multi_selection_no_diff(count, t);
    }
    let Some(change) = vm.selected_change().cloned() else {
        return div()
            .debug_selector(|| "detail-pane".to_owned())
            .flex()
            .flex_1()
            .size_full()
            .items_center()
            .justify_center()
            .text_color(rgb(t.fg_dim))
            .child(jayjay_i18n::repo::select_a_change())
            .into_any_element();
    };

    let find = FindState {
        query: view.find.query.as_ref(),
        ime_focus: view.find_ime_focus(window, cx),
        match_count: view.find_match_count(),
        match_current: view.find.current,
        highlights: view.find.highlights(),
    };
    if let Some(plan) = view.diff.stack.plan.as_ref() {
        return div()
            .debug_selector(|| "detail-pane".to_owned())
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .children(find.query.map(|query| render_find_bar(query, &find, t, cx)))
            .child(diff_stack(view, plan, detail_width, t, window, cx))
            .into_any_element();
    }

    selected_diff_pane(view, window, cx, detail_width, change, find)
}

fn selected_diff_pane(
    view: &RepoWindow,
    window: &mut Window,
    cx: &mut Context<RepoWindow>,
    detail_width: f32,
    change: jayjay_core::ChangeInfo,
    find: FindState<'_>,
) -> AnyElement {
    let can_edit_file = view.can_edit_selected_working_copy_file(cx);
    let file_review = view.selected_file_review(cx);
    let vm = view.vm.read(cx);
    let view_mode = vm.effective_view_mode(cx);
    let current_diff = vm.shown.diff().cloned();
    let current_projection = vm.shown.projection.clone();
    let current_svg_preview = vm.shown.svg_preview.clone();
    let current_markdown_preview = vm.shown.markdown_preview.clone();
    let repo_path = vm.repo_path.clone();
    let compare = vm.compare.clone();
    let file_count = vm.files.as_ref().map(|files| files.len());
    let selected_hunk = vm.selected_hunk().cloned();
    let unlisted_files = selected_hunk
        .is_none()
        .then(|| view.unlisted_files(cx))
        .flatten();
    let file_stats = vm.stats.per_file.clone();
    let selected_file_has_conflict = vm.selected_file_has_conflict();
    let projection_view = selected_hunk
        .as_ref()
        .and_then(|hunk| view.diff.projection_view(hunk));
    let active_svg_preview = selected_hunk
        .as_ref()
        .is_some_and(|hunk| view.svg_preview_is_active(hunk, cx));
    let active_markdown_preview = selected_hunk.as_ref().is_some_and(|hunk| {
        view.diff.rich_preview.as_ref().is_some_and(|selection| {
            selection.is_active(DiffRichPreviewKind::Markdown, hunk.path.as_str())
        })
    });
    let html_external_url = selected_hunk
        .as_ref()
        .and_then(|hunk| crate::diff::projection::html_external_url(&vm.repo_path, hunk));
    let path_just_copied =
        view.feedback.recently_copied.as_ref().map(|s| s.as_ref()) == Some("path");
    let notes = view.notes_for_selected_hunk(cx);
    let review = view.review_display_state(
        selected_hunk.as_ref(),
        current_diff.as_ref(),
        &view.diff.wrap_cache,
        cx,
    );

    let conflict_resolutions = if selected_file_has_conflict {
        ConflictResolution::options(
            vm.repo
                .as_ref()
                .filter(|repo| !repo.is_remote())
                .and_then(|repo| repo.merge_editor_name())
                .as_deref(),
            selected_hunk
                .as_ref()
                .is_some_and(|hunk| hunk.supports_conflict_editor)
                && !change.is_immutable,
            cx,
        )
    } else {
        Vec::new()
    };

    let diff_state = DiffViewState {
        hunk: selected_hunk.as_ref(),
        line_stats: selected_hunk
            .as_ref()
            .and_then(|hunk| file_stats.get(&hunk.path)),
        no_changes: file_count == Some(0),
        unlisted_files,
        file_diff: current_diff.as_ref(),
        loaded_projection: current_projection.as_ref(),
        projection_view,
        active_markdown_preview,
        active_svg_preview,
        markdown_preview: current_markdown_preview.as_ref(),
        markdown_images: view.diff.markdown_images.clone(),
        markdown_expanded: &view.diff.markdown_expanded,
        markdown_scroll: view.diff.markdown_scroll.clone(),
        markdown_bounds: view.diff.markdown_bounds.clone(),
        repo_path: &repo_path,
        svg_preview: current_svg_preview
            .as_ref()
            .map(|preview| SvgPreviewContent {
                old: preview.old.as_deref(),
                new: preview.new.as_deref(),
            }),
        html_external_url: html_external_url.as_deref(),
        view_mode,
        detail_mode: vm.detail_mode,
        annotation: vm.annotation.clone(),
        loading_annotate: vm.loading.annotate,
        path_just_copied,
        can_resolve_conflict: compare.is_none(),
        can_edit_file,
        file_review,
        detail_width,
        selected_file_has_conflict,
        conflict_resolutions,
        unified_bounds: view.diff.unified_bounds.clone(),
        sbs_old_bounds: view.diff.sbs_old_bounds.clone(),
        sbs_new_bounds: view.diff.sbs_new_bounds.clone(),
        wrap_cache: view.diff.wrap_cache.clone(),
        shows_review: vm.shows_review_controls(),
        review,
        notes: &notes,
        context_expansion_error: view.context_expansion_error(),
        focused: view.focused_control(),
    };
    div()
        .debug_selector(|| "detail-pane".to_owned())
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .child(diff_view(
            diff_state,
            find,
            view.scrolls.diff.clone(),
            window,
            cx,
        ))
        .into_any_element()
}

/// Spans the file column and the diff; `None` while no single change is shown.
pub(crate) fn change_header(
    view: &RepoWindow,
    t: &Theme,
    window: &mut Window,
    cx: &mut Context<RepoWindow>,
) -> Option<AnyElement> {
    let can_edit_diff = view.can_enter_diff_edit(cx);
    let vm = view.vm.read(cx);
    if vm.selection_without_diff_count().is_some() {
        return None;
    }
    let diff_actions = DiffActions {
        view_mode: vm.selected_hunk().map(|_| vm.effective_view_mode(cx)),
        can_edit_diff,
        shows_stack: view.shows_diff_stack(),
    };
    let change = vm.selected_change()?.clone();
    let divergent_versions = vm
        .graph
        .changes
        .iter()
        .filter(|candidate| !candidate.is_hidden() && candidate.change_id.id == change.change_id.id)
        .count();
    let stats = vm.stats.change.clone();
    let compare = vm.compare.clone();
    let file_count = vm.files.as_ref().map(|files| files.len());
    let bookmarks = vm.graph.bookmarks.clone();
    let stale_or_orphaned_notes = vm.stale_or_orphaned_notes();
    let width = view
        .layout
        .centre_width(f32::from(window.viewport_size().width));
    let header = detail_header(
        DetailHeaderState {
            change: &change,
            description: &view.description,
            stats: stats.as_ref(),
            compare: compare.as_ref(),
            file_count,
            divergent_versions,
            recently_copied: view.feedback.recently_copied.as_ref(),
            bookmarks: bookmarks.as_ref(),
            focused: view.focused_control(),
            expanded_description_height: description::expanded_height(
                window.viewport_size().height,
            ),
            detail_width: width,
            diff_actions,
        },
        t,
        cx,
    );
    Some(
        div()
            .debug_selector(|| "change-header".to_owned())
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .child(header)
            .children(stale_notes_banner(&stale_or_orphaned_notes, t, cx))
            .into_any_element(),
    )
}

fn multi_selection_no_diff(count: usize, t: &Theme) -> AnyElement {
    div()
        .debug_selector(|| "detail-multi-selection-no-diff".to_owned())
        .flex()
        .flex_1()
        .size_full()
        .items_center()
        .justify_center()
        .px(ui_size(24.))
        .bg(rgb(t.detail_bg))
        .child(
            div()
                .debug_selector(|| "detail-multi-selection-content".to_owned())
                .flex()
                .flex_col()
                .items_center()
                .w_full()
                .max_w(ui_size(460.))
                .gap(ui_size(10.))
                .text_align(gpui::TextAlign::Center)
                .child(icons::icon(glyph::ARROWS_LEFT_RIGHT, 28., t.compare_accent))
                .child(
                    div()
                        .text_size(ui_size(15.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(rgb(t.fg))
                        .child(jayjay_i18n::repo::changes_selected_count(count)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(ui_size(3.))
                        .text_size(ui_size(11.))
                        .line_height(ui_size(16.))
                        .text_color(rgb(t.fg_faint))
                        .child(jayjay_i18n::repo::these_changes_dont_form_a_single())
                        .child(jayjay_i18n::repo::right_click_any_selected_change_for()),
                ),
        )
        .into_any_element()
}
