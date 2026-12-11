use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use gpui::{
    AnyWindowHandle, App, Context, Entity, Global, Point, Task, TitlebarOptions, Window,
    WindowHandle, WindowOptions, px,
};
use jayjay_core::repositories::normalize_repository_path;

use crate::app::config::{self, AppConfigStore};
use crate::app::open_window_task;
use crate::app::repositories::{StoreHandle, repository_name};
use crate::repo::view_model::RepoViewModel;
use crate::windows::repo_list::RepoListWindow;

use super::view::RepoWindow;

type OnOpen = Box<dyn FnOnce(&mut RepoWindow, &mut Context<RepoWindow>)>;

/// Window creation is asynchronous, so a repeated request joins the window already being opened for that path.
#[derive(Default)]
struct OpeningRepoWindows(HashMap<PathBuf, Vec<OnOpen>>);

impl Global for OpeningRepoWindows {}

pub fn open_repo_window(path: PathBuf, cx: &mut App) {
    open_repo_window_then(path, |_, _| {}, cx);
}

pub(super) fn open_repo_window_then(
    path: PathBuf,
    on_open: impl FnOnce(&mut RepoWindow, &mut Context<RepoWindow>) + 'static,
    cx: &mut App,
) {
    let path = jayjay_core::enclosing_workspace_root(&path)
        .unwrap_or_else(|| normalize_repository_path(&path));
    if let Some(handle) = activate_normalized_repo_window(&path, cx) {
        RepoListWindow::close(cx);
        let _ = handle.update(cx, |view, _, cx| on_open(view, cx));
        return;
    }
    let waiting = cx
        .default_global::<OpeningRepoWindows>()
        .0
        .entry(path.clone())
        .or_default();
    waiting.push(Box::new(on_open));
    if waiting.len() > 1 {
        return;
    }
    let open = RepoWindow::open(path.clone(), cx);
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
                    let _ = handle.update(cx, |view, _, cx| {
                        for on_open in waiting {
                            on_open(view, cx);
                        }
                    });
                }
                Err(error) => log::error!("failed to open repo window: {error}"),
            }
        });
    })
    .detach();
}

impl RepoWindow {
    pub(crate) fn open(path: PathBuf, cx: &mut App) -> Task<gpui::Result<WindowHandle<Self>>> {
        let bounds = config::current(cx).window.window_bounds(cx);
        open_window_task(
            WindowOptions {
                window_bounds: Some(bounds),
                titlebar: Some(TitlebarOptions {
                    title: Some(window_title(&repository_name(&path.to_string_lossy())).into()),
                    appears_transparent: true,
                    traffic_light_position: Some(Point {
                        x: px(crate::platform::REPO_TRAFFIC_LIGHTS.0),
                        y: px(crate::platform::REPO_TRAFFIC_LIGHTS.1),
                    }),
                }),
                ..crate::app::window_options()
            },
            move |_, cx| {
                cx.observe_global::<AppConfigStore>(|_, cx| cx.notify())
                    .detach();
                cx.observe_global::<StoreHandle>(|_, cx| cx.notify())
                    .detach();
                let mut view = Self::new(path, cx);
                view.boot(cx);
                view
            },
            |view, window, cx| {
                view.attach_to_window(window, cx);
                window.on_window_should_close(cx, |window, cx| {
                    remember_window_bounds(window, cx);
                    RepoListWindow::open_if_last_repo_window(cx);
                    true
                });
            },
            cx,
        )
    }
}

pub(crate) fn remember_window_bounds(window: &Window, cx: &mut App) {
    let bounds = window.window_bounds();
    config::update(cx, move |c| c.window = bounds.into());
}

/// Quit closes windows without their close hooks, so the frontmost repo window saves its bounds first.
pub(crate) fn remember_frontmost_repo_window_bounds(cx: &mut App) {
    let repo_window = cx
        .active_window()
        .and_then(|handle| handle.downcast::<RepoWindow>())
        .or_else(|| {
            cx.windows()
                .into_iter()
                .find_map(|handle| handle.downcast::<RepoWindow>())
        });
    if let Some(handle) = repo_window {
        let _ = handle.update(cx, |_, window, cx| remember_window_bounds(window, cx));
    }
}

pub(super) fn window_title(name: &str) -> String {
    if name.is_empty() {
        "JayJay".to_owned()
    } else {
        format!("JayJay — {name}")
    }
}

pub(super) fn focus_repo_window(view: &Entity<RepoWindow>, cx: &mut App) {
    let window = cx
        .windows()
        .into_iter()
        .filter_map(|handle| handle.downcast::<RepoWindow>())
        .find(|handle| handle.entity(cx).is_ok_and(|root| &root == view));
    if let Some(window) = window {
        let _ = window.update(cx, |view, window, cx| {
            window.focus(&view.focus_handle, cx);
        });
    }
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

pub(super) fn repo_windows_at(normalized: &Path, cx: &App) -> Vec<WindowHandle<RepoWindow>> {
    cx.windows()
        .into_iter()
        .filter_map(|handle| {
            let handle = handle.downcast::<RepoWindow>()?;
            let view = handle.read(cx).ok()?;
            let open_path = PathBuf::from(view.vm.read(cx).repo_path.as_ref());
            (normalize_repository_path(&open_path) == normalized).then_some(handle)
        })
        .collect()
}

fn activate_normalized_repo_window(
    normalized: &Path,
    cx: &mut App,
) -> Option<WindowHandle<RepoWindow>> {
    let handle = repo_windows_at(normalized, cx).into_iter().next()?;
    let _ = handle.update(cx, |view, window, cx| {
        if view.vm.read(cx).repo.is_some() {
            config::update(cx, |config| config.record_opened_repo(normalized));
        }
        window.activate_window();
        window.focus(&view.focus_handle, cx);
    });
    Some(handle)
}

pub(crate) fn close_repo_window_at(path: &Path, cx: &mut App) {
    let normalized = normalize_repository_path(path);
    for handle in repo_windows_at(&normalized, cx) {
        let _ = handle.update(cx, |_, window, _| window.remove_window());
    }
}

pub(super) struct OpenRepoRow {
    pub path: String,
    pub name: String,
}

pub(super) fn open_repo_rows(
    current_window: AnyWindowHandle,
    current: &RepoViewModel,
    cx: &App,
) -> Vec<OpenRepoRow> {
    let mut seen = HashSet::new();
    std::iter::once(current)
        .chain(repo_window_models(Some(current_window), cx))
        .filter(|vm| seen.insert(vm.repo_path.clone()))
        .map(|vm| OpenRepoRow {
            path: vm.repo_path.to_string(),
            name: vm.window_title(),
        })
        .collect()
}

pub(crate) fn repo_window_paths(except: Option<AnyWindowHandle>, cx: &App) -> Vec<String> {
    repo_window_models(except, cx)
        .map(|vm| vm.repo_path.to_string())
        .collect()
}

/// Skip the window being updated: reading its own view from inside that update would fail.
fn repo_window_models(
    except: Option<AnyWindowHandle>,
    cx: &App,
) -> impl Iterator<Item = &RepoViewModel> {
    cx.windows()
        .into_iter()
        .filter(move |handle| Some(*handle) != except)
        .filter_map(move |handle| {
            let view = handle.downcast::<RepoWindow>()?.read(cx).ok()?;
            Some(view.vm.read(cx))
        })
}
