use gpui::prelude::FluentBuilder as _;
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, Context, Div, InteractiveElement, IntoElement,
    ParentElement, Render, StatefulInteractiveElement, Styled, Window, div, ease_in_out, px,
};

use super::super::bisect::{bisect_bar, bisect_sheet_overlay};
use super::super::bookmark_picker::render_bookmark_picker;
use super::super::confirmation::confirmation_overlay;
use super::super::converge::converge_overlay;
use super::super::detail::{change_header, detail_pane};
use super::super::diff_edit::diff_edit_view;
use super::super::open::window_title;
use super::super::operation_log::operation_log_pane;
use super::super::rating_prompt::rating_prompt_overlay;
use super::super::rebase_confirmation::rebase_confirmation_overlay;
use super::super::repo_switcher::render_repo_switcher;
use super::super::revset_filter::{render_revset_completions, render_revset_popup};
use super::super::sidebar::sidebar;
use super::super::sidebar_visibility::COLUMN_SLIDE;
use super::super::snapshot_warning::snapshot_warning_bar;
use super::super::ssh_reconnect::ssh_reconnect_bar;
use super::super::stacked_pr_render::stacked_pr_overlay;
use super::super::status_bar::status_bar;
use super::super::{DragTarget, FocusStop, RepoModal, RepoWindow, format_relative};
use super::layout::{file_column_wrapper, resize_handle};
use super::overlays::{error_overlay, pr_import_overlay, text_modal_overlay, toast_overlay};
use super::repo_init::{repo_init_error_pane, repo_loading_pane};
use crate::app::config;
use crate::app::theme::{Theme, ui_size};
use crate::platform::TOOLBAR_HEIGHT;
use crate::repo::toolbar::{
    TOOLBAR_TRAILING_INSET, ToolbarActivity, ToolbarRepo, leading_inset, leading_toggle_room,
    operation_log_strip, operation_log_toggle, sidebar_strip, sidebar_toggle_button, title_inset,
    trailing_toggle_room,
};
#[cfg(not(target_os = "macos"))]
use crate::repo::window::app_menu::render_app_menu;
use crate::repo::window::context_menu::render_context_menu;
use crate::ui::resize_handle::RESIZE_HANDLE_WIDTH;

impl Render for RepoWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.description.in_panel = false;
        self.description.panel_blocked = false;
        self.sync_before_render(window, cx);
        let t = crate::app::theme::theme_for_window(window, cx).clone();
        let (_, file_column_width) = self.layout.fitted(self.layout.viewport_width);
        let (toolbar_repo, activity) = self.toolbar_state(cx);
        let title = window_title(&self.vm.read(cx).window_title());
        if self.last_window_title != title {
            window.set_window_title(&title);
            self.last_window_title = title;
        }
        let init_error = {
            let vm = self.vm.read(cx);
            if vm.repo.is_none() {
                vm.error.clone()
            } else {
                None
            }
        };
        // Repo not open yet and no error → still opening async (see RepoViewModel::open_async).
        let opening_repo = {
            let vm = self.vm.read(cx);
            vm.repo.is_none() && vm.error.is_none()
        };
        let initializing_repo = self.vm.read(cx).loading.refreshing;
        let runtime_error = {
            let vm = self.vm.read(cx);
            if vm.repo.is_some() {
                vm.error.clone()
            } else {
                None
            }
        };

        let context_menu_overlay = self.overlays.context_menu.as_ref().map(|state| {
            render_context_menu(state, window.viewport_size().width, &t, &cx.entity(), cx)
        });
        #[cfg(not(target_os = "macos"))]
        let app_menu_overlay = self.app_menu.as_ref().map(|state| {
            let window_state = self.window_menu_state(cx);
            let menu_button = self
                .shows_tab_strip(cx)
                .then(|| self.app_menu_button_bounds.get())
                .flatten();
            render_app_menu(
                state,
                &window_state,
                &self.app_menu_titles,
                menu_button,
                &t,
                &cx.entity(),
                cx,
            )
        });
        #[cfg(target_os = "macos")]
        let app_menu_overlay: Option<gpui::AnyElement> = None;
        let pickers = self.picker_overlays(window, cx, &t);

        let offline = self.vm.read(cx).repo.as_ref().is_some_and(|repo| {
            repo.connection_state() != jayjay_core::ssh::ConnectionState::Connected
        });
        if offline && !self.offline {
            self.focus_handle.focus(window, cx);
        }
        self.offline = offline;
        let mut root = self.render_root(&t, window, cx);

        if let Some(message) = init_error {
            return root
                .child(repo_init_error_pane(
                    toolbar_repo.path,
                    message,
                    initializing_repo,
                    &t,
                    cx,
                ))
                .children(context_menu_overlay)
                .children(app_menu_overlay)
                .into_any_element();
        }

        if opening_repo {
            return root
                .child(repo_loading_pane(&t))
                .children(context_menu_overlay)
                .children(app_menu_overlay)
                .into_any_element();
        }

        let mut body = self.repo_columns(window, cx, &t, file_column_width, toolbar_repo, activity);
        if offline {
            body = body
                .opacity(0.6)
                .child(div().absolute().inset_0().block_mouse_except_scroll());
        }
        root = root.child(body);
        if let Some(bar) = snapshot_warning_bar(self, &t, cx) {
            root = root.child(bar);
        }
        if let Some(bar) = bisect_bar(self, &t, cx) {
            root = root.child(bar);
        }
        // Outside the dimmed, mouse-blocked body so a disconnected repository stays reconnectable.
        if let Some(bar) = ssh_reconnect_bar(self, &t, cx) {
            root = root.child(bar);
        }
        if crate::app::config::current(cx).layout.show_status_bar {
            root = root.child(status_bar(self, &t, cx));
        }

        root = root
            .children(context_menu_overlay)
            .children(app_menu_overlay)
            .children(pickers.into_iter().flatten());
        root = self.editor_overlays(window, cx, &t, root);
        if let Some(message) = runtime_error {
            root = root.child(error_overlay(message, &t, cx));
        }
        root.into_any_element()
    }
}

fn under_strip(strip: AnyElement, pane: AnyElement, width: f32) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .w(px(width))
        .h_full()
        .child(strip)
        .child(div().flex_1().min_h_0().child(pane))
}

/// Centres the revset bar on the window, as SwiftUI does; the balancing room gives way first.
fn centred_on_window(bar: AnyElement, offset: f32) -> AnyElement {
    let balance = |width: f32| {
        let mut room = div().flex_none().w(px(width.max(0.)));
        room.style().flex_shrink = Some(8.);
        room
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .flex_1()
        .min_w_0()
        .child(balance(-offset))
        .child(div().flex_1())
        .child(bar)
        .child(div().flex_1())
        .child(balance(offset))
        .into_any_element()
}

/// A column toggle's slot over the top row, so it holds still while the column slides.
fn toolbar_corner() -> Div {
    div()
        .absolute()
        .top_0()
        .h(ui_size(TOOLBAR_HEIGHT))
        .flex()
        .items_center()
}

#[derive(Clone, Copy)]
struct ColumnSlide {
    id: (&'static str, usize),
    shown: bool,
    animated: bool,
}

impl ColumnSlide {
    fn width<E: Styled + IntoElement + 'static>(
        self,
        element: E,
        width_at: impl Fn(f32) -> f32 + 'static,
    ) -> AnyElement {
        let shown = self.shown;
        if !self.animated {
            return element
                .w(px(width_at(if shown { 1. } else { 0. })))
                .into_any_element();
        }
        element
            .with_animation(
                self.id,
                Animation::new(COLUMN_SLIDE).with_easing(ease_in_out),
                move |element, delta| {
                    element.w(px(width_at(if shown { delta } else { 1. - delta })))
                },
            )
            .into_any_element()
    }
}

impl RepoWindow {
    fn column_slide(&self, id: &'static str, slide: usize, shown: bool, cx: &App) -> ColumnSlide {
        ColumnSlide {
            id: (id, slide),
            shown,
            animated: slide != 0 && !cx.reduce_motion(),
        }
    }

    fn modal_overlay(
        &mut self,
        t: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let modal_overlay_open = self.modal_overlay_open();
        Some(match self.modal.as_mut()? {
            RepoModal::Text(modal) => {
                modal.prompt.take_focus(window, cx);
                modal.prompt.fit(window.viewport_size(), cx);
                text_modal_overlay(self, t, cx)?
            }
            RepoModal::Bisect(sheet) => bisect_sheet_overlay(sheet, t, window, cx),
            RepoModal::PrImport(state) => {
                state.take_focus(window, cx);
                pr_import_overlay(state, t, cx)
            }
            RepoModal::Confirmation(confirmation) => confirmation_overlay(confirmation, t, cx),
            RepoModal::Rebase(request) => rebase_confirmation_overlay(request, t, cx),
            RepoModal::MovePicker(state) => {
                window.focus(&self.focus_handle, cx);
                let ime_focus = if modal_overlay_open {
                    None
                } else {
                    window.focused(cx)
                };
                let (changes, bookmarks) = {
                    let vm = self.vm.read(cx);
                    (vm.graph.changes.clone(), vm.graph.bookmarks.clone())
                };
                super::super::move_picker::render_move_picker(
                    state,
                    &changes,
                    &bookmarks,
                    t,
                    &cx.entity(),
                    ime_focus,
                )
            }
            RepoModal::StackedPr(state) => stacked_pr_overlay(state, t, cx),
            RepoModal::Converge(sheet) => {
                converge_overlay(sheet, &self.focus_handle, &self.vm, t, window, cx)
            }
            RepoModal::RatingPrompt => {
                // Typing must not reach a text field under the prompt.
                window.focus(&self.focus_handle, cx);
                rating_prompt_overlay(t, cx)
            }
        })
    }

    fn editor_overlays(
        &mut self,
        window: &mut Window,
        cx: &mut Context<RepoWindow>,
        t: &Theme,
        mut root: Div,
    ) -> Div {
        if self.diff_edit_take_pending_focus() {
            window.focus(&self.focus_handle, cx);
        }
        // Stacked PR, converge and the rating prompt cover an open file or conflict editor; the other sheets stay beneath it.
        let over_editors = matches!(
            self.modal,
            Some(RepoModal::StackedPr(_) | RepoModal::Converge(_) | RepoModal::RatingPrompt)
        );
        if !over_editors {
            root = root.children(self.modal_overlay(t, window, cx));
        }
        root = self.append_editor_overlays(root, t, window, cx);
        if over_editors {
            root = root.children(self.modal_overlay(t, window, cx));
        }
        if let Some(toast) = self.feedback.toast.clone() {
            root = root.child(toast_overlay(toast, self.modal.is_some(), t, cx));
        }
        root
    }

    fn repo_columns(
        &mut self,
        window: &mut Window,
        cx: &mut Context<RepoWindow>,
        t: &Theme,
        file_column_width: f32,
        toolbar_repo: ToolbarRepo,
        activity: ToolbarActivity,
    ) -> Div {
        let viewport_width = self.layout.viewport_width;
        let sidebar_full = self.layout.sidebar_pane_width(viewport_width) + RESIZE_HANDLE_WIDTH;
        let tabbed = self.shows_tab_strip(cx);
        let sidebar_slide = self.column_slide(
            "sidebar",
            self.layout.sidebar_slide,
            !self.layout.sidebar_hidden,
            cx,
        );
        let operation_log_width = self.layout.operation_log_pane_width(viewport_width);
        let operation_log_full =
            operation_log_width.map_or(0., |width| width + RESIZE_HANDLE_WIDTH);
        let operation_log_slide = self.column_slide(
            "operation-log",
            self.layout.operation_log_slide,
            self.layout.operation_log_visible(),
            cx,
        );

        let mut body = div().relative().flex().flex_row().flex_1().min_h_0();
        if !self.layout.sidebar_hidden || self.layout.sidebar_closing {
            let pane_width = sidebar_full - RESIZE_HANDLE_WIDTH;
            let column = div()
                .flex()
                .flex_row()
                .flex_none()
                .overflow_hidden()
                .h_full()
                .child(under_strip(
                    sidebar_strip(activity, self.focused_control, tabbed, cx),
                    sidebar(self, t, pane_width, cx),
                    pane_width,
                ))
                .child(resize_handle(DragTarget::Sidebar, t, cx));
            body = body.child(sidebar_slide.width(column, move |shown| sidebar_full * shown));
        }

        let content = self.detail_columns(window, cx, t, file_column_width);
        let leading_room = leading_toggle_room(tabbed, t);
        let title_inset = title_inset(t);
        let trailing_room = trailing_toggle_room(t);
        let trailing_inset = t.scaled_font_size(TOOLBAR_TRAILING_INSET);
        let leading = sidebar_slide.width(div(), move |shown| {
            (leading_room - sidebar_full * shown).max(title_inset)
        });
        let trailing = operation_log_slide.width(div(), move |shown| {
            (trailing_room - operation_log_full * shown).max(trailing_inset)
        });
        let sidebar_room = if self.layout.sidebar_hidden {
            0.
        } else {
            sidebar_full
        };
        let operation_log_room = if self.layout.operation_log_visible() {
            operation_log_full
        } else {
            0.
        };
        let centre = div().flex().flex_col().flex_1().min_w_0().h_full().child(
            crate::repo::toolbar::toolbar(
                toolbar_repo,
                self.overlays.repo_switcher_bounds.clone(),
                leading,
                centred_on_window(
                    super::super::revset_filter::revset_bar(self, t, cx),
                    sidebar_room - operation_log_room,
                ),
                trailing,
                self.focused_control,
                cx,
            ),
        );
        body = body.child(centre.child(content));

        if let Some(width) = operation_log_width {
            let column = div()
                .flex()
                .flex_row()
                .flex_none()
                .overflow_hidden()
                .h_full()
                .child(resize_handle(DragTarget::OperationLog, t, cx))
                .child(under_strip(
                    operation_log_strip(self.inspector_tabs(width - trailing_room, t, cx), cx),
                    operation_log_pane(self, width, t, cx),
                    width,
                ));
            body = body
                .child(operation_log_slide.width(column, move |shown| operation_log_full * shown));
        }
        body =
            body.child(toolbar_corner().left(px(leading_inset(tabbed))).child(
                sidebar_toggle_button(self.layout.sidebar_hidden, self.focused_control, t, cx),
            ))
            .child(
                toolbar_corner()
                    .right(ui_size(TOOLBAR_TRAILING_INSET))
                    .child(operation_log_toggle(
                        self.layout.operation_log_visible(),
                        t,
                        cx,
                    )),
            );
        body
    }

    fn detail_columns(
        &mut self,
        window: &mut Window,
        cx: &mut Context<RepoWindow>,
        t: &Theme,
        file_column_width: f32,
    ) -> Div {
        if self.diff_edit_active() {
            div()
                .flex()
                .flex_row()
                .flex_1()
                .min_h_0()
                .child(diff_edit_view(self, t, cx))
        } else {
            let (header, panel) = change_header(self, t, window, cx)
                .map_or((None, None), |change| (Some(change.header), change.panel));
            let mut columns = div().flex().flex_row().flex_1().min_h_0();
            if self.shows_file_column(cx) {
                columns = columns
                    .child(file_column_wrapper(self, file_column_width, cx))
                    .child(resize_handle(DragTarget::FileColumn, t, cx));
            }
            columns = columns.child(
                div()
                    .id("diff-pane-focus")
                    .debug_selector(|| "diff-pane-focus".to_owned())
                    .focusable()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        self.history_preview(window, t, cx)
                            .unwrap_or_else(|| detail_pane(self, t, window, cx)),
                    ),
            );
            div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                // Keeps the panel's shadow off the sidebar and toolbar.
                .when(panel.is_some(), |el| el.overflow_hidden())
                .children(header)
                .child(columns)
                .children(panel)
        }
    }

    fn picker_overlays(
        &mut self,
        window: &mut Window,
        cx: &mut Context<RepoWindow>,
        t: &Theme,
    ) -> [Option<AnyElement>; 4] {
        let graph = &self.vm.read(cx).graph;
        let picker_ime_focus = if self.modal_overlay_open() {
            None
        } else {
            window.focused(cx)
        };
        let repo_switcher_overlay = self.overlays.repo_switcher.as_ref().and_then(|state| {
            let button = self.overlays.repo_switcher_bounds.slot(state.scope).get()?;
            Some(render_repo_switcher(
                state,
                button,
                &graph.workspaces,
                t,
                &cx.entity(),
                picker_ime_focus.clone(),
            ))
        });
        let bookmark_picker_overlay = render_bookmark_picker(
            &self.overlays,
            &graph.bookmarks,
            t,
            &cx.entity(),
            picker_ime_focus.clone(),
        );
        let revset_popup_overlay = self
            .overlays
            .revset_popup
            .as_ref()
            .zip(self.revset.bar_bounds.get())
            .map(|(state, bar)| {
                render_revset_popup(
                    state,
                    &self.vm.read(cx).revset_filter,
                    self.revset_popup_completions(cx),
                    self.revset_suggestions(cx),
                    bar,
                    t,
                    &cx.entity(),
                )
            });
        let revset_completions_overlay = self
            .revset
            .completions
            .as_ref()
            .zip(self.revset.bar_bounds.get())
            .map(|(state, bar)| render_revset_completions(state, bar, t, &cx.entity()));
        [
            repo_switcher_overlay,
            bookmark_picker_overlay,
            revset_completions_overlay,
            revset_popup_overlay,
        ]
    }

    fn toolbar_state(&self, cx: &App) -> (ToolbarRepo, ToolbarActivity) {
        let vm = self.vm.read(cx);
        let tabbed = self.shows_tab_strip(cx);
        let workspace = if tabbed {
            vm.current_workspace_name()
        } else {
            vm.current_workspace_label()
        };
        let toolbar_repo = ToolbarRepo {
            path: vm.repo_path.clone(),
            name: (!tabbed || workspace.is_none()).then(|| vm.repository_name()),
            workspace: workspace.map(|name| name.to_owned().into()),
        };
        let is_fetching = self.sync_activity.is_fetching();
        let has_remote_updates = config::current(cx).features.check_remote_updates
            && !vm.remote_updates.is_empty()
            && !is_fetching;
        let mut pull_status = Vec::new();
        if has_remote_updates {
            pull_status.push(jayjay_i18n::repo::changed_on_remote(
                &vm.remote_updates.join(", "),
            ));
        }
        if let Some(fetched) = vm.last_fetched_at {
            pull_status.push(jayjay_i18n::repo::last_fetched(&format_relative(fetched)));
        }
        let activity = ToolbarActivity {
            read_only: vm.repo.as_ref().is_some_and(|repo| repo.is_read_only()),
            is_refreshing: vm.loading.refresh_indicator,
            refresh: vm.refresh_mode(),
            is_fetching,
            is_pushing: self.sync_activity.is_pushing(),
            pull_status,
            has_remote_updates,
        };
        (toolbar_repo, activity)
    }

    fn sync_before_render(&mut self, window: &mut Window, cx: &mut Context<RepoWindow>) {
        // The hidden sidebar's inputs unmount but would keep key focus and swallow typing.
        if self.layout.sidebar_hidden
            && self
                .focused_text_input(window, cx)
                .is_some_and(FocusStop::is_in_sidebar)
        {
            self.focus_handle.focus(window, cx);
        }
        self.layout.viewport_width = f32::from(window.viewport_size().width);
        self.open_revealed_context_menu(window, cx);
        self.selected_change_bounds.set(None);
        self.selected_file_bounds.set(None);
        self.sync_revset_editor(window, cx);
        self.sync_keyboard_focus(window, cx);
        self.sync_refresh_gate(cx);
        self.sync_file_column_pane(cx);
        self.sync_operation_log(window, cx);
        self.sync_changes_focus(window, cx);
        self.sync_diff_edit_change(cx);
        self.sync_editors(cx);
        // Cheap unless a note-affecting write happened (a single `stat` + small `Vec` compare); see `sync_review_notes`'s docs for why this can't just be a `mutate()`-only refresh.
        self.sync_review_notes(cx);
        self.sync_diff_stack(cx);
    }
}
