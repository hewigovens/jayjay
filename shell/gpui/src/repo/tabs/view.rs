use std::path::{Path, PathBuf};

use gpui::{AnyWindowHandle, App, AppContext, Context, Entity, EntityId, Pixels, TaskExt, Window};

use jayjay_core::repositories::normalize_repository_path;

use super::command::TabCommand;
use crate::app::config::{self, AppConfigStore};
use crate::app::repositories::StoreHandle;
use crate::app::telemetry;
use crate::repo::window::{RepoWindow, open_repo_window, remember_window_bounds};
use crate::ui::primitives::MenuHost;
use crate::windows::repo_list::RepoListWindow;

/// A repository window's root: one repository view per tab, with the active one filling the window.
pub struct RepoTabs {
    tabs: Vec<Entity<RepoWindow>>,
    pub(super) active: usize,
    closed: Vec<PathBuf>,
    dragged: Option<EntityId>,
    window: AnyWindowHandle,
}

impl MenuHost for RepoTabs {
    fn menu_open(&self, cx: &App) -> bool {
        self.active_tab().read(cx).menu_open(cx)
    }
}

impl RepoTabs {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::register_menu_host(cx);
        cx.observe_global::<AppConfigStore>(|_, cx| cx.notify())
            .detach();
        cx.observe_global::<StoreHandle>(|_, cx| cx.notify())
            .detach();
        // Closing a modal or editor drops its focused input; without this the window's key handlers stay deaf until a click.
        cx.on_focus_lost(window, |tabs, window, cx| {
            let focus = tabs.active_tab().read(cx).focus_handle.clone();
            focus.focus(window, cx);
        })
        .detach();
        cx.observe_window_activation(window, |tabs, window, cx| {
            if window.is_window_active() {
                tabs.active_tab()
                    .update(cx, |view, cx| view.note_activated(cx));
                let cfg = config::current(cx);
                if cfg.onboarding.completed {
                    telemetry::maybe_ping(cfg.telemetry.enabled);
                }
            }
        })
        .detach();
        Self {
            tabs: Vec::new(),
            active: 0,
            closed: Vec::new(),
            dragged: None,
            window: window.window_handle(),
        }
    }

    pub fn tabs(&self) -> &[Entity<RepoWindow>] {
        &self.tabs
    }

    pub fn active_tab(&self) -> &Entity<RepoWindow> {
        &self.tabs[self.active]
    }

    pub(crate) fn window(&self) -> AnyWindowHandle {
        self.window
    }

    /// Whether the title row shows tabs; with tabs turned off it stays a menu bar until a second tab opens.
    pub(crate) fn shows_strip(&self, cx: &App) -> bool {
        self.tabs.len() > 1 || config::current(cx).layout.repo_tabs
    }

    fn position(&self, tab: EntityId) -> Option<usize> {
        self.tabs.iter().position(|view| view.entity_id() == tab)
    }

    pub(crate) fn add(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<RepoWindow> {
        self.closed.retain(|closed| *closed != path);
        let tab = cx.new(|cx| {
            let mut view = RepoWindow::new(path, cx);
            view.boot(cx);
            view
        });
        self.insert(tab.clone(), window, cx);
        tab
    }

    pub(super) fn insert(
        &mut self,
        tab: Entity<RepoWindow>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let host = cx.weak_entity();
        tab.update(cx, |view, _| view.tabs = Some(host));
        // A tab that moved on to another window is still observed here.
        cx.observe(&tab, |tabs, tab, cx| {
            if tabs.position(tab.entity_id()).is_some() {
                cx.notify();
            }
        })
        .detach();
        if let Some(previous) = self.tabs.get(self.active) {
            previous.update(cx, |view, cx| view.left_active_tab(window, cx));
        }
        self.tabs.push(tab);
        self.show(self.tabs.len() - 1, window, cx);
    }

    pub(crate) fn activate(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix >= self.tabs.len() || ix == self.active {
            return;
        }
        self.tabs[self.active].update(cx, |view, cx| view.left_active_tab(window, cx));
        self.show(ix, window, cx);
    }

    fn show(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.active = ix;
        self.tabs[ix].update(cx, |view, cx| view.became_active_tab(window, cx));
        cx.notify();
    }

    pub(crate) fn activate_relative(
        &mut self,
        offset: isize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let count = self.tabs.len() as isize;
        let next = (self.active as isize + offset).rem_euclid(count);
        self.activate(next as usize, window, cx);
    }

    pub(crate) fn close(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.remove(ix, window, cx) {
            self.closed.push(path);
        }
    }

    /// Closes a tab with no way back: its workspace is gone, or it moved to another window.
    pub(crate) fn discard(&mut self, tab: EntityId, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(ix) = self.position(tab) {
            self.remove(ix, window, cx);
        }
    }

    pub(crate) fn forget_closed(&mut self, normalized: &Path) {
        self.closed
            .retain(|closed| normalize_repository_path(closed) != normalized);
    }

    /// Removing the last tab closes the window instead; otherwise the tab's path comes back.
    fn remove(
        &mut self,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<PathBuf> {
        if self.tabs.len() == 1 {
            remember_window_bounds(window, cx);
            RepoListWindow::open_if_last_repo_window(cx);
            window.remove_window();
            return None;
        }
        let path = self.tabs.remove(ix).read(cx).repo_path(cx);
        if ix == self.active {
            self.show(ix.min(self.tabs.len() - 1), window, cx);
        } else {
            // The tab that stays active keeps its focus.
            self.active -= usize::from(ix < self.active);
            cx.notify();
        }
        Some(path)
    }

    pub(crate) fn close_others(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let was_active = ix == self.active;
        let kept = self.tabs.remove(ix);
        for closed in std::mem::replace(&mut self.tabs, vec![kept]) {
            self.closed.push(closed.read(cx).repo_path(cx));
        }
        if was_active {
            self.active = 0;
            cx.notify();
        } else {
            self.show(0, window, cx);
        }
    }

    /// Goes through the shared open path, so a repository open in another window is shown there.
    pub(crate) fn reopen_closed(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = self.closed.pop() {
            open_repo_window(path, cx);
        }
    }

    pub(crate) fn dragged(&self) -> Option<EntityId> {
        self.dragged
    }

    pub(crate) fn begin_drag(&mut self, tab: EntityId, cx: &mut Context<Self>) {
        self.dragged = Some(tab);
        cx.notify();
    }

    pub(crate) fn end_drag(&mut self, cx: &mut Context<Self>) {
        if self.dragged.take().is_some() {
            cx.notify();
        }
    }

    /// Moves the dragged tab into `target`'s place once the pointer is past that tab's middle, so tabs of unequal width do not swap back and forth.
    pub(crate) fn drag_over(
        &mut self,
        target: EntityId,
        pointer: Pixels,
        middle: Pixels,
        cx: &mut Context<Self>,
    ) {
        let (Some(from), Some(to)) = (
            self.dragged.and_then(|tab| self.position(tab)),
            self.position(target),
        ) else {
            return;
        };
        if (from < to && pointer > middle) || (from > to && pointer < middle) {
            let active = self.active_tab().entity_id();
            let tab = self.tabs.remove(from);
            self.tabs.insert(to, tab);
            self.active = self.position(active).unwrap_or_default();
            cx.notify();
        }
    }

    pub(crate) fn run(&mut self, command: TabCommand, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.position(command.tab()) else {
            return;
        };
        match command {
            TabCommand::Activate(_) => self.activate(ix, window, cx),
            TabCommand::Close(_) => self.close(ix, window, cx),
            TabCommand::CloseOthers(_) => self.close_others(ix, window, cx),
            TabCommand::OpenInTerminal(_) => {
                self.tabs[ix].update(cx, |view, cx| view.open_repo_in_terminal(cx));
            }
            TabCommand::ShowInFileManager(_) => {
                self.tabs[ix].update(cx, |view, cx| view.show_repo_in_file_manager(cx));
            }
            TabCommand::EditAlias(_) => {
                self.activate(ix, window, cx);
                self.tabs[ix].update(cx, |view, cx| view.open_repository_alias(cx));
            }
            TabCommand::MoveToNewWindow(_) => {
                if self.tabs.len() > 1 {
                    let tab = self.tabs[ix].clone();
                    cx.defer(move |cx| Self::open_moved(tab, cx).detach_and_log_err(cx));
                }
            }
        }
    }

    /// For a tab's own handlers: the tab is still borrowed there, so the command waits for its update to end.
    pub(crate) fn defer(host: Entity<Self>, command: TabCommand, cx: &mut App) {
        cx.defer(move |cx| {
            let window = host.read(cx).window;
            let _ = window.update(cx, |_, window, cx| {
                host.update(cx, |tabs, cx| tabs.run(command, window, cx));
            });
        });
    }
}
