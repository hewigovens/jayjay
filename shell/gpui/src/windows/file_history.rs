use std::sync::Arc;

use gpui::{
    App, AppContext, Bounds, Context, Entity, FocusHandle, Focusable, KeyDownEvent, ScrollStrategy,
    SharedString, Size, TitlebarOptions, UniformListScrollHandle, WeakEntity, Window, WindowBounds,
    WindowOptions, px,
};
use jayjay_core::diff::FileDiff;
use jayjay_core::{ChangeInfo, DiffHunk, Repo};

use crate::app::config::AppConfigStore;
use crate::app::theme::{Theme, observe_window_appearance};
use crate::repo::view_model::RepoViewModel;
use crate::repo::window::RepoWindow;
use crate::ui::resizable_pane::ResizablePane;

mod comparison;
mod context_menu;
mod diff;
mod layout;
mod view;

use comparison::{FileHistoryComparison, FileHistoryEndpoint};
use context_menu::FileHistoryMenu;

pub struct FileHistoryView {
    repo: Arc<Repo>,
    parent: WeakEntity<RepoWindow>,
    path: SharedString,
    history: Option<Arc<Vec<ChangeInfo>>>,
    error: Option<SharedString>,
    loading: bool,
    comparison: FileHistoryComparison,
    current_hunk: Option<DiffHunk>,
    current_diff: Option<Arc<FileDiff>>,
    diff_error: Option<SharedString>,
    menu: Option<FileHistoryMenu>,
    history_scroll: UniformListScrollHandle,
    list_layout: ResizablePane,
    focus_handle: FocusHandle,
}

impl FileHistoryView {
    pub(crate) fn open(
        repo: Arc<Repo>,
        path: String,
        parent: Entity<RepoWindow>,
        vm: Entity<RepoViewModel>,
        cx: &mut App,
    ) {
        let bounds = Bounds::centered(
            None,
            Size {
                width: px(1100.),
                height: px(700.),
            },
            cx,
        );
        let title = jayjay_i18n::history::window_title(&path);
        let path_for_view: SharedString = path.into();
        let handle = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some(title.into()),
                        ..Default::default()
                    }),
                    ..crate::app::window_options()
                },
                |window, cx| {
                    cx.new(|cx| {
                        cx.observe_release_in(&vm, window, |_, _, window, _| {
                            window.remove_window()
                        })
                        .detach();
                        cx.observe_global::<AppConfigStore>(|_, cx| cx.notify())
                            .detach();
                        cx.observe_global::<Theme>(|_, cx| cx.notify()).detach();
                        let mut view = Self {
                            repo,
                            parent: parent.downgrade(),
                            path: path_for_view,
                            history: None,
                            error: None,
                            loading: true,
                            comparison: FileHistoryComparison::default(),
                            current_hunk: None,
                            current_diff: None,
                            diff_error: None,
                            menu: None,
                            history_scroll: UniformListScrollHandle::new(),
                            list_layout: Self::list_pane(cx),
                            focus_handle: cx.focus_handle(),
                        };
                        view.load(cx);
                        view
                    })
                },
            )
            .ok();
        if let Some(h) = handle {
            let _ = h.update(cx, |view, window, cx| {
                observe_window_appearance(window, cx);
                let f = view.focus_handle(cx);
                window.focus(&f, cx);
            });
        }
    }

    pub fn comparison_endpoints(&self) -> (Option<String>, Option<String>) {
        (
            self.comparison
                .base()
                .map(|endpoint| endpoint.commit_id.id.clone()),
            self.comparison
                .target()
                .map(|endpoint| endpoint.commit_id.id.clone()),
        )
    }

    pub fn loaded_file_contents(&self) -> Option<(Option<String>, Option<String>)> {
        self.current_hunk
            .as_ref()
            .map(|hunk| (hunk.old.content.clone(), hunk.new.content.clone()))
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let repo = self.repo.clone();
        let path = self.path.to_string();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { repo.file_history(&path) })
                .await;
            let _ = this.update(cx, move |view, cx| {
                view.loading = false;
                match result {
                    Ok(entries) => {
                        view.history = Some(Arc::new(entries));
                        view.select_newest(cx);
                    }
                    Err(e) => view.error = Some(crate::app::error_text(e)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn select_newest(&mut self, cx: &mut Context<Self>) {
        if self.comparison.target().is_some() {
            return;
        }
        let Some(entry) = self
            .history
            .as_ref()
            .and_then(|history| history.first().cloned())
        else {
            return;
        };
        self.select_entry(&entry, cx);
    }

    fn select_entry(&mut self, entry: &ChangeInfo, cx: &mut Context<Self>) {
        let endpoint = FileHistoryEndpoint::from_change(entry);
        if self
            .comparison
            .target()
            .is_some_and(|target| target.commit_id.id == endpoint.commit_id.id)
        {
            return;
        }
        self.comparison.select(endpoint);
        self.refresh_target(cx);
    }

    fn pin_selected(&mut self, cx: &mut Context<Self>) {
        let Some(target) = self.comparison.target().cloned() else {
            return;
        };
        self.pin_endpoint(target, cx);
    }

    fn pin_endpoint(&mut self, endpoint: FileHistoryEndpoint, cx: &mut Context<Self>) {
        self.comparison.pin(endpoint);
        self.refresh_target(cx);
    }

    fn swap_endpoints(&mut self, cx: &mut Context<Self>) {
        if !self.comparison.is_pinned() {
            return;
        }
        self.comparison.swap();
        self.refresh_target(cx);
    }

    fn refresh_target(&mut self, cx: &mut Context<Self>) {
        self.scroll_target_into_view();
        self.load_comparison(cx);
    }

    fn clear_base(&mut self, cx: &mut Context<Self>) {
        if !self.comparison.is_pinned() {
            return;
        }
        self.comparison.clear();
        self.load_comparison(cx);
    }

    fn move_target(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(history) = self.history.clone() else {
            return;
        };
        if history.is_empty() {
            return;
        }
        let current = self
            .comparison
            .target()
            .and_then(|target| {
                history
                    .iter()
                    .position(|entry| entry.commit_id.id == target.commit_id.id)
            })
            .unwrap_or(0);
        let next = current.saturating_add_signed(delta).min(history.len() - 1);
        if self.comparison.target().is_some() && next == current {
            return;
        }
        self.select_entry(&history[next], cx);
    }

    fn reveal_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.selected_entry() else {
            return;
        };
        self.reveal_entry(&entry, window, cx);
    }

    fn reveal_entry(&mut self, entry: &ChangeInfo, window: &mut Window, cx: &mut Context<Self>) {
        let revision = entry.selection_revision().to_owned();
        let _ = self
            .parent
            .update(cx, |view, cx| view.reveal_change_id(&revision, cx));
        window.remove_window();
    }

    fn selected_entry(&self) -> Option<ChangeInfo> {
        let target = self.comparison.target()?;
        self.history
            .as_ref()?
            .iter()
            .find(|entry| entry.commit_id.id == target.commit_id.id)
            .cloned()
    }

    fn scroll_target_into_view(&self) {
        let Some(history) = &self.history else {
            return;
        };
        let Some(target) = self.comparison.target() else {
            return;
        };
        if let Some(ix) = history
            .iter()
            .position(|entry| entry.commit_id.id == target.commit_id.id)
        {
            self.history_scroll
                .scroll_to_item(ix, ScrollStrategy::Nearest);
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus_handle.is_focused(window) || self.menu.is_some() {
            return;
        }
        match event.keystroke.key.as_str() {
            "up" => self.move_target(-1, cx),
            "down" => self.move_target(1, cx),
            "enter" => self.reveal_selected(window, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu.is_some() {
            self.close_menu(cx);
            return;
        }
        if self.comparison.is_pinned() {
            self.clear_base(cx);
            return;
        }
        window.remove_window();
    }
}

impl Focusable for FileHistoryView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
