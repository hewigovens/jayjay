use gpui::{App, Context, Entity, Focusable, KeyDownEvent, Window};
use jayjay_core::{ChangeInfo, RevsetFilter, RevsetFilterKind};

use super::stop::FocusStop;
use super::visible::VisibleStops;
use crate::repo::window::{ActivePane, RepoWindow};
use crate::ui::text_area::TextArea;

impl RepoWindow {
    pub fn focused_control(&self) -> Option<FocusStop> {
        self.focused_control
    }

    pub(crate) fn sync_changes_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        let changes_active = self.active_pane == ActivePane::Sidebar
            && self.focused_control.is_none()
            && !self.layout.sidebar_hidden
            && !self.keyboard_focus_suspended(cx);
        if changes_active && self.focus_handle.is_focused(window) {
            self.changes_focus.focus(window, cx);
        } else if !changes_active && self.changes_focus.is_focused(window) {
            self.focus_handle.focus(window, cx);
        }
    }

    pub(crate) fn sync_keyboard_focus(&mut self, window: &Window, cx: &App) -> bool {
        // Mouse focus and field submission can bypass the Tab cycle.
        let focused = self.focused_text_input(window, cx).or_else(|| {
            self.focused_control.filter(|stop| {
                !stop.is_text_input()
                    && self.focus_handle.is_focused(window)
                    && self.find.query.is_none()
            })
        });
        let changed = self.focused_control != focused;
        self.focused_control = focused;
        changed
    }

    /// Space and Return act only while a non-text control holds focus, so unfocused keys keep their pane meaning.
    pub(crate) fn handle_keyboard_focus_key(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.sync_keyboard_focus(window, cx) {
            cx.notify();
        }
        if self.handle_pr_import_tab(ev, window, cx) {
            return true;
        }
        if self.keyboard_focus_suspended(cx) {
            return false;
        }
        let modifiers = &ev.keystroke.modifiers;
        if modifiers.platform || modifiers.alt || modifiers.control {
            return false;
        }
        if ev.keystroke.key == "tab" {
            if !modifiers.shift && self.revset_tab_completes(cx) {
                return false;
            }
            self.move_keyboard_focus(modifiers.shift, window, cx);
            return true;
        }
        let Some(control) = self.focused_control else {
            return false;
        };
        if self.typing_in_focused_control()
            || !matches!(ev.keystroke.key.as_str(), "space" | "enter")
        {
            return false;
        }
        self.activate_focus_stop(control, window, cx);
        true
    }

    pub(crate) fn release_focused_control(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.sync_keyboard_focus(window, cx);
        if self.description.in_panel
            || self.keyboard_focus_suspended(cx)
            || self.typing_in_focused_control()
        {
            return false;
        }
        if self.focused_control.take().is_none() {
            return false;
        }
        cx.notify();
        true
    }

    /// The revset stop is a button until it opens its editor in place.
    fn typing_in_focused_control(&self) -> bool {
        self.focused_control.is_some_and(FocusStop::is_text_input) || self.revset.input.is_some()
    }

    /// Overlays, editors and modals own the keys while up; the panes are not rendered before a repo opens.
    fn keyboard_focus_suspended(&self, cx: &App) -> bool {
        let vm = self.vm.read(cx);
        self.has_refresh_sensitive_interaction()
            || self.rating_prompt_open()
            || self.find.query.is_some()
            || vm.repo.is_none()
            || vm.error.is_some()
    }

    fn move_keyboard_focus(&mut self, backward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let current = self
            .focused_control
            .or_else(|| {
                self.file_filter_focus
                    .is_focused(window)
                    .then_some(FocusStop::FilterToggle)
            })
            .unwrap_or(match self.active_pane {
                ActivePane::Sidebar => FocusStop::Dag,
                ActivePane::FileColumn => FocusStop::FileList,
            });
        let next = self.visible_stops(cx).next(current, backward);
        // Drop any real text focus first; the next stop takes it back only when it is an input.
        self.focus_handle.focus(window, cx);
        let is_pane = matches!(next, FocusStop::Dag | FocusStop::FileList);
        self.focused_control = (!is_pane).then_some(next);
        if is_pane || next.is_text_input() {
            self.activate_focus_stop(next, window, cx);
        }
        cx.notify();
    }

    /// An input the user clicked into owns the cycle position, as if Tab had arrived there.
    pub(crate) fn focused_text_input(&self, window: &Window, cx: &App) -> Option<FocusStop> {
        let focused = |input: &Entity<TextArea>| input.read(cx).focus_handle(cx).is_focused(window);
        if focused(&self.commit_message.summary) {
            Some(FocusStop::CommitSummary)
        } else if focused(&self.commit_message.body) {
            Some(FocusStop::CommitDescription)
        } else if self.revset.focus.is_focused(window) {
            Some(FocusStop::RevsetFilter)
        } else {
            None
        }
    }

    /// The shortcut for the expansion toggle, wherever the focus is.
    pub(crate) fn toggle_shown_description(&mut self, cx: &mut Context<Self>) {
        if !self.description.panel_blocked
            && !self.keyboard_focus_suspended(cx)
            && self.vm.read(cx).selected_change_for_file_ops().is_some()
        {
            self.toggle_description(cx);
        }
    }

    pub(crate) fn toggle_description(&mut self, cx: &mut Context<Self>) {
        self.description.expanded ^= true;
        cx.notify();
    }

    fn activate_focus_stop(
        &mut self,
        stop: FocusStop,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match stop {
            FocusStop::Dag => self.active_pane = ActivePane::Sidebar,
            FocusStop::FileList => self.focus_file_list(cx),
            FocusStop::TreeToggle => {
                crate::app::config::update(cx, |config| config.diff.tree_file_list ^= true);
            }
            FocusStop::FilterToggle => self.toggle_file_filter(window, cx),
            FocusStop::ReviewMode => self.toggle_review_mode(cx),
            FocusStop::ExpandDescription => self.toggle_description(cx),
            FocusStop::MarkReviewed => {
                self.toggle_reviewed_for_selected_file(cx);
                if self.selected_file_review(cx).is_some() {
                    self.focused_control = Some(FocusStop::MarkReviewed);
                }
            }
            FocusStop::DiffLayout => self.toggle_view_mode(cx),
            FocusStop::EditDescription => self.edit_selected_description(cx),
            FocusStop::UnlistedFilesAction => self.show_unlisted_files(window, cx),
            FocusStop::EditDiff => self.enter_diff_edit(cx),
            FocusStop::EditFile => self.enter_selected_file_editor(None, cx),
            FocusStop::SidebarToggle => self.toggle_sidebar(cx),
            FocusStop::Refresh => self.vm.update(cx, |vm, cx| vm.run_refresh(cx)),
            FocusStop::Pull => self.pull_or_cancel(cx),
            FocusStop::Push => self.push_or_cancel(cx),
            FocusStop::RevsetBack => self.return_to_previous_revset(cx),
            FocusStop::RevsetPresets => self.toggle_revset_popup(window, cx),
            FocusStop::RevsetFilter => self.begin_revset_edit(window, cx),
            FocusStop::RevsetReset => self.apply_revset("", cx),
            FocusStop::Editor => self.open_repo_in_editor(cx),
            FocusStop::Terminal => self.open_repo_in_terminal(cx),
            FocusStop::CommitSummary => {
                let input = self.commit_message.summary.read(cx).focus_handle(cx);
                window.focus(&input, cx);
            }
            FocusStop::CommitDescription => {
                let input = self.commit_message.body.read(cx).focus_handle(cx);
                window.focus(&input, cx);
            }
        }
    }

    pub(crate) fn focus_file_list(&mut self, cx: &mut Context<Self>) {
        self.focused_control = None;
        self.active_pane = ActivePane::FileColumn;
        self.reconcile_file_selection(cx);
        cx.notify();
    }

    fn visible_stops(&self, cx: &App) -> VisibleStops {
        let vm = self.vm.read(cx);
        let read_only = vm.repo.as_ref().is_some_and(|repo| repo.is_read_only());
        let editing_revset = self.revset.input.is_some();
        let revset_back = !editing_revset && vm.revset_filter.previous.is_some();
        let revset_reset =
            !editing_revset && RevsetFilter::of(vm.revset()).kind != RevsetFilterKind::Default;
        if vm.selection_without_diff_count().is_some() {
            return VisibleStops {
                read_only,
                file_column: self.shows_file_column(cx),
                revset_back,
                revset_reset,
                sidebar_hidden: self.layout.sidebar_hidden,
                ..VisibleStops::default()
            };
        }
        let detail_change = vm.selected_change_for_file_ops();
        VisibleStops {
            description_panel: self.description.in_panel,
            read_only,
            file_column: self.shows_file_column(cx),
            review_mode: self.review_mode(cx).is_switchable(),
            expand_description: detail_change.is_some(),
            mark_reviewed: self.selected_file_review(cx).is_some(),
            diff_layout: vm.selected_hunk().is_some(),
            edit_description: detail_change.is_some_and(ChangeInfo::edits_description_in_header),
            edit_diff: detail_change.is_some_and(|change| {
                !change.has_conflict && !change.is_empty && !change.is_immutable
            }),
            edit_file: self.can_edit_selected_working_copy_file(cx),
            unlisted_files_action: self.has_unlisted_files_action(cx),
            revset_back,
            revset_reset,
            commit_box: detail_change.is_some_and(|change| change.is_working_copy)
                && self.shows_working_copy_draft(cx),
            sidebar_hidden: self.layout.sidebar_hidden,
        }
    }
}
