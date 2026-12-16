use crate::app::theme::{Theme, ui_size};
use crate::repo::window::RepoWindow;
use crate::ui::icons::{glyph, icon};
use crate::ui::primitives::{HelpTag, placeholder};
use crate::windows::evolog::EvologView;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, AppContext, ClickEvent, Context, Entity, InteractiveElement, IntoElement,
    ParentElement, Role, StatefulInteractiveElement, Styled, Subscription, Window, div, px, rgb,
};

#[derive(Default)]
pub(super) struct Inspector {
    pub(super) active: bool,
    pub(super) evolution: Option<Entity<EvologView>>,
    observation: Option<Subscription>,
}

impl Inspector {
    /// Diff edit covers the comparison, so a version picked under it would change nothing on screen.
    pub(super) fn content(&self, editing_diff: bool, t: &Theme) -> Option<AnyElement> {
        self.active.then(|| match &self.evolution {
            Some(view) => div()
                .relative()
                .size_full()
                .child(view.clone())
                .when(editing_diff, |s| {
                    s.opacity(0.45)
                        .child(div().absolute().top_0().left_0().size_full().occlude())
                })
                .into_any_element(),
            None => placeholder(jayjay_i18n::repo::select_a_change(), t),
        })
    }
}

impl RepoWindow {
    pub fn evolution(&self) -> Option<Entity<EvologView>> {
        self.operation_log.inspector.evolution.clone()
    }

    pub(crate) fn evolution_visible(&self) -> bool {
        self.layout.operation_log_visible() && self.operation_log.inspector.active
    }

    pub(crate) fn comparing_versions(&self, cx: &gpui::App) -> bool {
        self.evolution_visible()
            && self
                .evolution()
                .is_some_and(|view| view.read(cx).comparing())
    }

    pub(crate) fn show_evolution(&mut self, rev: &str, cx: &mut Context<Self>) {
        let vm = self.vm.read(cx);
        let Some(ix) = vm
            .graph
            .changes
            .iter()
            .position(|change| change.selection_revision() == rev)
        else {
            return;
        };
        if vm.selected != Some(ix) || vm.multi_selection_primary_index().is_some() {
            self.select_change(ix, cx);
        }
        if !self.layout.operation_log_visible() {
            self.show_operation_log(cx);
        }
        self.operation_log.inspector.active = true;
        self.operation_log.focus_pending = true;
        cx.notify();
    }

    pub(crate) fn return_to_operations(&mut self, focus: bool, cx: &mut Context<Self>) {
        self.operation_log.inspector = Inspector::default();
        self.operation_log.focus_pending = focus;
        cx.notify();
    }

    pub(super) fn sync_inspector(&mut self, cx: &mut Context<Self>) {
        if !self.evolution_visible() {
            return;
        }
        // Find searches the change's own diff, which the comparison replaces together with the find bar.
        if self.find.query.is_some() && self.comparing_versions(cx) {
            self.close_find(cx);
        }
        let vm = self.vm.read(cx);
        let path = vm
            .selected_file_ix
            .and_then(|i| vm.files.as_ref()?.get(i))
            .map(|file| file.path.as_str());
        let Some((repo, change)) = vm.repo.clone().zip(vm.selected_change()) else {
            self.operation_log.inspector = Inspector {
                active: true,
                ..Default::default()
            };
            return;
        };
        if let Some(view) = self.evolution()
            && view.read(cx).target().selection_revision() == change.selection_revision()
        {
            if view.read(cx).target().commit_id.id != change.commit_id.id {
                let change = change.clone();
                view.update(cx, |view, cx| view.follow_rewrite(change, cx));
            } else if view.read(cx).preferred_path.as_deref() != path {
                let path = path.map(str::to_owned);
                view.update(cx, |view, cx| view.follow_file(path, cx));
            }
            return;
        }
        let change = change.clone();
        let vm = self.vm.clone();
        let path = path.map(str::to_owned);
        let hide_snapshots = self
            .evolution()
            .is_none_or(|view| view.read(cx).hide_snapshots);
        let view = cx.new(|cx| EvologView::new(repo, vm, change, path, hide_snapshots, cx));
        let inspector = &mut self.operation_log.inspector;
        inspector.observation = Some(cx.observe(&view, |_, _, cx| cx.notify()));
        inspector.evolution = Some(view);
    }

    pub(crate) fn history_preview(
        &self,
        window: &mut Window,
        t: &Theme,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.evolution_visible() || self.conflict_editor.active {
            return None;
        }
        self.evolution()?
            .update(cx, |view, cx| view.inspector_diff(t, window, cx))
    }

    pub(crate) fn inspector_tabs(
        &self,
        width: f32,
        t: &Theme,
        cx: &mut Context<RepoWindow>,
    ) -> AnyElement {
        let tabs = [
            (
                false,
                "inspector-operations",
                glyph::HISTORY,
                jayjay_i18n::repo::operation_log(),
            ),
            (
                true,
                "inspector-evolution",
                glyph::GIT_BRANCH,
                jayjay_i18n::repo::evolution(),
            ),
        ];
        let full = tabs
            .iter()
            .map(|(_, _, _, label)| {
                f32::from(crate::app::fonts::ui_text_width(
                    cx,
                    label,
                    px(t.scaled_font_size(11.)),
                ))
            })
            .sum::<f32>()
            + t.scaled_font_size(66.)
            <= width;
        div()
            .flex()
            .flex_none()
            .items_center()
            .w_full()
            .rounded_full()
            .border_1()
            .border_color(rgb(t.border))
            .bg(rgb(t.sidebar_bg))
            .p(ui_size(2.))
            .children(tabs.into_iter().map(|(tab, id, glyph, title)| {
                let active = tab == self.operation_log.inspector.active;
                let show_title = full
                    || (active
                        && f32::from(crate::app::fonts::ui_text_width(
                            cx,
                            &title,
                            px(t.scaled_font_size(11.)),
                        )) + t.scaled_font_size(70.)
                            <= width);
                div()
                    .id(id)
                    .debug_selector(move || id.to_string())
                    .role(Role::Button)
                    .aria_label(title.clone())
                    .help(title.clone())
                    .flex()
                    .items_center()
                    .justify_center()
                    .min_w_0()
                    .h(ui_size(26.))
                    .px(ui_size(7.))
                    .gap(ui_size(4.))
                    .rounded_full()
                    .cursor_pointer()
                    .text_size(ui_size(11.))
                    .text_color(rgb(t.fg))
                    .when(active, |s| s.bg(rgb(t.toggle_inactive_bg)))
                    .when(!active, |s| s.hover(|s| s.bg(rgb(t.row_alt_bg))))
                    .on_mouse_down(gpui::MouseButton::Left, |_, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                    })
                    .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                        if !tab {
                            view.return_to_operations(true, cx);
                            return;
                        }
                        view.operation_log.inspector.active = true;
                        view.operation_log.focus_pending = true;
                        cx.notify();
                    }))
                    .child(icon(glyph, 12., t.fg))
                    .when(full || active, |s| s.flex_grow(1.))
                    .when(show_title, |s| {
                        s.child(div().min_w_0().truncate().child(title))
                    })
            }))
            .into_any_element()
    }
}
