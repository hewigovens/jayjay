use gpui::{Context, Div, InteractiveElement, ParentElement, Styled, Window, div, rgb};

use super::super::{RepoModal, RepoWindow};
use crate::app::actions::{
    CopyDiffSelection, DiffEditCollapseAll, DiffEditExpandAll, FilterByRevset,
    ForgetStaleBookmarks, GitFetchOrigin, GitPushDefault, GoBackFromDefinition, GoToDefinition,
    NewWorkspace, NewWorkspaceFromPullRequest, OpenAbout, OpenBookmarkManager, OpenCommandPalette,
    OpenFind, OpenOverview, OpenRemoteRepository, OpenRepoInEditor, OpenRepoInTerminal,
    OpenSettings, ReconnectSsh, RedoOperation, Refresh, RestoreSelectedOperation, SaveFileEditor,
    SaveNoteComposer, ShowRepoInFileManager, ToggleOperationLog, ToggleReviewMode, ToggleSidebar,
    ToggleStatusBar, UndoOperation,
};
use crate::app::theme::Theme;
use crate::platform::append_menu_bar;
use crate::repo::tabs::tab_strip;
use crate::repo::view_model::OperationStep;
use crate::ui::pane_drag::TrackPaneDrag;
use crate::ui::text_area::Newline;
use crate::windows::command_palette::CommandPalette;
use crate::windows::repo_list::RepoListWindow;
use crate::windows::settings::{SettingsSection, SettingsView};

impl RepoWindow {
    pub(super) fn render_root(&self, t: &Theme, window: &Window, cx: &mut Context<Self>) -> Div {
        let mut root = div()
            .font_family(crate::app::fonts::interface())
            .track_focus(&self.focus_handle)
            .key_context(if self.diff_edit_active() {
                "RepoWindow DiffEditor"
            } else {
                "RepoWindow"
            });
        root = Self::bind_repo_actions(root, cx)
            // Scoped to the note composer's own "NoteComposer" key context (see `render/overlays.rs`), so this is a no-op whenever it can't actually fire.
            .on_action(cx.listener(|view, _: &SaveNoteComposer, _, cx| {
                view.submit_text_modal(cx);
            }))
            .on_action(cx.listener(|view, _: &Newline, _, cx| {
                if view.has_pr_import_modal() {
                    view.submit_pr_import(cx);
                } else if view
                    .text_modal()
                    .is_some_and(|modal| modal.action.submits_on_enter())
                {
                    view.submit_text_modal(cx);
                }
            }))
            .on_action(cx.listener(|view, _: &SaveFileEditor, _, cx| {
                view.save_file_editor(cx);
            }))
            .on_action(cx.listener(
                |view, _: &crate::app::actions::SubmitStackedPr, _, cx| {
                    view.submit_stacked_pr(cx);
                },
            ))
            .on_action(cx.listener(|view, _: &DiffEditExpandAll, _, cx| {
                if view.diff_edit_active() {
                    view.expand_all_diff_edit(cx);
                }
            }))
            .on_action(cx.listener(|view, _: &DiffEditCollapseAll, _, cx| {
                if view.diff_edit_active() {
                    view.collapse_all_diff_edit(cx);
                }
            }))
            // Capture phase: Tab and an open menu bar menu's keys must win over a focused text input's own key handler.
            .capture_key_down(cx.listener(|view, ev: &gpui::KeyDownEvent, window, cx| {
                if view.handle_app_menu_key(&ev.keystroke, window, cx)
                    || view.handle_keyboard_focus_key(ev, window, cx)
                {
                    cx.stop_propagation();
                }
            }))
            .on_key_down(cx.listener(|view, ev: &gpui::KeyDownEvent, window, cx| {
                if view.handle_context_menu_key(&ev.keystroke, cx)
                    || view.handle_rating_prompt_key(ev, cx)
                {
                    return;
                }
                if view.handle_revset_popup_key(ev, cx)
                    || view.handle_bookmark_picker_key(ev, cx)
                    || view.handle_repo_switcher_key(ev, cx)
                    || view.handle_move_picker_key(ev, cx)
                    || view.handle_symbol_panel_key(ev, cx)
                {
                    return;
                }
                if view.handle_stacked_pr_key(ev, cx)
                    || matches!(view.modal, Some(RepoModal::Converge(_))) {
                    return;
                }
                if view.is_text_input_focused(window, cx) {
                    return;
                }
                if view.handle_find_key(ev, cx) {
                    return;
                }
                if view.operation_log.is_focused(window, cx) {
                    return;
                }
                if view.handle_context_menu_opener(ev, window, cx) {
                    cx.stop_propagation();
                    return;
                }
                view.handle_nav_key(ev, cx);
            }))
            .on_modifiers_changed(cx.listener(
                |view, ev: &gpui::ModifiersChangedEvent, _, cx| {
                    view.set_symbol_linking(ev.modifiers.secondary(cx), cx);
                },
            ))
            .track_pane_drag(
                self.layout.drag.is_some(),
                RepoWindow::drag_to,
                RepoWindow::end_drag,
                cx,
            )
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(t.detail_bg))
            .text_color(rgb(t.fg));
        root = Self::change_shortcuts(root, cx);
        root = self.converge_actions(root, cx);

        if let Some(RepoModal::StackedPr(state)) = &self.modal {
            root = root.key_context(if state.active_input.is_some() {
                "StackedPrPanel StackedPrInput"
            } else {
                "StackedPrPanel"
            });
        }

        if let Some(host) = self.tab_host().filter(|host| host.read(cx).shows_strip(cx)) {
            return root.child(tab_strip(self, &host, t, window, cx));
        }
        append_menu_bar(root, self, t, window, cx)
    }

    fn bind_repo_actions(root: Div, cx: &Context<Self>) -> Div {
        root.on_action(cx.listener(|_, _: &OpenSettings, _, cx| SettingsView::open(cx)))
            .on_action(cx.listener(|_, _: &OpenAbout, _, cx| {
                SettingsView::open_section(SettingsSection::About, cx);
            }))
            .on_action(cx.listener(|view, _: &OpenCommandPalette, _, cx| {
                let repo_path = view.vm.read(cx).repo_path.clone();
                let repo_window = cx.entity();
                // The palette reads this window's workspaces, which panics while this listener still holds it.
                cx.defer(move |cx| CommandPalette::open(repo_path, Some(repo_window), cx));
            }))
            .on_action(cx.listener(|view, _: &OpenFind, _, cx| view.open_find(cx)))
            .on_action(cx.listener(|view, _: &GoToDefinition, _, cx| view.go_to_definition(cx)))
            .on_action(cx.listener(|view, _: &GoBackFromDefinition, _, cx| {
                if !view.go_back_from_definition(cx) {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|view, _: &OpenBookmarkManager, _, cx| {
                view.open_bookmark_manager(cx);
            }))
            .on_action(cx.listener(|view, _: &OpenOverview, _, cx| view.open_overview(cx)))
            .on_action(cx.listener(|view, _: &NewWorkspace, _, cx| {
                view.open_create_workspace(cx);
            }))
            .on_action(cx.listener(|view, _: &NewWorkspaceFromPullRequest, _, cx| {
                view.open_pr_import(cx);
            }))
            .on_action(cx.listener(|view, _: &FilterByRevset, window, cx| {
                view.begin_revset_edit(window, cx);
            }))
            .on_action(cx.listener(|view, _: &ToggleOperationLog, _, cx| {
                view.toggle_operation_log(cx);
            }))
            .on_action(cx.listener(|view, _: &RestoreSelectedOperation, _, cx| {
                if let Some(operation) = view.selected_restorable_operation(cx) {
                    view.restore_operation(operation, cx);
                }
            }))
            .on_action(cx.listener(|view, _: &UndoOperation, window, cx| {
                view.operation_step_action(OperationStep::Undo, window, cx);
            }))
            .on_action(cx.listener(|view, _: &RedoOperation, window, cx| {
                view.operation_step_action(OperationStep::Redo, window, cx);
            }))
            .on_action(cx.listener(|view, _: &OpenRepoInEditor, _, cx| {
                view.open_repo_in_editor(cx);
            }))
            .on_action(cx.listener(|view, _: &OpenRepoInTerminal, _, cx| {
                view.open_repo_in_terminal(cx);
            }))
            .on_action(cx.listener(|view, _: &ShowRepoInFileManager, _, cx| {
                view.show_repo_in_file_manager(cx);
            }))
            .on_action(cx.listener(|view, _: &ToggleReviewMode, _, cx| {
                view.toggle_review_mode(cx);
            }))
            .on_action(cx.listener(|view, _: &ToggleSidebar, _, cx| {
                view.toggle_sidebar(cx);
            }))
            .on_action(cx.listener(|_, _: &ToggleStatusBar, _, cx| {
                crate::app::config::update(cx, |c| c.layout.show_status_bar ^= true);
            }))
            .on_action(cx.listener(|view, _: &OpenRemoteRepository, _, cx| {
                view.open_remote_repository(cx);
            }))
            .on_action(cx.listener(|view, _: &GitFetchOrigin, _, cx| {
                view.git_fetch(cx);
            }))
            .on_action(cx.listener(|view, _: &GitPushDefault, _, cx| {
                view.git_push_default(cx);
            }))
            .on_action(cx.listener(|view, _: &ForgetStaleBookmarks, _, cx| {
                view.forget_stale_bookmarks(cx);
            }))
            .on_action(cx.listener(|view, _: &ReconnectSsh, _, cx| view.reconnect_ssh(cx)))
            .on_action(
                cx.listener(|view, _: &CopyDiffSelection, _, cx| view.copy_diff_selection(cx)),
            )
            .on_action(
                cx.listener(|view, _: &crate::app::actions::Dismiss, window, cx| {
                    if !cx.stop_active_drag(window) && !view.release_focused_control(window, cx) {
                        view.dismiss_overlay(window, cx);
                    }
                }),
            )
            .on_action(
                cx.listener(|view, _: &crate::app::actions::CloseWindow, window, cx| {
                    if view.dismiss_overlay(window, cx) {
                        return;
                    }
                    if view.tabs.is_some() {
                        cx.propagate();
                    } else {
                        crate::repo::window::remember_window_bounds(window, cx);
                        RepoListWindow::open_if_last_repo_window(cx);
                        window.remove_window();
                    }
                }),
            )
            .on_action(cx.listener(|view, _: &Refresh, _, cx| {
                view.vm.update(cx, |vm, cx| vm.run_refresh(cx));
            }))
    }
}
