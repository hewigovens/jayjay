use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, StatefulInteractiveElement, Styled, UniformListScrollHandle, Window, div, px,
    rgb, rgba,
};
use jayjay_core::{DiffProjection, HunkType};

use super::find_bar::render_find_bar;
use super::header::{FileHeaderState, ProjectionHeaderState, file_header};
use super::placeholders::{placeholder, placeholder_card, placeholder_inner};
use super::row_list::RowPlacement;
use super::sbs_body::{SideBySideBodyState, side_by_side_body};
use super::sbs_note_banner::with_sbs_note_banner;
use super::state::{DetailMode, DiffViewMode, DiffViewState, FindState};
use super::unified_body::{UnifiedBodyState, unified_body};
use crate::app::theme::{Theme, theme, ui_size, with_alpha};
use crate::diff::file_status;
use crate::diff::line::GutterWidths;
use crate::diff::markdown_diff::{MarkdownDiffState, MarkdownImages, markdown_diff_view};
use crate::diff::media_diff::diff_body_with_gutter;
use crate::diff::projection::{self, ProjectionView};
use crate::diff::svg_diff::{SvgDiffContent, svg_diff_view};
use crate::diff::{hunk_is_image, image_diff_view};
use crate::repo::window::context_menu::{ContextAction, ContextMenuItem};
use crate::repo::window::{ConflictResolution, FocusStop, RepoWindow, UnlistedFiles, focus_ring};
use crate::ui::icons::{self, glyph};
use crate::ui::loading::loading_status;
use crate::ui::primitives::{button, button_container};

fn hidden_only_placeholder(
    hidden: &crate::repo::window::HiddenGitFiles,
) -> (&'static str, String, String) {
    match (hidden.lfs > 0, hidden.submodules > 0) {
        (true, true) => (
            glyph::DATABASE,
            jayjay_i18n::repo::only_git_managed_changes_hidden(),
            jayjay_i18n::repo::this_revision_only_changes_git_lfs(),
        ),
        (true, false) => (
            glyph::DATABASE,
            jayjay_i18n::repo::only_git_lfs_backed_files_hidden(),
            jayjay_i18n::repo::this_revision_only_changes_git_lfs_backed(),
        ),
        (false, _) => (
            glyph::SUBMODULE,
            jayjay_i18n::repo::only_git_submodule_changes_hidden(),
            jayjay_i18n::repo::this_revision_only_changes_git_submodules(),
        ),
    }
}

/// Selector, glyph, title, line and the label of the action that undoes the cause.
fn unlisted_files_copy(
    unlisted: &UnlistedFiles,
) -> (&'static str, &'static str, String, String, Option<String>) {
    match unlisted {
        UnlistedFiles::GitHidden(hidden) => {
            let (glyph, title, body) = hidden_only_placeholder(hidden);
            let action = (hidden.lfs > 0).then(jayjay_i18n::repo::show_git_lfs_files);
            ("hidden-git-files-placeholder", glyph, title, body, action)
        }
        UnlistedFiles::NoMatch(query) => (
            "unlisted-no-match",
            glyph::SEARCH,
            jayjay_i18n::repo::no_matching_files_title(),
            jayjay_i18n::repo::no_file_path_contains(query),
            Some(jayjay_i18n::repo::clear_filter()),
        ),
        UnlistedFiles::NoNotedFiles(query) => (
            "unlisted-no-noted",
            glyph::FILTER,
            jayjay_i18n::repo::no_files_with_review_notes(),
            if query.is_empty() {
                jayjay_i18n::repo::no_file_has_an_open_review_note()
            } else {
                jayjay_i18n::repo::no_matching_file_has_an_open_review_note(query)
            },
            Some(jayjay_i18n::repo::show_all_files()),
        ),
        UnlistedFiles::AllReviewed(count) => (
            "unlisted-all-reviewed",
            glyph::LIST_CHECKS,
            jayjay_i18n::repo::all_files_reviewed(),
            jayjay_i18n::repo::reviewed_files_hidden(*count),
            Some(jayjay_i18n::repo::show_reviewed_files()),
        ),
    }
}

fn empty_state(
    selector: &'static str,
    glyph: &'static str,
    title: String,
    body: String,
    action: Option<AnyElement>,
    t: &Theme,
) -> AnyElement {
    div()
        .debug_selector(move || selector.to_owned())
        .flex()
        .flex_1()
        .size_full()
        .child(placeholder_card(glyph, title, body, action, t))
        .into_any_element()
}

pub fn diff_view(
    state: DiffViewState<'_>,
    find: FindState<'_>,
    scroll: UniformListScrollHandle,
    window: &mut Window,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let t = theme(cx).clone();
    state.wrap_cache.borrow_mut().hide();

    let Some(hunk) = state.hunk else {
        return empty_diff(&state, cx, &t);
    };

    let is_annotating = matches!(state.detail_mode, DetailMode::Annotate);

    let header = file_header(
        FileHeaderState {
            hunk,
            line_stats: state.line_stats,
            projection: ProjectionHeaderState {
                projection: state.effective_projection(),
                view: state.projection_view,
            },
            active_markdown_preview: state.active_markdown_preview,
            can_render_markdown_preview: projection::can_render_markdown_file_preview(hunk),
            active_svg_preview: state.active_svg_preview,
            can_render_svg_preview: projection::can_render_svg_preview(hunk),
            is_annotating,
            just_copied: state.path_just_copied,
            html_external_url: state.html_external_url,
            can_edit_file: state.can_edit_file,
            file_review: state.file_review,
            collapsed: None,
            detail_width: state.detail_width,
            focused: state.focused,
        },
        &t,
        cx,
    );

    let query = find
        .query
        .map(|q| q.text())
        .filter(|q| !q.is_empty())
        .map(|q| q.to_owned());
    let body = file_body(&state, scroll, window, cx, &t, hunk, query);

    let find_bar = find.query.map(|q| render_find_bar(q, &find, &t, cx));
    let show_conflict_bar = state.can_resolve_conflict && state.selected_file_has_conflict;
    let projection_banner = state.effective_projection().and_then(|projection| {
        let view = state.projection_view.unwrap_or(ProjectionView::Source);
        projection::shows_banner(projection, view).then(|| render_projection_banner(projection, &t))
    });

    let mut root = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .bg(rgb(t.detail_bg));
    if show_conflict_bar {
        root = root.child(conflict_banner(&state.conflict_resolutions, &t, cx));
    }
    root = root.child(header);
    if let Some(bar) = find_bar {
        root = root.child(bar);
    }
    if let Some(bar) = projection_banner {
        root = root.child(bar);
    }
    if let Some(message) = state.context_expansion_error.clone() {
        root = root.child(super::context_controls::context_error_banner(
            message, &t, cx,
        ));
    }
    root.child(div().flex().flex_col().flex_1().min_h_0().child(body))
        .into_any_element()
}

fn file_body(
    state: &DiffViewState<'_>,
    scroll: UniformListScrollHandle,
    window: &mut Window,
    cx: &mut Context<RepoWindow>,
    t: &Theme,
    hunk: &jayjay_core::DiffHunk,
    query: Option<String>,
) -> AnyElement {
    let projection_has_markdown_preview =
        projection::has_markdown_render_kind(state.effective_projection())
            && state
                .effective_projection()
                .is_some_and(|projection| projection.diagnostics.is_empty());
    let projection_render_kind = state
        .effective_projection()
        .map(|projection| projection.render_kind);
    let can_render_markdown_preview = state.active_markdown_preview
        && projection::can_render_markdown_file_preview(hunk)
        || state.projection_view == Some(ProjectionView::Rendered)
            && projection_has_markdown_preview;

    let mut shows_markdown = false;
    let body: AnyElement = if matches!(state.detail_mode, DetailMode::Annotate) {
        annotation_body(state, &scroll, t)
    } else if hunk_is_image(hunk) {
        image_diff_view(hunk, false, t, window, cx)
    } else if state.active_svg_preview && projection::can_render_svg_preview(hunk) {
        svg_diff_view(
            SvgDiffContent {
                old: state.svg_preview.and_then(|preview| preview.old),
                new: state.svg_preview.and_then(|preview| preview.new),
            },
            hunk.hunk_type,
            t,
        )
    } else if can_render_markdown_preview {
        shows_markdown = true;
        markdown_diff_view(
            MarkdownDiffState {
                document: state.markdown_preview,
                images: MarkdownImages {
                    repo_path: state.repo_path,
                    document_path: &hunk.path,
                    cache: &state.markdown_images,
                },
                expanded: state.markdown_expanded,
                scroll: state.markdown_scroll.clone(),
                bounds: state.markdown_bounds.clone(),
                render_kind: projection_render_kind,
                shows_review: state.shows_review,
                theme: t,
                window,
            },
            cx,
        )
    } else if file_status::is_submodule(hunk) {
        placeholder_card(
            glyph::PACKAGE,
            jayjay_i18n::diff::git_submodule(),
            jayjay_i18n::diff::submodule_shows_commit_only(),
            None,
            t,
        )
        .into_any_element()
    } else if file_status::is_lfs(hunk) {
        placeholder_card(
            glyph::DATABASE,
            jayjay_i18n::diff::git_lfs_backed_file(),
            jayjay_i18n::diff::this_file_is_tracked_through_git(),
            None,
            t,
        )
        .into_any_element()
    } else if hunk.is_content_free_rename_or_copy() {
        let (icon, message) = if hunk.hunk_type == HunkType::Copied {
            (
                glyph::COPY,
                jayjay_i18n::diff::this_file_was_copied_its_contents(),
            )
        } else {
            (
                glyph::ARROW_CIRCLE_RIGHT,
                jayjay_i18n::diff::this_file_was_renamed_its_contents(),
            )
        };
        placeholder_card(
            icon,
            jayjay_i18n::diff::no_content_changes(),
            message,
            None,
            t,
        )
        .into_any_element()
    } else {
        text_diff_body(state, scroll, cx, t, hunk, query)
    };
    if !shows_markdown {
        state.markdown_bounds.set(None);
    }
    body
}

fn text_diff_body(
    state: &DiffViewState<'_>,
    scroll: UniformListScrollHandle,
    cx: &mut Context<RepoWindow>,
    t: &Theme,
    hunk: &jayjay_core::DiffHunk,
    query: Option<String>,
) -> AnyElement {
    match (state.file_diff, state.view_mode) {
        (None, _) if hunk.projection.is_some() => diff_body_with_gutter(
            loading_status(jayjay_i18n::diff::loading_diff_ellipsis(), t),
            t,
            "diff-loading-gutter",
            state.shows_review,
            cx,
        ),
        (None, _) => loading_status(jayjay_i18n::diff::loading_diff_ellipsis(), t),
        (Some(fd), _) if fd.lines.is_empty() => {
            placeholder_inner(jayjay_i18n::diff::no_textual_diff_binary_identical_or(), t)
                .into_any_element()
        }
        (Some(fd), DiffViewMode::Unified) => unified_body(
            UnifiedBodyState {
                file_diff: fd,
                theme: t.clone(),
                query: query.clone(),
                placement: RowPlacement::Scrolling(scroll.clone()),
                bounds: state.unified_bounds.clone(),
                wrap_cache: &state.wrap_cache,
                notes: state.notes,
                largest_line_position: GutterWidths::largest_line_position(&fd.lines),
                shows_review: state.shows_review,
                review: state.review.clone(),
            },
            cx,
        ),
        (Some(fd), DiffViewMode::SideBySide) => {
            let sbs = side_by_side_body(
                SideBySideBodyState {
                    file_diff: fd,
                    theme: t.clone(),
                    query: query.clone(),
                    placement: RowPlacement::Scrolling(scroll.clone()),
                    old_bounds: state.sbs_old_bounds.clone(),
                    new_bounds: state.sbs_new_bounds.clone(),
                    wrap_cache: &state.wrap_cache,
                    largest_line_position: GutterWidths::largest_line_position(&fd.lines),
                    shows_review: state.shows_review,
                    review: state.review.clone(),
                },
                cx,
            );
            with_sbs_note_banner(sbs, state.notes, t, cx)
        }
    }
}

fn empty_diff(state: &DiffViewState<'_>, cx: &mut Context<RepoWindow>, t: &Theme) -> AnyElement {
    if state.no_changes {
        return empty_state(
            "no-files-changed",
            glyph::FILE_CODE,
            jayjay_i18n::repo::no_files_changed(),
            jayjay_i18n::repo::this_revision_does_not_modify_any(),
            None,
            t,
        );
    }
    if let Some(unlisted) = state.unlisted_files.as_ref() {
        let (selector, glyph, title, body, action) = unlisted_files_copy(unlisted);
        let action = action.map(|label| {
            focus_ring(
                div()
                    .id("empty-state-action")
                    .debug_selector(|| "empty-state-action".to_owned())
                    .px(ui_size(2.))
                    .rounded_sm()
                    .cursor_pointer()
                    .hover(|style| style.underline())
                    .on_click(cx.listener(|view, _, window, cx| {
                        view.show_unlisted_files(window, cx);
                    }))
                    .child(label),
                state.focused == Some(FocusStop::UnlistedFilesAction),
                t,
            )
            .into_any_element()
        });
        return empty_state(selector, glyph, title, body, action, t);
    }
    placeholder(
        jayjay_i18n::diff::select_a_file(),
        jayjay_i18n::diff::choose_a_file_from_the_list(),
        t,
    )
    .into_any_element()
}

fn annotation_body(
    state: &DiffViewState<'_>,
    scroll: &UniformListScrollHandle,
    t: &Theme,
) -> AnyElement {
    if state.loading_annotate {
        loading_status(jayjay_i18n::diff::loading_annotations_ellipsis(), t)
    } else if let Some(annotation) = state.annotation.as_ref() {
        match annotation {
            Err(error) => placeholder_inner(error.clone(), t)
                .text_color(rgb(t.error_fg))
                .debug_selector(|| "annotate-error".to_owned())
                .into_any_element(),
            Ok(annotation) if annotation.is_empty() => {
                placeholder_inner(jayjay_i18n::diff::no_annotations_available(), t)
                    .into_any_element()
            }
            Ok(annotation) => crate::diff::annotate_view::annotate_body(
                annotation.clone(),
                t.clone(),
                scroll.clone(),
            ),
        }
    } else {
        placeholder_inner(jayjay_i18n::diff::annotations_unavailable(), t).into_any_element()
    }
}

fn render_projection_banner(projection: &DiffProjection, t: &Theme) -> AnyElement {
    let has_diagnostics = !projection.diagnostics.is_empty();
    let (bg, border, text_fg, icon_fg, icon) = if has_diagnostics {
        (
            rgb(t.tag_conflict_bg),
            rgba(with_alpha(t.tag_conflict_fg, 0x33)),
            t.tag_conflict_fg,
            t.tag_conflict_fg,
            glyph::WARNING,
        )
    } else {
        (
            rgba(with_alpha(
                t.selected_accent,
                if t.is_dark { 0x24 } else { 0x12 },
            )),
            rgba(with_alpha(
                t.selected_accent,
                if t.is_dark { 0x38 } else { 0x24 },
            )),
            t.fg_dim,
            t.selected_accent,
            projection::icon(Some(projection)),
        )
    };
    let mut row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(ui_size(8.))
        .mx(ui_size(super::header::DETAIL_INSET))
        .my(ui_size(6.))
        .px(ui_size(10.))
        .py(ui_size(6.))
        .rounded_md()
        .border_1()
        .border_color(border)
        .bg(bg)
        .debug_selector(|| "projection-banner".to_owned())
        .child(icons::icon(icon, 13., icon_fg))
        .child(
            div()
                .text_size(ui_size(11.))
                .text_color(rgb(text_fg))
                .child(projection::title(projection)),
        );
    if has_diagnostics {
        row = row.child(div().flex_1()).child(
            div()
                .min_w_0()
                .truncate()
                .text_size(ui_size(11.))
                .text_color(rgb(text_fg))
                .child(projection.diagnostics.join("; ")),
        );
    }
    row.into_any_element()
}

fn conflict_banner(
    resolutions: &[ConflictResolution],
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let mut bar = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(ui_size(8.))
        .px(ui_size(12.))
        .py(ui_size(7.))
        .bg(rgb(t.tag_conflict_bg))
        .border_b_1()
        .border_color(rgb(t.border))
        .child(icons::icon(glyph::WARNING, 14., t.tag_conflict_fg))
        .child(
            div()
                .text_size(ui_size(12.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(rgb(t.tag_conflict_fg))
                .child(jayjay_i18n::repo::conflict()),
        )
        .child(div().flex_1())
        .child(
            button("conflict-use-ours", jayjay_i18n::repo::use_ours(), t, false)
                .debug_selector(|| "conflict-use-ours".to_owned())
                .on_click(cx.listener(|view, _, _, cx| {
                    view.resolve_selected_file(
                        |repo, rev, path| repo.resolve_with_tool(rev, path, ":ours"),
                        cx,
                    );
                })),
        )
        .child(
            button(
                "conflict-use-theirs",
                jayjay_i18n::repo::use_theirs(),
                t,
                false,
            )
            .debug_selector(|| "conflict-use-theirs".to_owned())
            .on_click(cx.listener(|view, _, _, cx| {
                view.resolve_selected_file(
                    |repo, rev, path| repo.resolve_with_tool(rev, path, ":theirs"),
                    cx,
                );
            })),
        );

    if let Some((primary, others)) = resolutions.split_first() {
        bar = bar.child(resolution_button(primary.clone(), others, t, cx));
    }

    bar.into_any_element()
}

fn resolution_button(
    primary: ConflictResolution,
    others: &[ConflictResolution],
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let id = primary.debug_id();
    let main = button(id, primary.label(), t, false)
        .debug_selector(move || id.to_owned())
        .on_click(cx.listener(move |view, _, _, cx| {
            view.resolve_conflict(primary.clone(), cx);
        }));
    if others.is_empty() {
        return main.into_any_element();
    }
    let items: Vec<ContextMenuItem> = others
        .iter()
        .map(|option| {
            ContextMenuItem::new(
                option.label(),
                option.glyph(),
                ContextAction::ResolveConflict(option.clone()),
            )
        })
        .collect();
    let more = button_container("conflict-resolve-more", t, false)
        .px(ui_size(6.))
        .rounded_l_none()
        .debug_selector(|| "conflict-resolve-more".to_owned())
        .child(icons::icon(glyph::CARET_DOWN, 12., t.toggle_inactive_fg))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |view, event: &MouseDownEvent, _, cx| {
                view.open_context_menu(event.position, items.clone(), cx);
            }),
        );
    div()
        .flex()
        .flex_row()
        .gap(px(1.))
        .child(main.rounded_r_none())
        .child(more)
        .into_any_element()
}
