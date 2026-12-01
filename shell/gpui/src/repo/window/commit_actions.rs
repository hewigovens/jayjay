use gpui::{Context, Task};
use jayjay_core::commit_message;

use super::{RepoModal, RepoWindow, TextModalAction};

impl RepoWindow {
    /// SwiftUI parity: every commit path (Commit button, Commit N Files) needs a non-empty summary line; a body-only draft may Describe but never commit with a blank subject.
    pub(super) fn commit_message_requiring_summary(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        if self
            .commit_message
            .summary
            .read(cx)
            .text()
            .trim()
            .is_empty()
        {
            self.show_toast(jayjay_i18n::repo::summary_required(), cx);
            return None;
        }
        Some(self.commit_message.text(cx))
    }

    /// Clears both commit-box inputs and drops any pending AI generation, whose reply snapshotted the pre-commit inputs and must not refill the cleared box.
    pub(super) fn clear_commit_box(&mut self, cx: &mut Context<Self>) {
        self.commit_message
            .summary
            .update(cx, |input, cx| input.clear(cx));
        self.commit_message
            .body
            .update(cx, |input, cx| input.clear(cx));
        self.cancel_pending_commit_message_generation();
    }

    pub fn commit_working_copy_from_input(&mut self, cx: &mut Context<Self>) {
        let Some(message) = self.commit_message_requiring_summary(cx) else {
            return;
        };
        self.commit_working_copy(message, cx).detach();
    }

    /// The editor stays open when the commit fails.
    pub(super) fn commit_from_description_sheet(&mut self, cx: &mut Context<Self>) {
        let Some(rev) = self.working_copy_sheet_rev() else {
            return;
        };
        let Some(RepoModal::Text(modal)) = &self.modal else {
            return;
        };
        if modal.prompt.input().read(cx).text().trim().is_empty() {
            self.show_toast(jayjay_i18n::repo::summary_required(), cx);
            return;
        }
        let message = modal.prompt.text(cx);
        if !self.working_copy_is(&rev, cx) {
            return;
        }
        let task = self.commit_working_copy(message, cx);
        cx.spawn(async move |this, cx| {
            if task.await {
                let _ = this.update(cx, |view, cx| {
                    if view.working_copy_sheet_rev() == Some(rev) {
                        view.close_text_modal(cx);
                    }
                });
            }
        })
        .detach();
    }

    fn working_copy_sheet_rev(&self) -> Option<String> {
        match &self.text_modal()?.action {
            TextModalAction::EditDescription {
                rev,
                working_copy: true,
            } => Some(rev.clone()),
            _ => None,
        }
    }

    /// An outside commit can move @ under an open sheet or menu, which would commit the new, empty change instead.
    fn working_copy_is(&mut self, rev: &str, cx: &mut Context<Self>) -> bool {
        let current = self
            .vm
            .read(cx)
            .working_copy_change()
            .is_some_and(|change| change.selection_revision() == rev);
        if !current {
            self.show_toast(
                jayjay_i18n::repo::working_copy_moved_nothing_committed(),
                cx,
            );
        }
        current
    }

    pub(super) fn commit_working_copy_from_menu(&mut self, rev: &str, cx: &mut Context<Self>) {
        if !self.working_copy_is(rev, cx) {
            return;
        }
        let message = self.with_working_copy_draft(cx, |draft| draft.menu_commit_message());
        self.commit_working_copy(message, cx).detach();
    }

    /// Resolves to whether the commit landed.
    pub(super) fn commit_working_copy(
        &mut self,
        message: String,
        cx: &mut Context<Self>,
    ) -> Task<bool> {
        let clears_draft =
            self.with_working_copy_draft(cx, |draft| draft.is_committed_by(&message));
        let committed_change_id = self
            .vm
            .read(cx)
            .working_copy_change()
            .map(|c| c.change_id.id.clone());
        let Some(task) = self
            .vm
            .update(cx, |vm, cx| vm.commit_working_copy(message, cx))
        else {
            return Task::ready(false);
        };
        // A pending reply describes the diff this commit moves to @-.
        self.cancel_pending_commit_message_generation();
        cx.spawn(async move |this, cx| {
            if task.await.is_err() {
                return false;
            }
            let _ = this.update(cx, |view, cx| {
                if let Some(change_id) = committed_change_id {
                    super::review::mutate(&view.review_store, |store| {
                        store.clear_change(&change_id);
                    });
                }
                if clears_draft {
                    view.clear_commit_box(cx);
                }
            });
            true
        })
    }

    /// `jj describe` on @: saves the box message as the working copy's description without starting a new change.
    pub fn describe_working_copy_from_input(&mut self, cx: &mut Context<Self>) {
        let message = self.commit_message.text(cx);
        if message.is_empty() {
            self.show_toast(jayjay_i18n::repo::description_required(), cx);
            return;
        }
        // Unlike commit, describe leaves the diff untouched, so a pending generation stays valid.
        let task = self.vm.update(cx, |vm, cx| {
            vm.describe_change("@".to_owned(), message.clone(), cx)
        });
        cx.spawn(async move |this, cx| {
            if task.await.is_ok() {
                // Untouched fields become what was saved, so stray whitespace does not read as an unsaved draft.
                let _ = this.update(cx, |view, cx| {
                    if view.commit_message.text(cx) != message {
                        return;
                    }
                    let summary = commit_message::summary(&message);
                    let body = commit_message::body(&message);
                    view.commit_message
                        .summary
                        .update(cx, |input, cx| input.set_text(summary, cx));
                    view.commit_message
                        .body
                        .update(cx, |input, cx| input.set_text(body, cx));
                });
            }
        })
        .detach();
    }
}
