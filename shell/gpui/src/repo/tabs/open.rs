use std::path::PathBuf;

use gpui::{
    App, Context, Entity, Point, Task, TitlebarOptions, Window, WindowHandle, WindowOptions, px,
};

use super::RepoTabs;
use super::registry::OpenRepoTabs;
use super::strip::ROW_HEIGHT;
use crate::app::config;
use crate::app::open_window_task;
use crate::app::repositories::repository_name;
use crate::platform::{REPO_TRAFFIC_LIGHTS, TOOLBAR_HEIGHT};
use crate::repo::window::{RepoWindow, remember_window_bounds, window_title};
use crate::windows::repo_list::RepoListWindow;

impl RepoTabs {
    pub(crate) fn open(path: PathBuf, cx: &mut App) -> Task<gpui::Result<WindowHandle<Self>>> {
        Self::open_window(
            path.clone(),
            move |tabs, window, cx| {
                tabs.add(path, window, cx);
            },
            cx,
        )
    }

    /// Opens a window around a tab of another one; the tab leaves its window only once this one exists.
    pub(super) fn open_moved(
        tab: Entity<RepoWindow>,
        cx: &mut App,
    ) -> Task<gpui::Result<WindowHandle<Self>>> {
        let path = tab.read(cx).repo_path(cx);
        Self::open_window(
            path,
            move |tabs, window, cx| {
                if let Some(source) = tab.read(cx).tab_host() {
                    let source_window = source.read(cx).window();
                    let moved = tab.entity_id();
                    let _ = source_window.update(cx, |_, window, cx| {
                        source.update(cx, |tabs, cx| tabs.discard(moved, window, cx));
                    });
                }
                tabs.insert(tab, window, cx);
            },
            cx,
        )
    }

    fn open_window(
        path: PathBuf,
        first_tab: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut App,
    ) -> Task<gpui::Result<WindowHandle<Self>>> {
        let config = config::current(cx);
        let bounds = config.window.window_bounds(cx);
        let (lights_x, toolbar_lights_y) = REPO_TRAFFIC_LIGHTS;
        // A window that opens with the tab row keeps the lights centred in that shorter row.
        let lights_y = if config.layout.repo_tabs {
            toolbar_lights_y - (TOOLBAR_HEIGHT - ROW_HEIGHT) / 2.
        } else {
            toolbar_lights_y
        };
        open_window_task(
            WindowOptions {
                window_bounds: Some(bounds),
                titlebar: Some(TitlebarOptions {
                    title: Some(window_title(&repository_name(&path.to_string_lossy())).into()),
                    appears_transparent: true,
                    traffic_light_position: Some(Point {
                        x: px(lights_x),
                        y: px(lights_y),
                    }),
                }),
                ..crate::app::window_options()
            },
            move |window, cx| {
                let mut tabs = Self::new(window, cx);
                first_tab(&mut tabs, window, cx);
                tabs
            },
            |_, window, cx| {
                OpenRepoTabs::register(cx.weak_entity(), cx);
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
