use super::RepoWindow;
use crate::diff::DetailMode;
use crate::repo::view_model::RepoViewModel;
#[cfg(not(target_os = "macos"))]
use crate::ui::app_menu::AppMenuState;
use crate::ui::context_menu::{ContextAction, ContextMenuItem, ContextMenuState, MenuLevel};
use crate::ui::icons::glyph;
use crate::ui::primitives::MenuHost;
use crate::windows::evolog::EvologView;
use crate::windows::file_history::FileHistoryView;
use gpui::SharedString;
use gpui::{App, ClipboardItem, Context, Pixels, Point};

impl MenuHost for RepoWindow {
    fn menu_open(&self) -> bool {
        self.overlays.context_menu.is_some()
    }
}

impl RepoWindow {
    #[cfg(not(target_os = "macos"))]
    /// Opens `menu_name` under its title with `selected` highlighted; does nothing until the title has been painted.
    pub(crate) fn open_named_app_menu(
        &mut self,
        menu_name: SharedString,
        selected: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        if !self.app_menu_titles.borrow().contains_key(&menu_name) {
            return;
        }
        self.overlays.context_menu = None;
        self.app_menu = Some(AppMenuState {
            menu_name,
            selected,
        });
        cx.notify();
    }

    #[cfg(not(target_os = "macos"))]
    pub(crate) fn app_menu_open(&self) -> bool {
        self.app_menu.is_some()
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn app_menu_open(&self) -> bool {
        false
    }

    #[cfg(not(target_os = "macos"))]
    pub(crate) fn open_app_menu_name(&self) -> Option<&SharedString> {
        self.app_menu.as_ref().map(|menu| &menu.menu_name)
    }

    #[cfg(not(target_os = "macos"))]
    pub(crate) fn close_app_menu(&mut self, cx: &mut Context<Self>) {
        if self.app_menu.take().is_some() {
            cx.notify();
        }
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn close_app_menu(&mut self, _cx: &mut Context<Self>) {}

    pub(crate) fn open_context_menu(
        &mut self,
        anchor: Point<Pixels>,
        items: Vec<ContextMenuItem>,
        cx: &mut Context<Self>,
    ) {
        if items.is_empty() {
            return;
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.app_menu = None;
        }
        self.overlays.context_menu = Some(ContextMenuState {
            anchor,
            items,
            submenu_index: None,
            selected_index: None,
            submenu_selected_index: None,
        });
        cx.notify();
    }

    pub(crate) fn hover_context_item(
        &mut self,
        level: MenuLevel,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(menu) = self.overlays.context_menu.as_mut() else {
            return;
        };
        match level {
            MenuLevel::Main => {
                let item = &menu.items[index];
                let submenu = (item.enabled && item.submenu_items().is_some()).then_some(index);
                if menu.selected_index == Some(index) && menu.submenu_index == submenu {
                    return;
                }
                menu.selected_index = Some(index);
                menu.submenu_index = submenu;
                menu.submenu_selected_index = None;
            }
            MenuLevel::Submenu => {
                if menu.submenu_selected_index == Some(index) {
                    return;
                }
                menu.submenu_selected_index = Some(index);
            }
        }
        cx.notify();
    }

    pub(crate) fn close_context_menu(&mut self, cx: &mut Context<Self>) {
        if self.overlays.context_menu.take().is_some() {
            cx.notify();
        }
    }

    pub fn dispatch_context_action(&mut self, action: ContextAction, cx: &mut Context<Self>) {
        self.dismiss_action_menus(&action, cx);
        match action {
            ContextAction::Noop => {}
            ContextAction::CopyText(text) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()))
            }
            ContextAction::OpenUrl(url) => crate::app::links::open_url(cx, url.as_ref()),
            ContextAction::CreateBookmark(rev) => self.open_create_bookmark(rev.to_string(), cx),
            ContextAction::CreateTag(rev) => self.open_create_tag(rev.to_string(), cx),
            ContextAction::PushTag(name) => {
                self.git_push(name.to_string(), RepoViewModel::push_tag, cx);
            }
            ContextAction::DeleteTag(name) => self.delete_tag(name.to_string(), cx),
            ContextAction::DeleteRemoteTag(name) => {
                self.request_remote_tag_delete(name.to_string(), cx)
            }
            ContextAction::OpenStackedPr(rev) => self.open_stacked_pr(rev.to_string(), cx),
            ContextAction::ResolveDivergence(change_id) => {
                self.open_converge(change_id.to_string(), cx)
            }
            ContextAction::UploadChange(rev) => {
                self.git_push(rev.to_string(), RepoViewModel::upload_change, cx);
            }
            ContextAction::UpdateFromGerrit(rev) => {
                self.git_push(rev.to_string(), RepoViewModel::update_from_gerrit, cx);
            }
            ContextAction::MoveBookmark { name, to_rev } => self.move_bookmark(name, to_rev, cx),
            ContextAction::PushBookmark(name) => {
                self.git_push_bookmark(name.to_string(), cx);
            }
            ContextAction::PullBookmark(name) => {
                self.git_pull_bookmark(name.to_string(), cx);
            }
            ContextAction::RenameBookmark(name) => self.open_rename_bookmark(name.to_string(), cx),
            ContextAction::DeleteBookmark { name, rev } => self.delete_bookmark(name, rev, cx),
            ContextAction::OpenPRForBookmark(name) => self.open_pr_for_bookmark(name, cx),
            ContextAction::NewChangeOnTop(parent) => {
                let task = self
                    .vm
                    .update(cx, |vm, cx| vm.new_change_on_top(parent.to_string(), cx));
                task.detach();
            }
            ContextAction::Change(action) => self.run_change_action(action, cx),
            ContextAction::AbandonChange(rev) => self.request_abandon(rev.to_string(), cx),
            ContextAction::EditDescription { rev, description } => {
                self.open_edit_description(rev.to_string(), description.to_string(), cx)
            }
            ContextAction::ShowAncestors(commit_id) => self.show_ancestors(&commit_id, cx),
            ContextAction::RestoreOperation(operation) => {
                self.restore_operation(operation.to_string(), cx)
            }
            ContextAction::CommitWorkingCopy(rev) => self.commit_working_copy_from_menu(&rev, cx),
            ContextAction::UpdateWorkspace => {
                self.vm
                    .update(cx, |vm, cx| vm.update_stale_workspace(cx))
                    .detach();
            }
            ContextAction::OpenEvologFor(rev) => {
                let Some(repo) = self.vm.read(cx).repo.clone() else {
                    return;
                };
                self.open_evolog_for(repo, rev, cx);
            }
            ContextAction::OpenFileHistoryFor(path) => {
                let Some(repo) = self.vm.read(cx).repo.clone() else {
                    return;
                };
                self.open_history_for(repo, path, cx);
            }
            ContextAction::ToggleAnnotateFor(path) => self.toggle_file_annotate(path, cx),
            ContextAction::ShowBookmarkDiff(request) => {
                self.vm
                    .update(cx, |vm, cx| vm.compare_changes(request.compare_state(), cx));
            }
            ContextAction::ShowCompare(compare) => {
                self.vm.update(cx, |vm, cx| vm.compare_changes(compare, cx))
            }
            ContextAction::FilterRevset(revset) => self.filter_revset(&revset, cx),
            ContextAction::TrackBookmark { name, remote } => self.track_bookmark(name, remote, cx),
            ContextAction::RevealChange(change_id) => self.reveal_change_id(change_id.as_ref(), cx),
            ContextAction::OpenInEditor { path, line } => {
                let repo_path = self.vm.read(cx).repo_path.to_string();
                crate::app::tools::open_in_editor(&repo_path, path.as_ref(), line, cx);
            }
            ContextAction::ShowInFileManager(path) => self.show_file_in_manager(path, cx),
            ContextAction::OpenWorkspaceAt(path) => self.open_workspace_at(path, cx),
            ContextAction::SetRepositoryPinned { path, pinned } => {
                crate::app::repositories::set_pinned_keep_listed(
                    cx,
                    std::path::Path::new(path.as_ref()),
                    pinned,
                );
            }
            ContextAction::ForgetWorkspace { name, path } => {
                self.forget_workspace(name.to_string(), path.map(|path| path.to_string()), cx)
            }
            ContextAction::DeleteWorkspace { name, path } => {
                self.request_workspace_delete(name.to_string(), path.to_string(), cx)
            }
            ContextAction::CreateWorkspace => self.open_create_workspace(cx),
            ContextAction::OpenDiffEdit => self.enter_diff_edit(cx),
            ContextAction::EditFileAtLine(line) => self.enter_selected_file_editor(Some(line), cx),
            ContextAction::ResolveConflict(resolution) => self.resolve_conflict(resolution, cx),
            ContextAction::AbandonSelectedLines(request) => {
                self.abandon_selected_diff_lines(request, cx)
            }
            ContextAction::FileBatch(action) => self.run_file_batch_action(action, cx),
            ContextAction::OpenAddReviewNote(request) => self.open_add_note_composer(request, cx),
            ContextAction::OpenEditReviewNote(note_id) => {
                self.open_edit_note_composer(note_id.to_string(), cx)
            }
            ContextAction::ResolveReviewNote(note_id) => {
                self.resolve_review_note(note_id.to_string(), cx)
            }
            ContextAction::DeleteReviewNote(note_id) => {
                self.delete_review_note(note_id.to_string(), cx)
            }
        }
        cx.notify();
    }

    fn dismiss_action_menus(&mut self, action: &ContextAction, cx: &mut Context<Self>) {
        self.overlays.context_menu = None;
        // A picker stays up for its menu, but like the SwiftUI panel it dismisses once an action other than a copy runs.
        if !matches!(action, ContextAction::CopyText(_)) {
            self.close_bookmark_picker(cx);
            self.close_repo_switcher(cx);
        }
    }

    fn open_workspace_at(&mut self, path: SharedString, cx: &mut Context<Self>) {
        let path = std::path::PathBuf::from(path.as_ref());
        cx.spawn(async move |_, cx| {
            cx.update(|cx| {
                crate::repo::window::open_repo_window(path, cx);
            });
        })
        .detach();
    }

    fn show_file_in_manager(&mut self, path: SharedString, cx: &mut Context<Self>) {
        let repo_path = self.vm.read(cx).repo_path.to_string();
        if !crate::app::tools::show_in_file_manager(&repo_path, Some(path.as_ref())) {
            self.show_toast(jayjay_i18n::menu::file_could_not_be_shown_in(), cx);
        }
    }

    fn track_bookmark(&mut self, name: String, remote: String, cx: &mut Context<Self>) {
        self.close_bookmark_picker(cx);
        let task = self.vm.update(cx, |vm, cx| {
            vm.bookmark_write(move |repo| repo.track_bookmark(&name, &remote), cx)
        });
        cx.spawn(async move |this, cx| {
            if let Err(error) = task.await {
                let _ = this.update(cx, |view, cx| {
                    view.show_toast(crate::app::error_text(error), cx);
                });
            }
        })
        .detach();
    }

    fn toggle_file_annotate(&mut self, path: SharedString, cx: &mut Context<Self>) {
        let target_ix = self
            .vm
            .read(cx)
            .files
            .as_ref()
            .and_then(|files| files.iter().position(|h| h.path.as_str() == path.as_ref()));
        let vm = self.vm.read(cx);
        let switches_file = target_ix.is_some() && target_ix != vm.selected_file_ix;
        let annotating = matches!(vm.detail_mode, DetailMode::Annotate);
        if let Some(ix) = target_ix {
            self.select_file(ix, cx);
        }
        if !(annotating && switches_file) {
            self.toggle_annotate(cx);
        }
    }

    fn open_history_for(
        &self,
        repo: std::sync::Arc<jayjay_core::Repo>,
        path: SharedString,
        cx: &mut Context<Self>,
    ) {
        let path_string = path.to_string();
        let parent = cx.entity();
        let vm = self.vm.clone();
        cx.spawn(async move |_, cx| {
            cx.update(|cx| {
                FileHistoryView::open(repo, path_string, parent, vm, cx);
            });
        })
        .detach();
    }

    fn open_evolog_for(
        &self,
        repo: std::sync::Arc<jayjay_core::Repo>,
        rev: SharedString,
        cx: &mut Context<Self>,
    ) {
        let vm = self.vm.read(cx);
        let target = vm
            .graph
            .changes
            .iter()
            .find(|change| change.selection_revision() == rev.as_ref())
            .cloned();
        let rev_string = rev.to_string();
        let repo_vm = self.vm.clone();
        cx.spawn(async move |_, cx| {
            cx.update(|cx| {
                EvologView::open(repo, rev_string, repo_vm, target, cx);
            });
        })
        .detach();
    }

    pub(crate) fn build_file_menu(path: &str, cx: &App) -> Vec<ContextMenuItem> {
        let basename = path.rsplit('/').next().unwrap_or(path).to_owned();
        vec![
            ContextMenuItem::new(
                crate::app::tools::open_in_editor_label(cx),
                glyph::PENCIL,
                ContextAction::OpenInEditor {
                    path: path.to_owned().into(),
                    line: None,
                },
            ),
            ContextMenuItem::new(
                crate::platform::show_in_file_manager_label(),
                glyph::FOLDER,
                ContextAction::ShowInFileManager(path.to_owned().into()),
            ),
            ContextMenuItem::new(
                jayjay_i18n::menu::annotate(),
                glyph::FILE_CODE,
                ContextAction::ToggleAnnotateFor(path.to_owned().into()),
            ),
            ContextMenuItem::new(
                jayjay_i18n::menu::show_history(),
                glyph::HISTORY,
                ContextAction::OpenFileHistoryFor(path.to_owned().into()),
            ),
            ContextMenuItem::new(
                jayjay_i18n::menu::copy_path(),
                glyph::COPY,
                ContextAction::CopyText(path.to_owned().into()),
            )
            .with_shortcut('c'),
            ContextMenuItem::new(
                jayjay_i18n::menu::copy_filename(),
                glyph::COPY,
                ContextAction::CopyText(basename.into()),
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use crate::app::config::{AppConfig, AppConfigStore};

    #[gpui::test]
    fn file_menu_uses_configured_editor_name(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            let mut cfg = AppConfig::default();
            cfg.tools.external_editor = "zed".to_owned();
            cx.set_global(AppConfigStore::new(cfg));

            let items = crate::repo::window::RepoWindow::build_file_menu("src/main.rs", cx);
            assert_eq!(items[0].label.as_ref(), "Open in Zed");
        });
    }
}
