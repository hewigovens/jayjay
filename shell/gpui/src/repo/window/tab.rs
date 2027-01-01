use std::collections::HashSet;
use std::path::{Path, PathBuf};

use gpui::{App, Context, Entity, Window};
use jayjay_core::repositories::normalize_repository_path;

use super::RepoWindow;
use super::control::unix_millis_now;
use super::open::open_repo_rows;
use crate::app::config;
use crate::app::menus::prompt_open_repository;
use crate::app::repositories::repository_name;
use crate::app::theme::Theme;
use crate::platform::{TOOLBAR_HEIGHT, menu_bar_height};
use crate::repo::tabs::{RepoTabs, TAB_STRIP_HEIGHT, TabCommand, TabIdentity};
use crate::repo::window::context_menu::{ContextAction, ContextMenuItem};
use crate::ui::icons::glyph;
use crate::windows::clone_repository::CloneRepositoryView;
use crate::windows::open_remote_repository::OpenRemoteRepositoryView;
use crate::windows::repo_list::RepoListWindow;

const RECENT_LIMIT: usize = 8;

impl RepoWindow {
    /// The repository view of `window`: its only view, or its active tab.
    pub(crate) fn in_window(window: &Window, cx: &App) -> Option<Entity<Self>> {
        if let Some(view) = window.root::<Self>().flatten() {
            return Some(view);
        }
        let tabs = window.root::<RepoTabs>().flatten()?;
        Some(tabs.read(cx).active_tab().clone())
    }

    pub(crate) fn tab_host(&self) -> Option<Entity<RepoTabs>> {
        self.tabs.as_ref()?.upgrade()
    }

    pub(crate) fn run_tab_command(&self, command: TabCommand, cx: &mut App) {
        if let Some(host) = self.tab_host() {
            RepoTabs::defer(host, command, cx);
        }
    }

    /// Ways to open a repository in a new tab, then the recent ones that are not open.
    pub(crate) fn new_tab_menu(&self, cx: &Context<Self>) -> Vec<ContextMenuItem> {
        let open: HashSet<PathBuf> = open_repo_rows(cx.entity_id(), self.vm.read(cx), cx)
            .iter()
            .map(|row| normalize_repository_path(Path::new(&row.path)))
            .collect();
        let recent = config::current(cx)
            .recent_repos
            .iter()
            .filter(|path| !open.contains(&normalize_repository_path(Path::new(path))))
            .take(RECENT_LIMIT)
            .map(|path| {
                ContextMenuItem::new(
                    repository_name(path),
                    glyph::HISTORY,
                    ContextAction::OpenWorkspaceAt(path.into()),
                )
            })
            .collect::<Vec<_>>();
        let mut items = vec![
            ContextMenuItem::new(
                jayjay_i18n::menu::open_repository_ellipsis(),
                glyph::FOLDER,
                ContextAction::Run(prompt_open_repository),
            ),
            ContextMenuItem::new(
                jayjay_i18n::ssh::open_remote_repository_ellipsis(),
                glyph::GLOBE,
                ContextAction::Run(OpenRemoteRepositoryView::open),
            ),
            ContextMenuItem::new(
                jayjay_i18n::menu::clone_repository_ellipsis(),
                glyph::ARROW_DOWN,
                ContextAction::Run(CloneRepositoryView::open),
            ),
        ];
        if !recent.is_empty() {
            items.push(ContextMenuItem::separator());
            items.extend(recent);
        }
        items.push(ContextMenuItem::separator());
        items.push(ContextMenuItem::new(
            jayjay_i18n::repo::repository_list(),
            glyph::DATABASE,
            ContextAction::Run(RepoListWindow::open),
        ));
        items
    }

    pub(crate) fn shows_tab_strip(&self, cx: &App) -> bool {
        self.tab_host()
            .is_some_and(|host| host.read(cx).shows_strip(cx))
    }

    /// The panes start below the tab strip or menu bar and the toolbar.
    pub(crate) fn pane_height(&self, t: &Theme, window: &Window, cx: &App) -> f32 {
        let top_bar = if self.shows_tab_strip(cx) {
            t.scaled_font_size(TAB_STRIP_HEIGHT)
        } else {
            menu_bar_height(t)
        };
        f32::from(window.viewport_size().height) - top_bar - t.scaled_font_size(TOOLBAR_HEIGHT)
    }

    pub fn repo_path(&self, cx: &App) -> PathBuf {
        PathBuf::from(self.vm.read(cx).repo_path.as_ref())
    }

    pub(crate) fn tab_identity(&self, cx: &App) -> TabIdentity {
        let vm = self.vm.read(cx);
        TabIdentity {
            name: vm.repository_name(),
            root: vm.repo_root_path.clone(),
            path: vm.repo_path.clone(),
            workspace: vm
                .current_workspace_name()
                .map(|name| name.to_owned().into()),
        }
    }

    pub(crate) fn can_edit_alias(&self, cx: &App) -> bool {
        let vm = self.vm.read(cx);
        vm.repo
            .as_ref()
            .is_some_and(|repo| repo.can_edit_repository_alias())
    }

    pub(crate) fn tab_has_conflict(&self, cx: &App) -> bool {
        self.vm
            .read(cx)
            .graph
            .workspaces
            .iter()
            .any(|workspace| workspace.is_current && workspace.has_conflict)
    }

    pub(crate) fn note_activated(&mut self, cx: &mut Context<Self>) {
        self.activated_at = unix_millis_now();
        if !self.sync_activity.is_fetching() {
            self.vm.update(cx, |vm, cx| vm.check_remote_updates(cx));
        }
    }

    pub(crate) fn became_active_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The tab shown before left its own title on the window.
        self.last_window_title.clear();
        // gpui forgets the animations of a tab it stops drawing, so finished ones would play again.
        self.layout.settle_slides();
        self.lane_end_blink = None;
        let focus = self
            .focus_when_left
            .take()
            .and_then(|focus| focus.upgrade())
            .unwrap_or_else(|| self.focus_handle.clone());
        window.focus(&focus, cx);
        self.note_activated(cx);
        cx.notify();
    }

    /// Menus and pickers anchored to this tab close; a prompt or editor stays, and gets its focus back with the tab.
    pub(crate) fn left_active_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_context_menu(cx);
        self.close_app_menu(cx);
        self.close_repo_switcher(cx);
        self.close_bookmark_picker(cx);
        self.focus_when_left = window
            .focused(cx)
            .filter(|focus| self.focus_handle.contains(focus, window))
            .map(|focus| focus.downgrade());
    }
}
