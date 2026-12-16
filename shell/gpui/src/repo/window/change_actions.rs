use std::sync::Arc;

use gpui::{App, Context};
use jayjay_core::{InsertPosition, MutationEffect, RebaseMode};

use super::RepoWindow;
use super::confirmation::{Confirmation, ConfirmedAction};
use super::dag_drag::DagDrag;
use super::rebase_subject::RebaseSubject;
use crate::repo::window::context_menu::ContextAction;

pub enum ChangeAction {
    Edit { rev: String },
    Insert { rev: String, at: InsertPosition },
    Squash { rev: String, into: Option<String> },
    Rebase { rev: String, dest: String },
    RebaseOntoTrunk { rev: String },
    RebaseMany { revs: Vec<String>, dest: String },
    Merge { parents: Vec<String> },
    SquashMany { revs: Vec<String> },
    ParallelizeMany { revs: Vec<String> },
    AbandonMany { revs: Vec<String> },
    Duplicate { rev: String },
    Absorb { rev: String },
    Revert { rev: String },
    Fix { revs: Vec<String> },
    BisectFrom { commit_id: String },
    BisectBetween { first: String, second: String },
}

impl RepoWindow {
    pub(crate) fn parallelize_selection(&mut self, cx: &mut Context<Self>) {
        let (revs, eligible) = {
            let vm = self.vm.read(cx);
            (
                vm.selected_revisions(),
                vm.can_parallelize_selected_changes(),
            )
        };
        if !eligible {
            self.show_toast(jayjay_i18n::menu::select_two_or_more_mutable_changes(), cx);
            return;
        }
        self.run_change_action(Arc::new(ChangeAction::ParallelizeMany { revs }), cx);
    }

    pub(crate) fn fix_selection(&mut self, cx: &mut Context<Self>) {
        let (revs, eligible) = {
            let vm = self.vm.read(cx);
            (vm.selected_revisions(), vm.selection_state().can_fix)
        };
        if !eligible {
            self.show_toast(jayjay_i18n::menu::select_one_or_more_mutable_changes(), cx);
            return;
        }
        self.run_change_action(Arc::new(ChangeAction::Fix { revs }), cx);
    }

    pub(crate) fn run_change_action(&mut self, action: Arc<ChangeAction>, cx: &mut Context<Self>) {
        match action.as_ref() {
            ChangeAction::Edit { rev } => self
                .vm
                .update(cx, |vm, cx| vm.edit_change(rev.clone(), cx))
                .detach(),
            ChangeAction::Insert { rev, at } => self
                .vm
                .update(cx, |vm, cx| vm.insert_change(rev.clone(), *at, cx))
                .detach(),
            ChangeAction::Squash { rev, into } => {
                let task = self
                    .vm
                    .update(cx, |vm, cx| vm.squash_change(rev.clone(), into.clone(), cx));
                self.notify_rewrite(task, |_| jayjay_i18n::repo::squashed_changes(1), cx);
            }
            ChangeAction::Rebase { rev, dest } => {
                self.rebase_change(rev, dest, RebaseMode::Source, cx);
            }
            ChangeAction::RebaseOntoTrunk { rev } => {
                self.rebase_change(rev, "trunk()", RebaseMode::Branch, cx);
            }
            ChangeAction::RebaseMany { revs, dest } => {
                let subject = RebaseSubject::Changes { count: revs.len() };
                let destination = self.rebase_label(dest, cx);
                let task = self.vm.update(cx, |vm, cx| {
                    vm.rebase_changes(revs.clone(), dest.clone(), cx)
                });
                self.notify_rebase(task, subject, destination, cx);
            }
            ChangeAction::Merge { parents } => {
                let task = self
                    .vm
                    .update(cx, |vm, cx| vm.merge_changes(parents.clone(), cx));
                self.notify_rewrite(task, |_| jayjay_i18n::repo::created_merge_change(), cx);
            }
            ChangeAction::SquashMany { revs } => {
                let count = revs.len();
                self.request_confirmation(
                    Confirmation {
                        title: jayjay_i18n::repo::squash_changes_title(count).into(),
                        message: jayjay_i18n::menu::this_combines_the_selected_linear_range()
                            .into(),
                        confirm_label: jayjay_i18n::menu::squash().into(),
                        action: ConfirmedAction::SquashChanges { revs: revs.clone() },
                        dont_ask_again: None,
                    },
                    cx,
                );
            }
            ChangeAction::AbandonMany { revs } => {
                self.confirm_abandon_changes(revs, cx);
            }
            ChangeAction::ParallelizeMany { revs } => {
                let count = revs.len();
                let task = self
                    .vm
                    .update(cx, |vm, cx| vm.parallelize_changes(revs.clone(), cx));
                self.notify_rewrite(
                    task,
                    move |rewrite| match rewrite.value {
                        MutationEffect::Changed => jayjay_i18n::repo::parallelized_changes(count),
                        MutationEffect::Unchanged => {
                            jayjay_i18n::menu::nothing_to_parallelize_the_selection_would()
                        }
                    },
                    cx,
                );
            }
            ChangeAction::Duplicate { rev } => {
                let task = self
                    .vm
                    .update(cx, |vm, cx| vm.duplicate_change(rev.clone(), cx));
                self.notify_rewrite(task, |_| jayjay_i18n::repo::duplicated_change(), cx);
            }
            ChangeAction::Absorb { rev } => {
                let task = self
                    .vm
                    .update(cx, |vm, cx| vm.absorb_change(rev.clone(), cx));
                self.notify_rewrite(
                    task,
                    |rewrite| match rewrite.value {
                        MutationEffect::Changed => jayjay_i18n::repo::absorbed_into_ancestors(),
                        MutationEffect::Unchanged => {
                            jayjay_i18n::menu::nothing_to_absorb_use_squash_into()
                        }
                    },
                    cx,
                );
            }
            ChangeAction::Revert { rev } => {
                let task = self
                    .vm
                    .update(cx, |vm, cx| vm.revert_change(rev.clone(), cx));
                self.notify_rewrite(task, |_| jayjay_i18n::repo::reverted_change(), cx);
            }
            ChangeAction::BisectFrom { commit_id } => {
                self.open_bisect_sheet(Some(commit_id.clone()), cx);
            }
            ChangeAction::BisectBetween { first, second } => {
                self.vm.update(cx, |vm, cx| {
                    vm.start_bisect_between(first.clone(), second.clone(), cx)
                });
            }
            ChangeAction::Fix { revs } => {
                let task = self
                    .vm
                    .update(cx, |vm, cx| vm.fix_changes(revs.clone(), cx));
                cx.spawn(async move |this, cx| {
                    if let Ok(summary) = task.await
                        && summary.failures.is_empty()
                    {
                        let _ = this.update(cx, move |view, cx| {
                            view.show_toast(summary.message(), cx);
                        });
                    }
                })
                .detach();
            }
        }
    }

    fn confirm_abandon_changes(&mut self, revs: &[String], cx: &mut Context<Self>) {
        let count = revs.len();
        self.request_confirmation(
            Confirmation {
                title: jayjay_i18n::repo::abandon_changes_title(count).into(),
                message: jayjay_i18n::menu::this_removes_the_selected_changes_and().into(),
                confirm_label: jayjay_i18n::repo::abandon_count(count).into(),
                action: ConfirmedAction::AbandonChanges {
                    revs: revs.to_vec(),
                },
                dont_ask_again: None,
            },
            cx,
        );
    }

    fn rebase_change(&mut self, rev: &str, dest: &str, mode: RebaseMode, cx: &mut Context<Self>) {
        let subject = RebaseSubject::Change {
            label: self.rebase_label(rev, cx),
        };
        let destination = self.rebase_label(dest, cx);
        let task = self.vm.update(cx, |vm, cx| {
            vm.rebase_change(rev.to_owned(), dest.to_owned(), mode, cx)
        });
        self.notify_rebase(task, subject, destination, cx);
    }

    fn rebase_label(&self, rev: &str, cx: &App) -> String {
        let graph = &self.vm.read(cx).graph;
        if rev == "trunk()" {
            return graph.trunk_name.clone();
        }
        graph
            .changes
            .iter()
            .find(|change| change.selection_revision() == rev || change.commit_id.id == rev)
            .map_or_else(|| rev.to_owned(), DagDrag::label_for_change)
    }
}

pub(super) fn change_action(action: ChangeAction) -> ContextAction {
    ContextAction::Change(Arc::new(action))
}
