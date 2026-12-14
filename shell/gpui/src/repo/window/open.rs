use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use gpui::{AnyWindowHandle, App, Context, Entity, EntityId, Global, Window};
use jayjay_core::repositories::normalize_repository_path;

use crate::app::config;
use crate::repo::tabs::{OpenRepoTabs, RepoTabs, TabCommand};
use crate::repo::view_model::RepoViewModel;
use crate::windows::repo_list::RepoListWindow;

use super::view::RepoWindow;

type OnOpen = Box<dyn FnOnce(&mut RepoWindow, &mut Context<RepoWindow>)>;

/// Window creation is asynchronous, so a repeated request joins the window already being opened for that path.
#[derive(Default)]
struct OpeningRepoWindows(HashMap<PathBuf, Vec<OnOpen>>);

impl Global for OpeningRepoWindows {}

/// Opens the repository as a tab of the frontmost repository window, or in a window of its own when tabs are off.
pub fn open_repo_window(path: PathBuf, cx: &mut App) {
    open_repo_window_then(path, |_, _| {}, cx);
}

pub(super) fn open_repo_window_then(
    path: PathBuf,
    on_open: impl FnOnce(&mut RepoWindow, &mut Context<RepoWindow>) + 'static,
    cx: &mut App,
) {
    let path = normalized_root(&path);
    // A menu item or shortcut asks from inside its window's update, where that window can take no tab.
    cx.defer(move |cx| open_normalized(path, Box::new(on_open), cx));
}

fn normalized_root(path: &Path) -> PathBuf {
    jayjay_core::enclosing_workspace_root(path).unwrap_or_else(|| normalize_repository_path(path))
}

fn open_normalized(path: PathBuf, on_open: OnOpen, cx: &mut App) {
    if let Some(view) = activate_normalized_repo_window(&path, cx) {
        RepoListWindow::close(cx);
        view.update(cx, |view, cx| on_open(view, cx));
        return;
    }
    let opening = &mut cx.default_global::<OpeningRepoWindows>().0;
    if let Some(waiting) = opening.get_mut(&path) {
        waiting.push(on_open);
        return;
    }
    if config::current(cx).layout.repo_tabs
        && let Some(view) = open_tab(&path, cx)
    {
        RepoListWindow::close(cx);
        view.update(cx, |view, cx| on_open(view, cx));
        return;
    }
    cx.global_mut::<OpeningRepoWindows>()
        .0
        .insert(path.clone(), vec![on_open]);
    let open = RepoTabs::open(path.clone(), cx);
    cx.spawn(async move |cx| {
        let opened = open.await;
        cx.update(|cx| {
            let waiting = cx
                .global_mut::<OpeningRepoWindows>()
                .0
                .remove(&path)
                .unwrap_or_default();
            match opened {
                Ok(handle) => {
                    RepoListWindow::close(cx);
                    let _ = handle.update(cx, |tabs, _, cx| {
                        tabs.active_tab().update(cx, |view, cx| {
                            for on_open in waiting {
                                on_open(view, cx);
                            }
                        });
                    });
                }
                Err(error) => log::error!("failed to open repo window: {error}"),
            }
        });
    })
    .detach();
}

fn open_tab(path: &Path, cx: &mut App) -> Option<Entity<RepoWindow>> {
    let host = frontmost_tabs(cx)?;
    let window = host.read(cx).window();
    window
        .update(cx, |_, window, cx| {
            window.activate_window();
            host.update(cx, |tabs, cx| tabs.add(path.to_path_buf(), window, cx))
        })
        .ok()
}

fn frontmost_tabs(cx: &App) -> Option<Entity<RepoTabs>> {
    let hosts = OpenRepoTabs::all(cx);
    let active = cx.active_window();
    hosts
        .iter()
        .find(|host| Some(host.read(cx).window()) == active)
        .cloned()
        .or_else(|| {
            hosts
                .into_iter()
                .max_by_key(|host| host.read(cx).active_tab().read(cx).activated_at)
        })
}

pub(crate) fn is_repo_window(handle: &AnyWindowHandle) -> bool {
    handle.downcast::<RepoTabs>().is_some() || handle.downcast::<RepoWindow>().is_some()
}

pub(crate) fn remember_window_bounds(window: &Window, cx: &mut App) {
    let bounds = window.window_bounds();
    config::update(cx, move |c| c.window = bounds.into());
}

/// Quit closes windows without their close hooks, so the frontmost repo window saves its bounds first.
pub(crate) fn remember_frontmost_repo_window_bounds(cx: &mut App) {
    let repo_window = cx
        .active_window()
        .filter(is_repo_window)
        .or_else(|| cx.windows().into_iter().find(is_repo_window));
    if let Some(handle) = repo_window {
        let _ = handle.update(cx, |_, window, cx| remember_window_bounds(window, cx));
    }
}

pub(crate) fn window_title(name: &str) -> String {
    if name.is_empty() {
        "JayJay".to_owned()
    } else {
        format!("JayJay — {name}")
    }
}

/// Every open repository view: each tab of each repository window.
pub(crate) fn repo_views(cx: &App) -> Vec<Entity<RepoWindow>> {
    let tabbed = OpenRepoTabs::all(cx)
        .into_iter()
        .flat_map(|host| host.read(cx).tabs().to_vec());
    let single = cx
        .windows()
        .into_iter()
        .filter_map(|handle| window_root(handle, cx));
    tabbed.chain(single).collect()
}

/// A view that is its window's root, as tests mount it; `None` while that window is updating, when its root cannot be read.
fn window_root(handle: AnyWindowHandle, cx: &App) -> Option<Entity<RepoWindow>> {
    let handle = handle.downcast::<RepoWindow>()?;
    handle.read(cx).ok()?;
    handle.entity(cx).ok()
}

/// Runs `update` in the view's window, with its tab host when the view is a tab.
fn update_window_of(
    view: &Entity<RepoWindow>,
    cx: &mut App,
    update: impl FnOnce(Option<Entity<RepoTabs>>, &mut Window, &mut App),
) {
    let host = view.read(cx).tab_host();
    let window = match &host {
        Some(host) => Some(host.read(cx).window()),
        None => cx
            .windows()
            .into_iter()
            .find(|handle| window_root(*handle, cx).as_ref() == Some(view)),
    };
    if let Some(window) = window {
        let _ = window.update(cx, |_, window, cx| update(host, window, cx));
    }
}

/// Brings the view's window forward and, in a tabbed window, its tab.
fn show_view(view: &Entity<RepoWindow>, cx: &mut App) {
    update_window_of(view, cx, |host, window, cx| {
        window.activate_window();
        match host {
            Some(host) => host.update(cx, |tabs, cx| {
                tabs.run(TabCommand::Activate(view.entity_id()), window, cx);
            }),
            None => {
                let focus = view.read(cx).focus_handle.clone();
                window.focus(&focus, cx);
            }
        }
    });
}

pub(super) fn focus_repo_window(view: &Entity<RepoWindow>, cx: &mut App) {
    update_window_of(view, cx, |host, window, cx| {
        if host.is_none_or(|host| host.read(cx).active_tab() == view) {
            let focus = view.read(cx).focus_handle.clone();
            window.focus(&focus, cx);
        }
    });
}

pub(crate) fn activate_repo_window(path: &Path, cx: &mut App) -> bool {
    let normalized = normalize_repository_path(path);
    activate_normalized_repo_window(&normalized, cx).is_some()
        || cx
            .default_global::<OpeningRepoWindows>()
            .0
            .contains_key(&normalized)
}

pub(crate) fn reveal_in_repo_window(
    path: &Path,
    head_change_id: String,
    select_commit_id: String,
    cx: &mut App,
) {
    open_repo_window_then(
        path.to_path_buf(),
        |view, cx| view.reveal_ancestors(head_change_id, select_commit_id, cx),
        cx,
    );
}

pub(super) fn repo_views_at(normalized: &Path, cx: &App) -> Vec<Entity<RepoWindow>> {
    repo_views(cx)
        .into_iter()
        .filter(|view| normalize_repository_path(&view.read(cx).repo_path(cx)) == normalized)
        .collect()
}

fn activate_normalized_repo_window(normalized: &Path, cx: &mut App) -> Option<Entity<RepoWindow>> {
    let view = repo_views_at(normalized, cx).into_iter().next()?;
    if view.read(cx).vm.read(cx).repo.is_some() {
        config::update(cx, |config| config.record_opened_repo(normalized));
    }
    show_view(&view, cx);
    Some(view)
}

/// For a workspace that is gone: closes its views and takes it out of every window's reopen history.
pub(crate) fn close_repo_window_at(path: &Path, cx: &mut App) {
    let normalized = normalize_repository_path(path);
    for view in repo_views_at(&normalized, cx) {
        update_window_of(&view, cx, |host, window, cx| match host {
            Some(host) => host.update(cx, |tabs, cx| {
                tabs.discard(view.entity_id(), window, cx);
            }),
            None => window.remove_window(),
        });
    }
    for host in OpenRepoTabs::all(cx) {
        host.update(cx, |tabs, _| tabs.forget_closed(&normalized));
    }
}

pub(super) struct OpenRepoRow {
    pub path: String,
    pub name: String,
}

pub(super) fn open_repo_rows(
    current: EntityId,
    current_vm: &RepoViewModel,
    cx: &App,
) -> Vec<OpenRepoRow> {
    let mut seen = HashSet::new();
    std::iter::once(current_vm)
        .chain(repo_view_models(Some(current), cx))
        .filter(|vm| seen.insert(vm.repo_path.clone()))
        .map(|vm| OpenRepoRow {
            path: vm.repo_path.to_string(),
            name: vm.window_title(),
        })
        .collect()
}

pub(crate) fn repo_window_paths(cx: &App) -> Vec<String> {
    repo_view_models(None, cx)
        .map(|vm| vm.repo_path.to_string())
        .collect()
}

/// Skip the view being updated: reading it from inside its own update would fail.
fn repo_view_models(except: Option<EntityId>, cx: &App) -> impl Iterator<Item = &RepoViewModel> {
    repo_views(cx)
        .into_iter()
        .filter(move |view| Some(view.entity_id()) != except)
        .map(move |view| view.read(cx).vm.read(cx))
}
