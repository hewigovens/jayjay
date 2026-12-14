use gpui::{
    AnyElement, App, Context, Div, Entity, EntityId, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, SharedString, Styled, Window, div, prelude::FluentBuilder as _,
    px, rgb, transparent_black,
};

use super::drag::drop_zone;
use super::{RepoTabs, TabCommand, TabIdentity};
use crate::app::theme::{Theme, ui_size};
use crate::app::tools;
use crate::repo::window::RepoWindow;
use crate::repo::window::context_menu::{ContextAction, ContextMenuItem};
use crate::ui::icons::{self, glyph};
use crate::ui::primitives::HelpTag;

pub(super) const TAB_HEIGHT: f32 = 30.;
pub(super) const TAB_MIN_WIDTH: f32 = 84.;
const TAB_MAX_WIDTH: f32 = 200.;
// Lowercase labels sit below the middle of their line, so the row's icons drop to meet them.
pub(super) const LABEL_DROP: f32 = 2.;

pub(super) struct Tab {
    pub(super) id: EntityId,
    identity: TabIdentity,
    detail: Option<SharedString>,
    conflict: bool,
    can_edit_alias: bool,
    pub(super) active: bool,
}

impl Tab {
    pub(super) fn all(
        view: &RepoWindow,
        host: &Entity<RepoTabs>,
        cx: &Context<RepoWindow>,
    ) -> Vec<Self> {
        let current = cx.entity_id();
        let mut tabs: Vec<Self> = host
            .read(cx)
            .tabs()
            .iter()
            .map(|tab| {
                let id = tab.entity_id();
                // The view being rendered is borrowed, so it is read through `view`.
                let tab = if id == current { view } else { tab.read(cx) };
                Self {
                    id,
                    identity: tab.tab_identity(cx),
                    detail: None,
                    conflict: tab.tab_has_conflict(cx),
                    can_edit_alias: tab.can_edit_alias(cx),
                    active: id == current,
                }
            })
            .collect();
        let identities: Vec<_> = tabs.iter().map(|tab| tab.identity.clone()).collect();
        for tab in &mut tabs {
            tab.detail = tab.identity.detail(&identities);
        }
        tabs
    }

    pub(super) fn title(&self) -> String {
        match &self.detail {
            Some(detail) => format!("{} {detail}", self.identity.name),
            None => self.identity.name.to_string(),
        }
    }

    fn label(&self, ix: usize, t: &Theme) -> Div {
        let mut label = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(ui_size(7.))
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .flex_shrink(1.)
                    .min_w_0()
                    .truncate()
                    .child(self.identity.name.clone()),
            );
        if let Some(detail) = self.detail.clone() {
            label = label.child(
                div()
                    .flex_shrink(100.)
                    .min_w_0()
                    .truncate()
                    .text_color(rgb(t.fg_faint))
                    .child(detail),
            );
        }
        if self.conflict {
            label = label.child(
                div()
                    .debug_selector(move || format!("repo-tab-conflict-{ix}"))
                    .flex_none()
                    .size(ui_size(7.))
                    .rounded_full()
                    .bg(rgb(t.warning_fg)),
            );
        }
        label
    }

    fn menu_items(&self, tab_count: usize, cx: &App) -> Vec<ContextMenuItem> {
        let command = |command: TabCommand| ContextAction::Tab(command);
        vec![
            ContextMenuItem::new(
                jayjay_i18n::menu::copy_path(),
                glyph::COPY,
                ContextAction::CopyText(self.identity.path.clone()),
            ),
            ContextMenuItem::new(
                tools::open_in_terminal_label(cx),
                glyph::TERMINAL,
                command(TabCommand::OpenInTerminal(self.id)),
            ),
            ContextMenuItem::new(
                crate::platform::show_in_file_manager_label(),
                glyph::FOLDER,
                command(TabCommand::ShowInFileManager(self.id)),
            ),
            ContextMenuItem::new(
                jayjay_i18n::repo::edit_alias_action(),
                glyph::PENCIL,
                command(TabCommand::EditAlias(self.id)),
            )
            .with_enabled(self.can_edit_alias),
            ContextMenuItem::separator(),
            ContextMenuItem::new(
                jayjay_i18n::menu::move_tab_to_new_window(),
                glyph::APP_WINDOW,
                command(TabCommand::MoveToNewWindow(self.id)),
            )
            .with_enabled(tab_count > 1),
            ContextMenuItem::new(
                jayjay_i18n::menu::close_other_tabs(),
                glyph::X_CIRCLE,
                command(TabCommand::CloseOthers(self.id)),
            )
            .with_enabled(tab_count > 1),
            ContextMenuItem::new(
                jayjay_i18n::menu::close_tab(),
                glyph::X,
                command(TabCommand::Close(self.id)),
            ),
        ]
    }

    pub(super) fn render(
        &self,
        ix: usize,
        tab_count: usize,
        dragged: Option<EntityId>,
        host: &Entity<RepoTabs>,
        t: &Theme,
        cx: &mut Context<RepoWindow>,
    ) -> AnyElement {
        let group = SharedString::from(format!("repo-tab-{ix}"));
        let id = self.id;
        let active = self.active;
        let menu_items = self.menu_items(tab_count, cx);
        let run = |command: TabCommand| {
            let host = host.clone();
            move |_: &MouseDownEvent, window: &mut Window, cx: &mut App| {
                cx.stop_propagation();
                host.update(cx, |tabs, cx| tabs.run(command, window, cx));
            }
        };
        let border = if active {
            rgb(t.border).into()
        } else {
            transparent_black()
        };

        let label = self.label(ix, t);

        let close = div()
            .id(("repo-tab-close", id))
            .debug_selector(move || format!("repo-tab-close-{ix}"))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(ui_size(20.))
            .relative()
            .top(px(LABEL_DROP))
            .rounded_sm()
            .cursor_pointer()
            .when(!active, |close| {
                close
                    .invisible()
                    .group_hover(group.clone(), |style| style.visible())
            })
            .hover(|style| style.bg(rgb(t.row_alt_bg)))
            .on_mouse_down(MouseButton::Left, run(TabCommand::Close(id)))
            .child(icons::icon(glyph::X, 10., t.fg_dim))
            .when(dragged.is_none(), |close| {
                close.help(jayjay_i18n::menu::close_tab())
            });

        div()
            .id(("repo-tab", id))
            .debug_selector(move || format!("repo-tab-{ix}"))
            .group(group)
            .flex()
            .flex_row()
            .items_center()
            .gap(ui_size(4.))
            .flex_shrink(1.)
            .min_w(ui_size(TAB_MIN_WIDTH))
            .max_w(ui_size(TAB_MAX_WIDTH))
            .h(ui_size(TAB_HEIGHT))
            .pl(ui_size(12.))
            .pr(ui_size(6.))
            .rounded_t(ui_size(8.))
            .border_t_1()
            .border_x_1()
            .border_color(border)
            .when(active, |tab| tab.bg(rgb(t.detail_bg)))
            .when(!active, |tab| {
                tab.hover(|style| style.bg(rgb(t.toolbar_hover_bg)))
            })
            .text_size(ui_size(13.))
            .text_color(rgb(if active { t.fg } else { t.fg_dim }))
            .occlude()
            .on_mouse_down(MouseButton::Left, {
                let host = host.clone();
                move |_: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    host.update(cx, |tabs, cx| {
                        tabs.run(TabCommand::Activate(id), window, cx);
                        tabs.begin_drag(id, cx);
                    });
                }
            })
            .on_mouse_down(MouseButton::Middle, run(TabCommand::Close(id)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |view, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    view.open_context_menu(event.position, menu_items.clone(), cx);
                }),
            )
            .relative()
            .when(dragged.is_some_and(|dragged| dragged != id), |tab| {
                tab.child(drop_zone(id, host.clone()))
            })
            .child(label)
            .child(close)
            .when(dragged.is_none(), |item| {
                item.help(self.identity.path.clone())
            })
            .into_any_element()
    }
}
