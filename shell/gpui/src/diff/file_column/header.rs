use gpui::{
    AnyElement, ClickEvent, Context, FocusHandle, FontWeight, InteractiveElement, IntoElement,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, div, px, relative, rgb,
};

use crate::app::config;
use crate::app::theme::{HEADER_HEIGHT, Theme, ui_size};
use crate::repo::window::{FocusStop, RepoWindow, focus_ring};
use crate::ui::icons::glyph;
use crate::ui::input::{LineInput, line_input_content};
use crate::ui::primitives::{HelpTag, icon_button, toggle_icon_button};
use jayjay_review::ReviewMode;

pub(super) struct FileHeaderState {
    pub reviewed: usize,
    pub agent_marked: usize,
    pub count: usize,
    pub visible_count: usize,
    pub loading: bool,
    pub show_review: bool,
    pub review_mode: ReviewMode,
    pub hide_reviewed: bool,
    pub active_note_count: usize,
    pub notes_only: bool,
    pub file_filter_active: bool,
    pub file_filter_has_query: bool,
    pub tree_mode: bool,
    pub shows_all_files: bool,
    pub focused: Option<FocusStop>,
}

impl FileHeaderState {
    /// In review mode the count reads as progress from the start, not only after the first mark.
    pub(super) fn shows_progress(&self) -> bool {
        !self.loading
            && self.show_review
            && (self.reviewed > 0 || self.review_mode == ReviewMode::On)
    }

    /// Working-copy marks pick files to split or commit, so only review mode shows them as review progress.
    pub(super) fn shows_review_bar(&self) -> bool {
        self.shows_progress() && self.review_mode == ReviewMode::On
    }
}

pub(super) fn file_column_header(
    state: FileHeaderState,
    cx: &mut Context<RepoWindow>,
    t: &Theme,
) -> impl IntoElement {
    let shows_progress = state.shows_progress();
    let shows_review_bar = state.shows_review_bar();
    let FileHeaderState {
        reviewed,
        agent_marked,
        count,
        visible_count,
        loading,
        review_mode,
        file_filter_active,
        file_filter_has_query,
        tree_mode,
        shows_all_files,
        focused,
        ..
    } = state;
    let label = if loading {
        jayjay_i18n::repo::loading_ellipsis()
    } else if file_filter_has_query {
        jayjay_i18n::repo::files_filtered(visible_count, count)
    } else if shows_review_bar {
        jayjay_i18n::diff::reviewed_of_total(reviewed, count)
    } else if shows_progress {
        jayjay_i18n::diff::marked_of_total(reviewed, count)
    } else {
        jayjay_i18n::repo::file_count(visible_count)
    };
    let mut row = list_controls(cx, t, file_filter_active, tree_mode, focused);

    if review_mode.is_switchable() {
        let on = review_mode == ReviewMode::On;
        row = row.child(
            focus_ring(
                icon_button(
                    "toggle-review-mode",
                    glyph::LIST_CHECKS,
                    14.,
                    24.,
                    22.,
                    if on { t.selected_accent } else { t.fg_dim },
                    t,
                ),
                focused == Some(FocusStop::ReviewMode),
                t,
            )
            .debug_selector(move || format!("toggle-review-mode-{}", if on { "on" } else { "off" }))
            .help(if on {
                jayjay_i18n::repo::turn_off_review_mode()
            } else {
                jayjay_i18n::repo::turn_on_review_mode()
            })
            .on_click(cx.listener(|view, _event: &ClickEvent, _window, cx| {
                view.toggle_review_mode(cx);
            })),
        );
    }

    row = row.child(
        toggle_icon_button(
            "show-all-files",
            glyph::ROWS,
            toggle_colors(shows_all_files, t),
            t,
        )
        .debug_selector(|| "show-all-files".to_owned())
        .help(jayjay_i18n::settings::show_all_file_diffs())
        .on_click(cx.listener(|view, _event: &ClickEvent, _window, cx| {
            view.toggle_show_all_file_diffs(cx);
        })),
    );

    row = review_filters(&state, row, t, cx);

    let count_label = div()
        .id("file-count")
        .flex_none()
        .text_size(ui_size(12.))
        .text_color(rgb(t.fg_dim))
        .child(SharedString::from(label));
    let count_label = if shows_progress {
        count_label
            .debug_selector(|| "file-reviewed-count".to_owned())
            .help(match (shows_review_bar, agent_marked > 0) {
                (true, true) => {
                    jayjay_i18n::diff::files_reviewed_with_agent(reviewed, count, agent_marked)
                }
                (true, false) => jayjay_i18n::repo::files_reviewed_progress(reviewed, count),
                (false, true) => {
                    jayjay_i18n::diff::files_marked_with_agent(reviewed, count, agent_marked)
                }
                (false, false) => jayjay_i18n::diff::files_marked_progress(reviewed, count),
            })
    } else {
        count_label
    };
    row.child(div().flex_1().min_w(ui_size(8.)))
        .child(count_label)
}

fn list_controls(
    cx: &mut Context<RepoWindow>,
    t: &Theme,
    file_filter_active: bool,
    tree_mode: bool,
    focused: Option<FocusStop>,
) -> gpui::Div {
    let (tree_glyph, tree_help) = if tree_mode {
        (
            glyph::LIST_TREE,
            jayjay_i18n::repo::showing_files_as_a_tree(),
        )
    } else {
        (
            glyph::LIST,
            jayjay_i18n::repo::showing_files_as_a_flat_list(),
        )
    };
    let mut row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(ui_size(2.))
        .min_h(px(t.scaled_font_size(HEADER_HEIGHT)))
        .py(ui_size(6.))
        .px(ui_size(14.))
        .bg(rgb(t.header_bg))
        .debug_selector(|| "file-column-header".to_owned());

    row = row.child(
        focus_ring(
            toggle_icon_button(
                "toggle-file-tree",
                tree_glyph,
                toggle_colors(tree_mode, t),
                t,
            ),
            focused == Some(FocusStop::TreeToggle),
            t,
        )
        .debug_selector(|| "toggle-file-tree".to_owned())
        .help(tree_help)
        .on_click(|_, _, cx| config::update(cx, |c| c.diff.tree_file_list ^= true)),
    );

    row = row.child(
        focus_ring(
            toggle_icon_button(
                "toggle-file-filter",
                glyph::SEARCH,
                toggle_colors(file_filter_active, t),
                t,
            ),
            focused == Some(FocusStop::FilterToggle),
            t,
        )
        .debug_selector(|| "toggle-file-filter".to_owned())
        .help(jayjay_i18n::repo::filter_files())
        .on_click(cx.listener(|view, _event: &ClickEvent, window, cx| {
            view.toggle_file_filter(window, cx);
        })),
    );
    row
}

fn review_filters(
    state: &FileHeaderState,
    mut row: gpui::Div,
    t: &Theme,
    cx: &Context<RepoWindow>,
) -> gpui::Div {
    if state.active_note_count > 0 {
        let (bg, fg) = toggle_colors(state.notes_only, t);
        row = row.child(
            div()
                .id("file-notes-only")
                .debug_selector(|| "file-notes-only".to_owned())
                .flex()
                .flex_row()
                .items_center()
                .gap(ui_size(3.))
                .h(px(t.scaled_control_height(22., 10.)))
                .px(ui_size(6.))
                .rounded_md()
                .bg(rgb(bg))
                .text_size(ui_size(10.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(fg))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(t.row_alt_bg)))
                .on_click(cx.listener(|view, _event: &ClickEvent, _window, cx| {
                    view.toggle_notes_only_files(cx);
                }))
                .help(if state.notes_only {
                    jayjay_i18n::repo::showing_only_files_with_review_notes()
                } else {
                    jayjay_i18n::repo::show_only_files_with_review_notes()
                })
                .child(SharedString::from(format!(
                    "\u{25cf} {}",
                    state.active_note_count
                ))),
        );
    }

    if state.show_review && state.reviewed > 0 {
        row = row.child(
            icon_button(
                "file-split-reviewed",
                glyph::GIT_BRANCH,
                14.,
                24.,
                22.,
                t.fg_dim,
                t,
            )
            .debug_selector(|| "file-split-reviewed".to_owned())
            .help(jayjay_i18n::repo::split_checked_files(state.reviewed))
            .on_click(cx.listener(|view, _event: &ClickEvent, _window, cx| {
                view.open_reviewed_files_split_modal(cx);
            })),
        );
    }

    // The eye stays visible while the filter is on even once nothing is reviewed, or the toggle would be unrecoverable.
    if state.show_review && (state.reviewed > 0 || state.hide_reviewed) {
        row = row.child(
            toggle_icon_button(
                "file-hide-reviewed",
                if state.hide_reviewed {
                    glyph::EYE_OFF
                } else {
                    glyph::EYE
                },
                toggle_colors(state.hide_reviewed, t),
                t,
            )
            .debug_selector(|| "file-hide-reviewed".to_owned())
            .help(if state.hide_reviewed {
                jayjay_i18n::repo::showing_only_unreviewed_files()
            } else {
                jayjay_i18n::settings::hide_reviewed()
            })
            .on_click(cx.listener(|view, _event: &ClickEvent, _window, cx| {
                view.toggle_hide_reviewed_files(cx);
            })),
        );
    }
    row
}

/// Always as tall as the bar, so the list does not shift when review progress appears.
pub(super) fn file_column_divider(progress: Option<(usize, usize)>, t: &Theme) -> AnyElement {
    let slot = div()
        .flex_none()
        .flex()
        .flex_col()
        .justify_end()
        .h(px(2.))
        .bg(rgb(t.header_bg));
    match progress {
        Some((reviewed, total)) => slot
            .debug_selector(|| "file-review-progress".to_owned())
            .bg(rgb(t.border))
            .child(
                div()
                    .h_full()
                    .w(relative((reviewed as f32 / total as f32).min(1.)))
                    .bg(rgb(t.file_added_color)),
            ),
        _ => slot.child(div().h(px(1.)).bg(rgb(t.border))),
    }
    .into_any_element()
}

fn toggle_colors(active: bool, t: &Theme) -> (u32, u32) {
    if active {
        (t.toggle_active_bg, t.toggle_active_fg)
    } else {
        (t.toggle_inactive_bg, t.toggle_inactive_fg)
    }
}

pub(super) fn file_filter_bar(
    input: &LineInput,
    focus: &FocusHandle,
    cx: &mut Context<RepoWindow>,
    t: &Theme,
) -> AnyElement {
    div()
        .debug_selector(|| "file-filter-bar".to_owned())
        .flex()
        .flex_row()
        .items_center()
        .gap(ui_size(4.))
        .px(ui_size(14.))
        .pb(ui_size(6.))
        .bg(rgb(t.header_bg))
        .child(
            div()
                .id("file-filter-input")
                .debug_selector(|| "file-filter-input".to_owned())
                .flex()
                .items_center()
                .flex_1()
                .min_w_0()
                .h(px(t.scaled_control_height(26., 11.)))
                .px(ui_size(8.))
                .rounded_md()
                .border_1()
                .border_color(rgb(t.border))
                .bg(rgb(t.detail_bg))
                .text_size(ui_size(11.))
                .cursor_text()
                .track_focus(focus)
                .focus(|style| style.border_color(rgb(t.selected_accent)))
                .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
                    view.activate_file_filter(window, cx);
                }))
                .on_key_down(cx.listener(|view, event, window, cx| {
                    if view.handle_file_filter_key(event, window, cx) {
                        cx.stop_propagation();
                    }
                }))
                .relative()
                .child(LineInput::ime_layer(
                    cx.entity(),
                    Some(focus.clone()),
                    RepoWindow::file_filter_input,
                    RepoWindow::reconcile_file_selection,
                ))
                .child(line_input_content(
                    input,
                    jayjay_i18n::repo::filter_files(),
                    t,
                    Some("file-filter-caret"),
                )),
        )
        .child(
            icon_button(
                "file-filter-close",
                glyph::X_CIRCLE,
                13.,
                22.,
                22.,
                t.fg_faint,
                t,
            )
            .debug_selector(|| "file-filter-close".to_owned())
            .help(jayjay_i18n::diff::close_file_filter())
            .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
                view.dismiss_file_filter(window, cx);
            })),
        )
        .into_any_element()
}
