use std::collections::HashSet;
use std::sync::Arc;

use gpui::{
    AnyElement, App, AppContext, ClickEvent, Context, Entity, FocusHandle, Focusable,
    InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, Pixels, Point,
    Render, SharedString, StatefulInteractiveElement, Styled, WeakEntity, Window, div, rgb,
    uniform_list,
};
use jayjay_core::dag::OrderedSelection;
use jayjay_core::diff::FileDiff;
use jayjay_core::{ChangeInfo, DiffHunk, EvologEntry, EvologRow, Repo};

use crate::app::actions::Dismiss;
use crate::app::theme::{Theme, ui_size};
use crate::repo::view_model::RepoViewModel;
use crate::repo::window::HistoryRow;
use crate::ui::loading::loading_status;
use crate::ui::primitives::{
    MenuHost, checkbox_row, no_scrollbar_gutter, placeholder, placeholder_err,
};

mod context_menu;
mod diff;
mod selection;

use context_menu::{EvologContextMenuState, render_context_menu};

pub struct EvologView {
    repo: Arc<Repo>,
    repo_vm: WeakEntity<RepoViewModel>,
    target: ChangeInfo,
    entries: Option<Arc<Vec<EvologEntry>>>,
    error: Option<SharedString>,
    loading: bool,
    restoring: bool,
    pub(crate) hide_snapshots: bool,
    expanded_versions: HashSet<String>,
    selection: OrderedSelection,
    comparison_reversed: bool,
    files: Option<Arc<Vec<DiffHunk>>>,
    selected_file_ix: Option<usize>,
    current_hunk: Option<DiffHunk>,
    current_diff: Option<Arc<FileDiff>>,
    diff_error: Option<SharedString>,
    diff_loading: bool,
    load_generation: u64,
    selection_generation: u64,
    file_generation: u64,
    context_menu: Option<EvologContextMenuState>,
    pub(crate) preferred_path: Option<String>,
    files_expanded: bool,
    focus_handle: FocusHandle,
}

impl EvologView {
    pub(crate) fn target(&self) -> &ChangeInfo {
        &self.target
    }

    pub(crate) fn comparing(&self) -> bool {
        !self.selection.is_empty()
    }

    pub(crate) fn new(
        repo: Arc<Repo>,
        vm: Entity<RepoViewModel>,
        target: ChangeInfo,
        preferred_path: Option<String>,
        hide_snapshots: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut view = Self {
            repo,
            repo_vm: vm.downgrade(),
            target,
            preferred_path,
            files_expanded: false,
            entries: None,
            error: None,
            loading: true,
            restoring: false,
            hide_snapshots,
            expanded_versions: HashSet::new(),
            selection: OrderedSelection::default(),
            comparison_reversed: false,
            files: None,
            selected_file_ix: None,
            current_hunk: None,
            current_diff: None,
            diff_error: None,
            diff_loading: false,
            load_generation: 0,
            selection_generation: 0,
            file_generation: 0,
            context_menu: None,
            focus_handle: cx.focus_handle(),
        };
        view.load(cx);
        view
    }

    pub(crate) fn follow_rewrite(&mut self, target: ChangeInfo, cx: &mut Context<Self>) {
        self.target = target;
        self.load(cx);
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        self.load_generation = self.load_generation.wrapping_add(1);
        let generation = self.load_generation;
        let repo = self.repo.clone();
        let rev = self.target.selection_revision().to_owned();
        cx.spawn(async move |this, cx| {
            let result = cx.background_spawn(async move { repo.evolog(&rev) }).await;
            let _ = this.update(cx, move |view, cx| {
                if view.load_generation != generation {
                    return;
                }
                view.loading = false;
                view.error = None;
                match result {
                    Ok(entries) => view.show_entries(entries, cx),
                    Err(e) => view.error = Some(crate::app::error_text(e)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn open_context_menu(
        &mut self,
        anchor: Point<Pixels>,
        commit_id: String,
        cx: &mut Context<Self>,
    ) {
        self.context_menu = Some(EvologContextMenuState {
            anchor,
            commit_id,
            into_rev: self.target.selection_revision().to_owned(),
            is_immutable: self.target.is_immutable,
        });
        cx.notify();
    }

    fn close_context_menu(&mut self, cx: &mut Context<Self>) {
        if self.context_menu.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn restore_version(&mut self, commit_id: String, cx: &mut Context<Self>) {
        if self.restoring {
            return;
        }
        let rev = self.target.selection_revision().to_owned();
        let Ok(task) = self
            .repo_vm
            .update(cx, |vm, cx| vm.restore_version(rev, commit_id, cx))
        else {
            return;
        };
        self.restoring = true;
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, move |view, cx| {
                view.restoring = false;
                if result.is_ok() {
                    // The restored version now matches the latest one, so its comparison has nothing left to show.
                    view.selection.clear();
                    view.load_interdiff(cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

impl Focusable for EvologView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for EvologView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = crate::app::theme::theme_for_window(window, cx).clone();
        let context_menu = self
            .context_menu
            .as_ref()
            .map(|state| render_context_menu(state, &t, &cx.entity()));
        let hide_snapshots = self.hide_snapshots;
        let body = if self.loading {
            loading_status(jayjay_i18n::evolog::loading_evolution_ellipsis(), &t)
        } else if let Some(err) = self.error.clone() {
            placeholder_err(&err, &t)
        } else if let Some(entries) = self.entries.clone() {
            if entries.is_empty() {
                placeholder(jayjay_i18n::evolog::no_history(), &t)
            } else {
                evolog_body(self, entries, t.clone(), cx)
            }
        } else {
            placeholder(jayjay_i18n::evolog::unable_to_load_history(), &t)
        };

        let mut root = div()
            .font_family(crate::app::fonts::interface())
            .track_focus(&self.focus_handle)
            .key_context("EvologView")
            .on_action(cx.listener(|view, _: &Dismiss, _, cx| {
                if view.context_menu.is_some() {
                    view.close_context_menu(cx);
                } else {
                    cx.propagate();
                }
            }))
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(t.sidebar_bg))
            .text_color(rgb(t.fg))
            .child(
                div()
                    .debug_selector(|| "evolog-header".to_owned())
                    .p(ui_size(8.))
                    .child(snapshot_toggle(hide_snapshots, &t, cx)),
            )
            .child(body);
        if let Some(menu) = context_menu {
            root = root.child(menu);
        }
        root
    }
}

fn snapshot_toggle(hide_snapshots: bool, t: &Theme, cx: &mut Context<EvologView>) -> AnyElement {
    checkbox_row(
        "evolog-hide-snapshots",
        jayjay_i18n::repo::hide_snapshots(),
        hide_snapshots,
        t,
    )
    .on_click(cx.listener(|view, _: &ClickEvent, _, cx| {
        view.set_hide_snapshots(!view.hide_snapshots, cx);
    }))
    .into_any_element()
}

fn evolog_body(
    view: &EvologView,
    entries: Arc<Vec<EvologEntry>>,
    theme: Theme,
    cx: &mut Context<EvologView>,
) -> AnyElement {
    let rows = Arc::new(view.displayed_rows());
    let count = rows.len();
    let selection = view.selection.clone();
    let list = uniform_list(
        "evolog",
        count,
        cx.processor(move |_this, range: std::ops::Range<usize>, _w, cx| {
            range
                .map(|ix| {
                    let row = rows[ix];
                    evolog_row(
                        &entries,
                        row,
                        selection.contains(&entries[row.start as usize].commit_id.id),
                        &theme,
                        cx,
                    )
                })
                .collect()
        }),
    );
    div()
        .flex_1()
        .min_h_0()
        .debug_selector(|| "evolog-entry-list".to_owned())
        .child(no_scrollbar_gutter(list).h_full())
        .into_any_element()
}

fn evolog_row(
    entries: &[EvologEntry],
    row: EvologRow,
    selected: bool,
    t: &Theme,
    cx: &mut Context<EvologView>,
) -> AnyElement {
    let entry = &entries[row.start as usize];
    let commit_for_menu = entry.commit_id.id.clone();
    HistoryRow::version(entry, row)
        .render(selected, None, t, cx)
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |view, event: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                view.open_context_menu(event.position, commit_for_menu.clone(), cx);
            }),
        )
        .on_click(cx.listener(move |view, event: &ClickEvent, window, cx| {
            window.focus(&view.focus_handle, cx);
            view.select_version(row.start as usize, event.modifiers(), cx);
        }))
        .into_any_element()
}

impl MenuHost for EvologView {
    fn menu_open(&self) -> bool {
        self.context_menu.is_some()
    }
}
