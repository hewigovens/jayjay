use std::collections::HashSet;
use std::path::{Path, PathBuf};

use gpui::{AnyWindowHandle, Context, KeyDownEvent};

use super::model::{RepoSwitcherAction, RepoSwitcherScope, RepoSwitcherState};
use super::sections::switcher_sections;
use crate::app::repositories;
use crate::repo::window::RepoWindow;
use crate::repo::window::open::open_repo_rows;
use crate::repo::window::picker::{PickerOutcome, PickerQuery, picker_actions};
use crate::ui::input::LineInput;
use crate::windows::repo_list::RepoListWindow;

impl RepoWindow {
    pub(crate) fn open_repo_switcher(
        &mut self,
        scope: RepoSwitcherScope,
        current_window: AnyWindowHandle,
        cx: &mut Context<Self>,
    ) {
        let vm = self.vm.read(cx);
        let current = vm.repo_path.to_string();
        let can_edit_alias = vm
            .repo
            .as_ref()
            .is_some_and(|repo| repo.can_edit_repository_alias());
        let open = open_repo_rows(current_window, vm, cx);
        let open_paths: HashSet<_> = open.iter().map(|row| &row.path).collect();
        let pinned = repositories::current(cx)
            .into_iter()
            .filter(|path| !open_paths.contains(path))
            .collect();
        #[cfg(not(target_os = "macos"))]
        {
            self.app_menu = None;
        }
        self.overlays.context_menu = None;
        self.close_bookmark_picker(cx);
        self.overlays.repo_switcher = Some(RepoSwitcherState {
            scope,
            can_edit_alias,
            current,
            open,
            pinned,
            query: PickerQuery::new(),
        });
        LineInput::show_for_owner(self, cx, Self::repo_switcher_input);
        cx.notify();
    }

    fn repo_switcher_query(view: &mut Self) -> Option<&mut PickerQuery> {
        view.overlays
            .repo_switcher
            .as_mut()
            .map(|state| &mut state.query)
    }

    pub(super) fn repo_switcher_input(view: &mut Self) -> Option<&mut LineInput> {
        Self::repo_switcher_query(view).map(|query| &mut query.input)
    }

    pub(crate) fn close_repo_switcher(&mut self, cx: &mut Context<Self>) {
        if self.overlays.repo_switcher.is_some() {
            LineInput::hide_for_owner(self, cx, Self::repo_switcher_input);
            self.overlays.repo_switcher = None;
            cx.notify();
        }
    }

    pub(super) fn dispatch_repo_switcher(
        &mut self,
        action: RepoSwitcherAction,
        cx: &mut Context<Self>,
    ) {
        self.close_repo_switcher(cx);
        match action {
            RepoSwitcherAction::Activate(path) => {
                if path == self.vm.read(cx).repo_path.as_ref() {
                    return;
                }
                cx.defer(move |cx| {
                    crate::repo::window::open::activate_repo_window(Path::new(&path), cx);
                });
            }
            RepoSwitcherAction::SwitchWorkspace(path) => {
                self.switch_workspace(PathBuf::from(path), cx)
            }
            RepoSwitcherAction::Open(path) => {
                cx.defer(move |cx| {
                    crate::repo::window::open::open_repo_window(PathBuf::from(path), cx);
                });
            }
            RepoSwitcherAction::EditAlias => self.open_repository_alias(cx),
            RepoSwitcherAction::ShowRepositoryList => cx.defer(RepoListWindow::open),
            RepoSwitcherAction::OpenRepository => {
                cx.defer(crate::app::menus::prompt_open_repository);
            }
            RepoSwitcherAction::CloneRepository => {
                cx.defer(crate::windows::clone_repository::CloneRepositoryView::open);
            }
        }
    }

    pub(crate) fn handle_repo_switcher_key(
        &mut self,
        event: &KeyDownEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(outcome) = self.drive_picker(
            event,
            Self::repo_switcher_query,
            Self::repo_switcher_input,
            |view, cx| view.repo_switcher_actions(cx),
            cx,
        ) else {
            return false;
        };
        match outcome {
            PickerOutcome::Handled => {}
            PickerOutcome::Dismiss => self.close_repo_switcher(cx),
            PickerOutcome::Activate(action) => self.dispatch_repo_switcher(action, cx),
        }
        true
    }

    pub(super) fn repo_switcher_query_edited(&mut self, cx: &mut Context<Self>) {
        self.picker_query_edited(
            Self::repo_switcher_query,
            |view, cx| view.repo_switcher_actions(cx),
            cx,
        );
    }

    fn repo_switcher_actions(&self, cx: &gpui::App) -> Vec<(RepoSwitcherAction, usize)> {
        let Some(state) = self.overlays.repo_switcher.as_ref() else {
            return Vec::new();
        };
        let workspaces = self.vm.read(cx).graph.workspaces.clone();
        picker_actions(&switcher_sections(state, &workspaces))
    }
}
