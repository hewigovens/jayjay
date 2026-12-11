use gpui::{AppContext as _, Context, Pixels, Point, Size, Task};
use jayjay_core::JayResult;

use super::{RepoModal, RepoWindow, TextModalAction, TextModalState};
use crate::repo::view_model::RepoViewModel;
use crate::ui::overlay::{PromptSize, TextPrompt};

impl RepoWindow {
    pub(super) fn open_repository_alias(&mut self, cx: &mut Context<Self>) {
        let vm = self.vm.read(cx);
        let prompt = TextPrompt::single_line(
            jayjay_i18n::repo::edit_alias(),
            jayjay_i18n::repo::alias_hint(),
            vm.repository_alias.clone().unwrap_or_default(),
            crate::app::repositories::repository_name(&vm.repo_root_path),
            jayjay_i18n::common::save(),
            cx,
        );
        self.present_modal(
            RepoModal::Text(TextModalState::new(
                prompt,
                TextModalAction::EditRepositoryAlias,
            )),
            cx,
        );
    }

    fn save_repository_alias(&mut self, text: String, cx: &mut Context<Self>) {
        let vm = self.vm.read(cx);
        let Some(repo) = vm.repo.clone() else {
            return;
        };
        let root = vm.repo_root_path.clone();
        let save = cx.background_spawn(async move { repo.set_repository_alias(&text) });
        cx.spawn(async move |this, cx| match save.await {
            Ok(alias) => cx.update(|cx| {
                for handle in cx
                    .windows()
                    .into_iter()
                    .filter_map(|handle| handle.downcast::<RepoWindow>())
                {
                    let _ = handle.update(cx, |view, _, cx| {
                        view.vm.update(cx, |vm, cx| {
                            if vm.repo_root_path == root {
                                vm.repository_alias.clone_from(&alias);
                                cx.notify();
                            }
                        });
                    });
                }
            }),
            Err(error) => {
                let _ = this.update(cx, |view, cx| view.show_toast(error.to_string(), cx));
            }
        })
        .detach();
    }

    pub(super) fn open_edit_description(
        &mut self,
        rev: String,
        description: String,
        cx: &mut Context<Self>,
    ) {
        let working_copy = self
            .vm
            .read(cx)
            .working_copy_change()
            .is_some_and(|change| change.selection_revision() == rev);
        self.open_description_modal(
            rev.clone(),
            description,
            TextModalAction::EditDescription { rev, working_copy },
            cx,
        );
    }

    pub(super) fn open_diff_edit_description(&mut self, cx: &mut Context<Self>) {
        let Some((subtitle, message, session)) = self.diff_edit_description_context() else {
            return;
        };
        self.open_description_modal(
            subtitle,
            message,
            TextModalAction::DiffEditDescription { session },
            cx,
        );
    }

    fn open_description_modal(
        &mut self,
        subtitle: String,
        description: String,
        action: TextModalAction,
        cx: &mut Context<Self>,
    ) {
        let layout = &crate::app::config::current(cx).layout;
        let size = PromptSize {
            width: layout.description_editor_width,
            body_height: layout.description_editor_body_height,
        };
        self.present_modal(
            RepoModal::Text(TextModalState::new(
                TextPrompt::commit_message(
                    jayjay_i18n::repo::edit_description(),
                    subtitle,
                    &description,
                    jayjay_i18n::common::save(),
                    size,
                    cx,
                ),
                action,
            )),
            cx,
        );
    }

    pub(crate) fn open_create_bookmark(&mut self, rev: String, cx: &mut Context<Self>) {
        let subtitle = rev.chars().take(12).collect::<String>();
        self.open_create_ref(
            &jayjay_i18n::repo::create_bookmark(),
            subtitle,
            &jayjay_i18n::repo::bookmark_name(),
            TextModalAction::CreateBookmark { rev },
            cx,
        );
    }

    pub(crate) fn open_create_tag(&mut self, rev: String, cx: &mut Context<Self>) {
        let short_rev: String = rev.chars().take(12).collect();
        let subtitle = jayjay_i18n::repo::tagged_change_immutable_hint(&short_rev);
        self.open_create_ref(
            &jayjay_i18n::repo::create_tag(),
            subtitle,
            &jayjay_i18n::repo::tag_name(),
            TextModalAction::CreateTag { rev },
            cx,
        );
    }

    pub(crate) fn open_rename_bookmark(&mut self, name: String, cx: &mut Context<Self>) {
        self.present_modal(
            RepoModal::Text(TextModalState::new(
                TextPrompt::single_line(
                    jayjay_i18n::repo::rename_bookmark(),
                    name.clone(),
                    name.clone(),
                    jayjay_i18n::repo::new_name(),
                    jayjay_i18n::repo::rename(),
                    cx,
                ),
                TextModalAction::RenameBookmark { old_name: name },
            )),
            cx,
        );
    }

    fn submit_rename_bookmark(&mut self, old_name: String, text: &str, cx: &mut Context<Self>) {
        let new_name = text.trim().to_string();
        if new_name == old_name {
            return;
        }
        if new_name.is_empty() {
            self.show_toast(jayjay_i18n::repo::bookmark_name_required(), cx);
            return;
        }
        if !jayjay_core::is_valid_bookmark_name(&new_name) {
            self.show_toast(jayjay_i18n::repo::invalid_bookmark_name(&new_name), cx);
            return;
        }
        self.modal = None;
        let task = self
            .vm
            .update(cx, |vm, cx| vm.rename_bookmark(old_name, new_name, cx));
        task.detach();
    }

    fn open_create_ref(
        &mut self,
        title: &str,
        subtitle: String,
        placeholder: &str,
        action: TextModalAction,
        cx: &mut Context<Self>,
    ) {
        self.present_modal(
            RepoModal::Text(TextModalState::new(
                TextPrompt::single_line(
                    title,
                    subtitle,
                    "",
                    placeholder,
                    jayjay_i18n::repo::create(),
                    cx,
                ),
                action,
            )),
            cx,
        );
    }

    fn submit_create_ref(
        &mut self,
        kind: RefKind,
        text: &str,
        rev: String,
        create: impl FnOnce(
            &mut RepoViewModel,
            String,
            String,
            &mut Context<RepoViewModel>,
        ) -> Task<JayResult<()>>,
        cx: &mut Context<Self>,
    ) {
        let name = text.trim().to_string();
        if name.is_empty() {
            self.show_toast(kind.name_required(), cx);
            return;
        }
        if !jayjay_core::is_valid_bookmark_name(&name) {
            self.show_toast(kind.invalid_name(&name), cx);
            return;
        }
        self.modal = None;
        let task = self
            .vm
            .update(cx, |vm, cx| create(vm, name.clone(), rev, cx));
        cx.spawn(async move |this, cx| {
            if task.await.is_ok() {
                let _ = this.update(cx, move |view, cx| {
                    view.show_toast(kind.created(&name), cx);
                });
            }
        })
        .detach();
    }

    pub(crate) fn close_text_modal(&mut self, cx: &mut Context<Self>) {
        self.close_modal(|modal| matches!(modal, RepoModal::Text(_)), cx);
    }

    /// Flips the modal's optional checkbox (currently only the split-files modal's "Parallel split"); a no-op if the open modal has none.
    pub fn toggle_text_modal_checkbox(&mut self, cx: &mut Context<Self>) {
        if let Some(RepoModal::Text(modal)) = &mut self.modal
            && let Some(checkbox) = modal.checkbox.as_mut()
        {
            checkbox.checked ^= true;
            cx.notify();
        }
    }

    pub(crate) fn start_text_modal_resize(
        &mut self,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        if let Some(RepoModal::Text(modal)) = &mut self.modal {
            modal.prompt.start_resize(position);
            cx.notify();
        }
    }

    pub(crate) fn resize_text_modal(
        &mut self,
        position: Point<Pixels>,
        viewport: Size<Pixels>,
        cx: &mut Context<Self>,
    ) {
        if let Some(RepoModal::Text(modal)) = &mut self.modal
            && modal.prompt.is_resizing()
        {
            modal.prompt.resize_to(position, viewport, cx);
            cx.notify();
        }
    }

    pub(crate) fn end_text_modal_resize(&mut self, cx: &mut Context<Self>) {
        if let Some(RepoModal::Text(modal)) = &mut self.modal
            && let Some(size) = modal.prompt.end_resize()
        {
            crate::app::config::update(cx, move |c| {
                c.layout.description_editor_width = size.width;
                c.layout.description_editor_body_height = size.body_height;
            });
            cx.notify();
        }
    }

    pub fn submit_text_modal(&mut self, cx: &mut Context<Self>) {
        let Some(RepoModal::Text(modal)) = &self.modal else {
            return;
        };
        let text = modal.prompt.text(cx);
        match modal.action.clone() {
            TextModalAction::EditDescription {
                working_copy: true, ..
            } if self.vm.read(cx).committing => {}
            TextModalAction::EditDescription { rev, .. } => {
                self.modal = None;
                let task = self
                    .vm
                    .update(cx, |vm, cx| vm.describe_change(rev, text, cx));
                task.detach();
            }
            TextModalAction::DiffEditDescription { session } => {
                self.modal = None;
                self.apply_diff_edit_description(session, text);
            }
            TextModalAction::CreateBookmark { rev } => {
                self.submit_create_ref(
                    RefKind::Bookmark,
                    &text,
                    rev,
                    RepoViewModel::create_bookmark,
                    cx,
                );
            }
            TextModalAction::CreateTag { rev } => {
                self.submit_create_ref(RefKind::Tag, &text, rev, RepoViewModel::create_tag, cx);
            }
            TextModalAction::RenameBookmark { old_name } => {
                self.submit_rename_bookmark(old_name, &text, cx);
            }
            TextModalAction::ReviewNote(target) => {
                if text.trim().is_empty() {
                    self.show_toast(jayjay_i18n::repo::note_cannot_be_empty(), cx);
                    return;
                }
                self.modal = None;
                self.save_review_note(target, text, cx);
            }
            TextModalAction::EditRepositoryAlias => {
                self.modal = None;
                self.save_repository_alias(text, cx);
            }
            TextModalAction::CreateWorkspace(parent) => {
                self.submit_create_workspace(parent, &text, cx);
            }
            TextModalAction::SplitFiles(request) => {
                let message = text.trim().to_owned();
                if message.is_empty() {
                    self.show_toast(jayjay_i18n::repo::description_required(), cx);
                    return;
                }
                let parallel = self
                    .text_modal()
                    .and_then(|m| m.checkbox.as_ref())
                    .is_some_and(|c| c.checked);
                self.modal = None;
                self.run_split_files(request, message, parallel, false, cx);
            }
        }
        cx.notify();
    }
}
#[derive(Clone, Copy)]
enum RefKind {
    Bookmark,
    Tag,
}

impl RefKind {
    fn name_required(self) -> String {
        match self {
            Self::Bookmark => jayjay_i18n::repo::bookmark_name_required(),
            Self::Tag => jayjay_i18n::repo::tag_name_required(),
        }
    }

    fn invalid_name(self, name: &str) -> String {
        match self {
            Self::Bookmark => jayjay_i18n::repo::invalid_bookmark_name(name),
            Self::Tag => jayjay_i18n::repo::invalid_tag_name(name),
        }
    }

    fn created(self, name: &str) -> String {
        match self {
            Self::Bookmark => jayjay_i18n::repo::created_bookmark(name),
            Self::Tag => jayjay_i18n::repo::created_tag(name),
        }
    }
}
