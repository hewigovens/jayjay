use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, InteractiveElement, IntoElement, MouseDownEvent,
    ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, Window, div, px, rgb,
    uniform_list,
};
use jayjay_core::dag::GraphCounts;

use super::bisect_row_styles::BisectRowStyles;
use super::bookmark_picker::{bookmarks_header_button, local_bookmark_count};
use super::dag::{DagRowLanes, dag_column};
use super::dag_drag::DagDragSelection;
use super::dag_row::{ChipMenus, ChipRightClick, ChipState, DagDrop, DagRow, dag_row};
use super::{ActivePane, RepoWindow};
use crate::app::fonts::CodeText as _;
use crate::app::theme::{FONT_META, HEADER_HEIGHT, Theme, ui_size};
use crate::repo::window::context_menu::ContextMenuItem;
use crate::ui::icons::{glyph, icon};
use crate::ui::primitives::{
    Enabled as _, HelpTag, button, icon_button, icon_label, no_scrollbar_gutter,
};

pub(super) fn sidebar(
    view: &RepoWindow,
    t: &Theme,
    width: f32,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    let (repo_open, changes, show_load_more, default_revset, bookmarks) = {
        let vm = view.vm.read(cx);
        (
            vm.repo.is_some(),
            vm.graph.changes.clone(),
            vm.error.is_none() && vm.can_load_more && !vm.graph.changes.is_empty(),
            vm.revset_depth().is_some(),
            vm.graph.bookmarks.clone(),
        )
    };
    let change_count = changes.len();
    let counts = GraphCounts::new(changes.iter());

    let body: AnyElement = if !repo_open {
        div().into_any_element()
    } else if changes.is_empty() {
        div()
            .flex()
            .size_full()
            .items_center()
            .justify_center()
            .text_color(rgb(t.fg_dim))
            .child(if default_revset {
                jayjay_i18n::repo::no_changes_in_default_revset()
            } else {
                jayjay_i18n::repo::no_changes_match_this_revset()
            })
            .into_any_element()
    } else {
        change_list(view, t, width, cx, changes, show_load_more)
    };

    let show_commit_box = {
        let vm = view.vm.read(cx);
        !vm.repo.as_ref().is_some_and(|repo| repo.is_read_only())
            && vm
                .selected_change()
                .is_some_and(|change| change.is_working_copy)
            && !vm.has_multiple_change_selection()
            && view.shows_working_copy_draft(cx)
    };

    let mut col = div()
        .flex()
        .flex_col()
        .w(px(width))
        .h_full()
        .bg(rgb(t.sidebar_bg));
    col = col.child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(ui_size(8.))
            .w_full()
            .min_h(px(t.scaled_font_size(HEADER_HEIGHT)))
            .pl(ui_size(8.))
            .pr(ui_size(14.))
            .border_b_1()
            .border_color(rgb(t.border))
            .child(bookmarks_header_button(
                local_bookmark_count(&bookmarks),
                view.overlays.bookmarks_button_bounds.clone(),
                t,
                cx,
            ))
            .child(div().flex_1())
            .when(counts.divergent > 0, |header| {
                header.child(count_badge(
                    "sidebar-divergent",
                    glyph::GIT_BRANCH,
                    t.tag_divergent_fg,
                    counts.divergent,
                    jayjay_i18n::repo::divergent_count(counts.divergent as usize),
                    "divergent()",
                    cx,
                ))
            })
            .when(counts.conflicted > 0, |header| {
                header.child(count_badge(
                    "sidebar-conflicts",
                    glyph::WARNING,
                    t.tag_conflict_fg,
                    counts.conflicted,
                    jayjay_i18n::repo::conflicted_count(counts.conflicted as usize),
                    "conflicts()",
                    cx,
                ))
            })
            .child(
                div()
                    .flex_none()
                    .text_size(ui_size(12.))
                    .text_color(rgb(t.fg_dim))
                    .debug_selector(move || format!("sidebar-changes-header-{change_count}"))
                    .child(jayjay_i18n::repo::change_count(change_count)),
            ),
    );
    if let Some(banner) = divergent_workspace_banner(view, t, cx) {
        col = col.child(banner);
    }
    if let Some(banner) = push_follow_up_banner(view, t, cx) {
        col = col.child(banner);
    }
    col = col.child(
        div()
            .key_context("ChangesList")
            .track_focus(&view.changes_focus)
            .flex_1()
            .min_h_0()
            .child(body),
    );
    if show_commit_box {
        col = col.child(commit_box_editor(view, t, cx));
    }
    col.into_any_element()
}

impl RepoWindow {
    fn ensure_author_avatar(
        &self,
        change: &jayjay_core::ChangeInfo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let remote = self
            .vm
            .read(cx)
            .loading
            .avatar_remote
            .as_deref()
            .unwrap_or_default();
        let key = SharedString::from(format!("avatar-{remote}-{}", change.commit_id.id));
        window.use_keyed_state(key, cx, |_, cx| {
            self.vm
                .update(cx, |vm, cx| vm.author_avatar_task(change, cx))
        });
    }
}

fn change_list(
    view: &RepoWindow,
    t: &Theme,
    width: f32,
    cx: &mut Context<RepoWindow>,
    changes: std::sync::Arc<Vec<jayjay_core::ChangeInfo>>,
    show_load_more: bool,
) -> AnyElement {
    let vm = view.vm.read(cx);
    let loading_more = vm.loading.more;
    let change_count = changes.len();
    let row_count = change_count + usize::from(show_load_more);
    let t_clone = t.clone();
    let scroll = view.scrolls.changes.clone();
    let changes_for_processor = changes;
    let bookmarks_for_processor = vm.graph.bookmarks.clone();
    let chips = ChipState::new(vm.refresh_mode(), &vm.graph.workspaces);
    let view_handle = cx.entity();
    let dag_layout = view.vm.read(cx).graph.dag_layout.clone();
    let entries = view.vm.read(cx).graph.entries.clone();
    let refs_budget = width
        - super::dag::lane_column_width(dag_layout.display_lane_count(), t)
        - t.scaled_font_size(12.);
    let list = uniform_list(
        "changes",
        row_count,
        cx.processor(move |this, range: std::ops::Range<usize>, window, cx| {
            let t = t_clone.clone();
            let is_pane_active = this.active_pane() == ActivePane::Sidebar;
            let (
                selected,
                selected_changes,
                compare_source_change_id,
                drag_selection,
                bisect,
                active_lane,
                lane_end_blink,
            ) = {
                let vm = this.vm.read(cx);
                let selected_changes = vm.selected_change_indices();
                let active_lane = vm
                    .selected
                    .filter(|_| selected_changes.len() <= 1)
                    .and_then(|row| vm.lane_span(row));
                (
                    vm.selected,
                    selected_changes,
                    vm.compare
                        .as_ref()
                        .and_then(|compare| compare.source_change_id.clone()),
                    DagDragSelection::of(vm),
                    vm.bisect.state.clone(),
                    active_lane,
                    this.lane_end_blink,
                )
            };
            let bisect_rows = BisectRowStyles::new(bisect.as_ref());
            let view_handle = view_handle.clone();
            let dag_layout = dag_layout.clone();
            let entries = entries.clone();
            range
                .map(|ix| {
                    if ix == change_count {
                        return load_more_button(loading_more, &t, cx);
                    }
                    let has_multiple_selection = selected_changes.len() > 1;
                    let is_selected_change = if has_multiple_selection {
                        selected_changes.contains(&ix)
                    } else {
                        selected == Some(ix)
                    };
                    let change = changes_for_processor[ix].clone();
                    this.ensure_author_avatar(&change, window, cx);
                    let is_compare_source = compare_source_change_id.as_deref()
                        == Some(change.selection_revision())
                        && (!has_multiple_selection || is_selected_change);
                    let is_selected = is_selected_change && !is_compare_source;
                    let on_click = cx.listener(move |view, event: &ClickEvent, _window, cx| {
                        view.handle_change_row_click(ix, event.modifiers(), cx);
                    });
                    let change_for_menu = change.clone();
                    let on_right_click =
                        cx.listener(move |view, ev: &MouseDownEvent, _window, cx| {
                            let items = view.build_change_menu(&change_for_menu, cx);
                            view.open_context_menu(ev.position, items, cx);
                        });
                    let (menus, on_drop) = row_menus_and_drop(&view_handle, &change);
                    let dag_col =
                        row_lane_column(&t, active_lane, &dag_layout, &entries, ix, &change);
                    let row_style = bisect_rows.for_commit(&changes_for_processor[ix].commit_id.id);
                    dag_row(
                        DagRow {
                            menu_anchor: (selected == Some(ix))
                                .then(|| this.selected_change_bounds.clone()),
                            change: &changes_for_processor[ix],
                            is_selected,
                            is_compare_source,
                            is_pane_active,
                            ix,
                            theme: &t,
                            dag_col,
                            refs_budget,
                            chips: &chips,
                            bookmarks: bookmarks_for_processor.as_ref(),
                            entries: &entries,
                            drag_selection: drag_selection.clone().filter(|_| is_selected_change),
                            bisect_dimmed: row_style.dimmed,
                            bisect_candidate: row_style.candidate,
                            bisect_badge: row_style.badge,
                            lane_end_blink: lane_end_blink
                                .filter(|&(row, _)| row == ix && is_selected)
                                .map(|(_, blink)| blink),
                        },
                        on_click,
                        on_right_click,
                        menus,
                        on_drop,
                    )
                })
                .collect()
        }),
    )
    .track_scroll(&scroll);
    no_scrollbar_gutter(list).h_full().into_any_element()
}

fn row_menus_and_drop(
    view_handle: &Entity<RepoWindow>,
    change: &jayjay_core::ChangeInfo,
) -> (ChipMenus, DagDrop) {
    let bookmark_rev = change.commit_id.id.clone();
    let on_bookmark = chip_menu(view_handle.clone(), move |view, name, cx| {
        view.build_bookmark_menu(name, Some(&bookmark_rev), cx)
    });
    let on_tag = chip_menu(view_handle.clone(), |view, name, cx| {
        view.build_tag_menu(name, cx)
    });
    let workspace_change = change.clone();
    let on_workspace = chip_menu(view_handle.clone(), move |view, name, cx| {
        view.build_workspace_chip_menu(name, &workspace_change, cx)
    });
    let view_for_drop = view_handle.clone();
    let drop_target = change.clone();
    let on_drop: DagDrop = std::sync::Arc::new(move |drag, _window: &mut Window, cx: &mut App| {
        let drag = drag.clone();
        let destination = drop_target.clone();
        view_for_drop.update(cx, |view, cx| {
            view.drop_dag_drag_on_change(drag, destination, cx);
        });
    });
    (
        ChipMenus {
            bookmark: on_bookmark,
            tag: on_tag,
            workspace: on_workspace,
        },
        on_drop,
    )
}

fn row_lane_column(
    t: &Theme,
    active_lane: Option<jayjay_core::dag::LaneSpan>,
    dag_layout: &jayjay_core::dag::DagLayout,
    entries: &[jayjay_core::GraphEntry],
    ix: usize,
    change: &jayjay_core::ChangeInfo,
) -> Option<AnyElement> {
    let row_lane = dag_layout.lane(&change.commit_id);
    let pass_through_lanes = dag_layout.pass_through_lane_indices(ix).to_vec();
    let prev_active_lanes = if ix > 0 {
        dag_layout.active_lane_indices(ix - 1).to_vec()
    } else {
        Vec::new()
    };
    let has_overflow = dag_layout.row_has_overflow(ix);
    let has_missing_ancestry = dag_layout.row_has_missing_ancestry(ix);
    entries.get(ix).map(|entry| {
        dag_column(
            entry,
            DagRowLanes {
                row: ix,
                row_lane,
                active_lane,
                pass_through_lanes,
                prev_active_lanes,
                has_overflow,
                has_missing_ancestry,
            },
            dag_layout,
            t,
        )
    })
}

fn count_badge(
    id: &'static str,
    glyph_str: &'static str,
    color: u32,
    count: u32,
    label: String,
    revset: &'static str,
    cx: &mut Context<RepoWindow>,
) -> AnyElement {
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .flex()
        .flex_none()
        .flex_row()
        .items_center()
        .gap(ui_size(2.))
        .text_size(ui_size(12.))
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(rgb(color))
        .role(Role::Button)
        .aria_label(label.clone())
        .cursor_pointer()
        .help(label)
        .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| view.apply_revset(revset, cx)))
        .child(icon(glyph_str, 11., color))
        .child(count.to_string())
        .into_any_element()
}

fn divergent_workspace_banner(
    view: &RepoWindow,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> Option<AnyElement> {
    let vm = view.vm.read(cx);
    let versions = vm
        .graph
        .workspaces
        .iter()
        .find(|ws| ws.is_current)?
        .divergent_versions_revset
        .as_ref()?;
    if versions == vm.revset() {
        return None;
    }
    let versions = versions.clone();
    Some(
        div()
            .flex()
            .items_center()
            .gap(ui_size(6.))
            .px(ui_size(12.))
            .py(ui_size(6.))
            .border_b_1()
            .border_color(rgb(t.sidebar_row_border))
            .text_size(ui_size(FONT_META))
            .text_color(rgb(t.fg))
            .child(icon(glyph::GIT_BRANCH, 12., t.tag_divergent_fg).flex_none())
            .child(
                div()
                    .flex_1()
                    .child(jayjay_i18n::repo::working_copy_diverged()),
            )
            .child(
                button(
                    "show-versions",
                    jayjay_i18n::repo::show_versions(),
                    t,
                    false,
                )
                .debug_selector(|| "sidebar-show-versions".to_owned())
                .on_click(
                    cx.listener(move |view, _: &ClickEvent, _, cx| {
                        view.apply_revset(&versions, cx)
                    }),
                ),
            )
            .into_any_element(),
    )
}

fn push_follow_up_banner(
    view: &RepoWindow,
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> Option<AnyElement> {
    let bookmark = view.feedback.pending_push_bookmark.clone()?;
    let push = button("pending-push-confirm", jayjay_i18n::menu::push(), t, true)
        .debug_selector(|| "pending-push-confirm".to_owned())
        .enabled(!view.sync_activity.is_pushing(), |push| {
            push.on_click(cx.listener(|view, _, _, cx| view.confirm_pending_push(cx)))
        });

    Some(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(ui_size(6.))
            .px(ui_size(12.))
            .py(ui_size(8.))
            .border_b_1()
            .border_color(rgb(t.sidebar_row_border))
            .bg(rgb(t.sidebar_bg))
            .text_size(ui_size(FONT_META))
            .text_color(rgb(t.fg_dim))
            .debug_selector(|| "pending-push-banner".to_owned())
            .child(icon_label(
                glyph::BOOKMARK,
                jayjay_i18n::repo::moved(),
                12.,
                t.tag_bookmark_icon,
            ))
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .code_font()
                    .text_color(rgb(t.fg))
                    .child(bookmark),
            )
            .child(div().flex_1())
            .child(push)
            .child(
                icon_button("pending-push-dismiss", glyph::X, 12., 24., 24., t.fg_dim, t)
                    .debug_selector(|| "pending-push-dismiss".to_owned())
                    .help(jayjay_i18n::repo::dismiss())
                    .on_click(cx.listener(|view, _: &ClickEvent, _window, cx| {
                        view.dismiss_pending_push(cx);
                    })),
            )
            .into_any_element(),
    )
}

fn commit_box_editor(view: &RepoWindow, t: &Theme, cx: &mut Context<RepoWindow>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(ui_size(8.))
        .px(ui_size(12.))
        .py(ui_size(12.))
        .border_t_1()
        .border_color(rgb(t.sidebar_row_border))
        .bg(rgb(t.sidebar_bg))
        .debug_selector(|| "commit-box-editor".to_owned())
        .child(view.commit_message.element())
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_end()
                .gap(ui_size(8.))
                .child(super::commit_ai::generate_button(
                    view,
                    RepoWindow::generate_commit_message,
                    t,
                    cx,
                ))
                .child(commit_box_button(
                    "describe-working-copy",
                    jayjay_i18n::repo::describe(),
                    false,
                    jayjay_i18n::repo::save_description_jj_describe(),
                    RepoWindow::describe_working_copy_from_input,
                    t,
                    cx,
                ))
                .child(
                    commit_box_button(
                        "commit-working-copy",
                        jayjay_i18n::repo::commit(),
                        true,
                        jayjay_i18n::repo::describe_start_new_change_jj_commit(),
                        RepoWindow::commit_working_copy_from_input,
                        t,
                        cx,
                    )
                    .min_w(ui_size(76.)),
                ),
        )
        .into_any_element()
}

fn commit_box_button(
    id: &'static str,
    label: impl Into<SharedString>,
    primary: bool,
    tooltip: impl Into<SharedString>,
    handler: fn(&mut RepoWindow, &mut Context<RepoWindow>),
    t: &Theme,
    cx: &mut Context<RepoWindow>,
) -> gpui::Stateful<gpui::Div> {
    let tooltip = tooltip.into();
    button(id, label, t, primary)
        .debug_selector(move || id.to_owned())
        .help(tooltip)
        .on_click(cx.listener(move |view, _: &ClickEvent, _w, cx| handler(view, cx)))
}

fn load_more_button(loading: bool, t: &Theme, cx: &mut Context<RepoWindow>) -> AnyElement {
    let label = if loading {
        jayjay_i18n::repo::loading_ellipsis()
    } else {
        jayjay_i18n::repo::load_more()
    };
    let mut button = div()
        .id(SharedString::from("load-more"))
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .justify_center()
        .gap(ui_size(6.))
        .px(ui_size(12.))
        .py(ui_size(6.))
        .bg(rgb(t.header_bg))
        .border_t_1()
        .border_color(rgb(t.border))
        .text_size(ui_size(FONT_META))
        .text_color(rgb(t.fg_dim))
        .child(icon_label(glyph::ARROW_DOWN, label, 12., t.fg_dim));
    if !loading {
        button = button
            .cursor_pointer()
            .on_click(cx.listener(|view, _: &ClickEvent, _w, cx| view.load_more(cx)));
    }
    button.into_any_element()
}

fn chip_menu(
    view: Entity<RepoWindow>,
    build: impl Fn(&RepoWindow, &str, &App) -> Vec<ContextMenuItem> + Send + Sync + 'static,
) -> ChipRightClick {
    std::sync::Arc::new(
        move |name: &str, ev: &MouseDownEvent, _w: &mut Window, cx: &mut App| {
            let position = ev.position;
            view.update(cx, |view, cx| {
                let items = build(view, name, cx);
                view.open_context_menu(position, items, cx);
            });
        },
    )
}
