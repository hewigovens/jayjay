use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

mod chrome;
mod context_menu;
mod rows;

use gpui::{
    App, AppContext, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement,
    ListAlignment, ListState, ParentElement, Pixels, Point, Render, SharedString, Styled,
    WeakEntity, Window, div, px, rgb, size,
};
use jayjay_core::compare;
use jayjay_core::{BookmarkInfo, JayResult, Repo};

use crate::app::actions::{CloseWindow, Dismiss};
use crate::app::config::AppConfigStore;
use crate::app::theme::ui_size;
use crate::app::{centered_window_options, open_window};
use crate::repo::view_model::RepoViewModel;
use crate::repo::window::RepoWindow;
use crate::ui::loading::loading_status;
use crate::ui::navigation::{move_focus, tab_direction};
use crate::ui::overlay::{PromptSlots, PromptStyle, TextPrompt};
use crate::ui::popup_menu::PopupMenu;
use crate::ui::primitives::{MenuHost, placeholder, placeholder_err};
use crate::ui::text_area::{Newline, TextArea, TextAreaUpdated};
use chrome::{BookmarkStats, footer, header};
use context_menu::render_context_menu as render_bookmark_context_menu;
use context_menu::{BookmarkContextAction, bookmark_menu_items};
use rows::{Section, bookmark_list};

pub struct BookmarkManagerView {
    repo: Arc<Repo>,
    parent: WeakEntity<RepoWindow>,
    vm: WeakEntity<RepoViewModel>,
    bookmarks: Arc<Vec<BookmarkInfo>>,
    pr_host_name: Option<SharedString>,
    filter: Entity<TextArea>,
    list: ListState,
    show_deleted: bool,
    expanded: HashMap<Section, HashSet<String>>,
    collapsed_matches: HashMap<Section, HashSet<String>>,
    remote_expanded: bool,
    search_open: bool,
    focus_search: bool,
    loading: bool,
    error: Option<SharedString>,
    context_menu: Option<PopupMenu<BookmarkContextAction>>,
    rename: Option<TextPrompt>,
    focus_handle: FocusHandle,
}

impl BookmarkManagerView {
    pub(crate) fn open(parent: Entity<RepoWindow>, vm: Entity<RepoViewModel>, cx: &mut App) {
        let Some(repo) = vm.read(cx).repo.clone() else {
            return;
        };
        let pr_host_name = vm.read(cx).pr_host_name.clone();
        let bookmarks = vm.read(cx).graph.bookmarks.clone();
        open_window(
            centered_window_options(
                jayjay_i18n::menu::bookmark_manager(),
                size(px(600.), px(480.)),
                cx,
            ),
            move |window, cx| {
                Self::register_menu_host(cx);
                cx.observe_release_in(&vm, window, |_, _, window, _| window.remove_window())
                    .detach();
                cx.observe_global::<AppConfigStore>(|_, cx| cx.notify())
                    .detach();
                cx.observe(&vm, |view: &mut Self, vm, cx| {
                    view.bookmarks = vm.read(cx).graph.bookmarks.clone();
                    view.pr_host_name = vm.read(cx).pr_host_name.clone();
                    cx.notify();
                })
                .detach();
                let filter = cx.new(|cx| {
                    TextArea::new("", jayjay_i18n::repo::filter_bookmarks(), false, 32., cx)
                        .tab_stop(true)
                });
                cx.subscribe(&filter, |view: &mut Self, _, _: &TextAreaUpdated, cx| {
                    view.collapsed_matches.clear();
                    cx.notify();
                })
                .detach();
                Self {
                    repo,
                    parent: parent.downgrade(),
                    vm: vm.downgrade(),
                    bookmarks,
                    pr_host_name,
                    filter,
                    list: ListState::new(0, ListAlignment::Top, px(240.)),
                    show_deleted: false,
                    expanded: HashMap::new(),
                    collapsed_matches: HashMap::new(),
                    remote_expanded: true,
                    search_open: false,
                    focus_search: false,
                    loading: false,
                    error: None,
                    context_menu: None,
                    rename: None,
                    focus_handle: cx.focus_handle(),
                }
            },
            |view, window, cx| window.focus(&view.focus_handle, cx),
            cx,
        );
    }

    fn toggled(&mut self, cx: &App) -> &mut HashMap<Section, HashSet<String>> {
        if !self.filter.read(cx).text().trim().is_empty() {
            &mut self.collapsed_matches
        } else {
            &mut self.expanded
        }
    }

    fn toggle_search(&mut self, cx: &mut Context<Self>) {
        self.search_open = !self.search_open;
        self.focus_search = true;
        if !self.search_open {
            self.filter.update(cx, |field, cx| field.clear(cx));
        }
        cx.notify();
    }

    fn run_bookmark_action(
        &mut self,
        write: impl FnOnce(Arc<Repo>) -> JayResult<()> + Send + 'static,
        on_success: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let Ok(task) = self.vm.update(cx, |vm, cx| vm.bookmark_write(write, cx)) else {
            return;
        };
        self.loading = true;
        self.error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, move |view, cx| {
                view.loading = false;
                match result {
                    Ok(()) => on_success(view, cx),
                    Err(error) => view.error = Some(crate::app::error_text(error)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn open_pull_request(&mut self, name: String, cx: &mut Context<Self>) {
        let repo = self.repo.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { repo.pull_request_open_url(&name) })
                .await;
            let _ = this.update(cx, move |view, cx| match result {
                Ok(url) => crate::app::links::open_url(cx, &url),
                Err(error) => {
                    view.error = Some(crate::app::error_text(error));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn reveal(&self, change_id: String, cx: &mut Context<Self>) {
        let _ = self
            .parent
            .update(cx, |view, cx| view.reveal_change_id(&change_id, cx));
    }

    fn show_diff(&self, bookmark: BookmarkInfo, cx: &mut Context<Self>) {
        if bookmark.change_id.is_empty() {
            return;
        }
        let request = compare::BookmarkDiffRequest {
            base: compare::RevsetEndpoint::trunk(),
            head: compare::RevsetEndpoint::for_bookmark(&bookmark),
            head_change_id: bookmark.change_id.id.clone(),
        };
        let compare = request.compare_state();
        let _ = self.parent.update(cx, |view, cx| {
            view.vm.update(cx, |vm, cx| vm.compare_changes(compare, cx));
        });
    }

    fn open_context_menu(
        &mut self,
        anchor: Point<Pixels>,
        bookmark: BookmarkInfo,
        cx: &mut Context<Self>,
    ) {
        self.context_menu = Some(PopupMenu {
            anchor,
            entries: bookmark_menu_items(&bookmark, self.pr_host_name.as_deref()),
        });
        cx.notify();
    }

    fn close_context_menu(&mut self, cx: &mut Context<Self>) {
        if self.context_menu.take().is_some() {
            cx.notify();
        }
    }

    fn open_rename_modal(&mut self, name: String, cx: &mut Context<Self>) {
        self.error = None;
        self.rename = Some(TextPrompt::single_line(
            jayjay_i18n::repo::rename_bookmark(),
            name.clone(),
            name,
            jayjay_i18n::repo::new_name(),
            jayjay_i18n::repo::rename(),
            cx,
        ));
        cx.notify();
    }

    fn close_rename_modal(&mut self, cx: &mut Context<Self>) {
        if self.rename.take().is_some() {
            self.error = None;
            cx.notify();
        }
    }

    fn ready_rename(&self, cx: &App) -> Option<(String, String)> {
        let rename = self.rename.as_ref()?;
        if self.loading {
            return None;
        }
        let new_name = rename.text(cx);
        let new_name = new_name.trim();
        if new_name.is_empty()
            || new_name == rename.subtitle.as_ref()
            || !jayjay_core::is_valid_bookmark_name(new_name)
        {
            return None;
        }
        Some((rename.subtitle.to_string(), new_name.to_string()))
    }

    fn submit_rename(&mut self, cx: &mut Context<Self>) {
        let Some((old_name, new_name)) = self.ready_rename(cx) else {
            return;
        };
        self.run_bookmark_action(
            move |repo| repo.rename_bookmark(&old_name, &new_name),
            |view, cx| view.close_rename_modal(cx),
            cx,
        );
    }

    fn dismiss_overlay(&mut self, cx: &mut Context<Self>) -> bool {
        if self.rename.is_some() {
            self.close_rename_modal(cx);
            true
        } else if self.context_menu.is_some() {
            self.close_context_menu(cx);
            true
        } else {
            false
        }
    }

    fn toggle_deleted(&mut self, cx: &mut Context<Self>) {
        self.show_deleted ^= true;
        cx.notify();
    }

    fn dispatch_context_action(&mut self, action: BookmarkContextAction, cx: &mut Context<Self>) {
        self.context_menu = None;
        match action {
            BookmarkContextAction::Reveal(change_id) => self.reveal(change_id, cx),
            BookmarkContextAction::ShowDiff(bookmark) => self.show_diff(bookmark, cx),
            BookmarkContextAction::Track { name, remote } => self.run_bookmark_action(
                move |repo| repo.track_bookmark(&name, &remote),
                |_, _| {},
                cx,
            ),
            BookmarkContextAction::Push(name) => {
                let _ = self.parent.update(cx, |view, cx| {
                    view.git_push_bookmark(name, cx);
                });
            }
            BookmarkContextAction::Resolve(name) => self.run_bookmark_action(
                move |repo| repo.move_bookmark(&name, "@"),
                |view, cx| {
                    let _ = view.parent.update(cx, |view, cx| view.git_fetch(cx));
                },
                cx,
            ),
            BookmarkContextAction::OpenPullRequest(name) => self.open_pull_request(name, cx),
            BookmarkContextAction::Rename(name) => self.open_rename_modal(name, cx),
            BookmarkContextAction::Delete(name) => {
                self.run_bookmark_action(move |repo| repo.delete_bookmark(&name), |_, _| {}, cx)
            }
            BookmarkContextAction::Forget(name) => {
                self.run_bookmark_action(move |repo| repo.forget_bookmark(&name), |_, _| {}, cx)
            }
        }
        cx.notify();
    }
}

impl Focusable for BookmarkManagerView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for BookmarkManagerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.focus_search) {
            if self.search_open {
                window.focus(&self.filter.focus_handle(cx), cx);
            } else {
                window.focus(&self.focus_handle, cx);
            }
        }
        if let Some(rename) = self.rename.as_mut() {
            rename.take_focus(window, cx);
        }
        let t = crate::app::theme::theme_for_window(window, cx).clone();
        let context_menu_overlay = self
            .context_menu
            .as_ref()
            .map(|state| render_bookmark_context_menu(state, &t, &cx.entity()));
        let can_submit_rename = self.ready_rename(cx).is_some();
        let rename_error = self.error.clone();
        let rename_modal_overlay = self.rename.as_ref().map(|rename| {
            rename.overlay(
                &PromptStyle {
                    input_id: Some("bookmark-rename-input"),
                    primary_enabled: can_submit_rename,
                    ..PromptStyle::new(360., "bookmark-rename-cancel", "bookmark-rename-primary")
                },
                &t,
                cx,
                PromptSlots::new(
                    [],
                    rename_error.map(|message| {
                        div()
                            .id("bookmark-rename-error")
                            .debug_selector(|| "bookmark-rename-error".to_owned())
                            .text_size(ui_size(12.))
                            .text_color(rgb(t.error_fg))
                            .child(message)
                            .into_any_element()
                    }),
                ),
                |view, cx| view.close_rename_modal(cx),
                |view, cx| view.submit_rename(cx),
            )
        });
        let query = self.filter.read(cx).text().trim().to_lowercase();
        let stats = BookmarkStats::from_bookmarks(&self.bookmarks);
        let mut sections = BTreeMap::<Section, Vec<usize>>::new();
        for (index, bookmark) in self.bookmarks.iter().enumerate() {
            if (!self.show_deleted && bookmark.is_deleted)
                || (!query.is_empty() && !bookmark.name.to_lowercase().contains(&query))
            {
                continue;
            }
            sections
                .entry(Section::from(bookmark))
                .or_default()
                .push(index);
        }
        let body = if self.rename.is_none() && self.loading {
            loading_status(jayjay_i18n::repo::loading_bookmarks_ellipsis(), &t)
        } else if self.rename.is_none()
            && let Some(error) = self.error.clone()
        {
            placeholder_err(&error, &t)
        } else if sections.is_empty() {
            placeholder(jayjay_i18n::bookmarks::no_bookmarks_found(), &t)
        } else {
            bookmark_list(self, sections, !query.is_empty(), &t, cx)
        };

        let mut root = div()
            .font_family(crate::app::fonts::interface())
            .track_focus(&self.focus_handle)
            .key_context("BookmarkManagerView")
            .capture_key_down(cx.listener(|view, event: &gpui::KeyDownEvent, window, cx| {
                if view.rename.is_none()
                    && view.context_menu.is_none()
                    && let Some(backward) = tab_direction(event)
                {
                    move_focus(backward, window, cx);
                    cx.stop_propagation();
                }
            }))
            .on_action(cx.listener(|view, _: &CloseWindow, window, cx| {
                if !view.dismiss_overlay(cx) {
                    window.remove_window();
                }
            }))
            .on_action(cx.listener(|view, _: &Dismiss, window, cx| {
                if view.dismiss_overlay(cx) {
                    return;
                }
                if view.search_open {
                    view.toggle_search(cx);
                } else {
                    window.remove_window();
                }
            }))
            .on_action(cx.listener(|view, _: &Newline, _, cx| {
                if view.rename.is_some() {
                    view.submit_rename(cx);
                }
            }))
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(t.detail_bg))
            .text_color(rgb(t.fg))
            .child(header(self, &t, cx))
            .child(body)
            .child(footer(stats, self.show_deleted, &t, cx));
        if let Some(menu) = context_menu_overlay {
            root = root.child(menu);
        }
        if let Some(modal) = rename_modal_overlay {
            root = root.child(modal);
        }
        root
    }
}

impl MenuHost for BookmarkManagerView {
    fn menu_open(&self, _: &App) -> bool {
        self.context_menu.is_some()
    }
}
