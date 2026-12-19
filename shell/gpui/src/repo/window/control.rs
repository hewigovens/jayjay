use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpui::{App, AppContext, AsyncApp, Context, WeakEntity};
use jayjay_core::Repo;
use jayjay_core::app_control::{RepositoryLink, WindowState};
use jayjay_core::repositories::normalize_repository_path;

use super::open::{open_repo_window_then, repo_views, repo_views_at};
use super::view::RepoWindow;

const SETTLE_POLL: Duration = Duration::from_millis(20);
const SETTLE_POLLS: u32 = 1500;

pub(super) fn unix_millis_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as u64)
}

fn closed<E>(_: E) -> String {
    "The repository window closed.".to_owned()
}

impl RepoWindow {
    /// The window showing the repository, or without a path the one activated most recently.
    pub fn controlled(repo: Option<&str>, cx: &App) -> Option<WeakEntity<Self>> {
        let view = match repo {
            Some(path) => {
                let path = Path::new(path);
                let root = jayjay_core::enclosing_workspace_root(path)
                    .unwrap_or_else(|| normalize_repository_path(path));
                repo_views_at(&root, cx).into_iter().next()?
            }
            None => repo_views(cx)
                .into_iter()
                .max_by_key(|view| view.read(cx).activated_at)?,
        };
        Some(view.downgrade())
    }

    pub fn control_state(&self, cx: &App) -> WindowState {
        let vm = self.vm.read(cx);
        let mut selected_change_ids: Vec<String> = Vec::new();
        for revision in vm.selected_revisions() {
            let change = vm
                .graph
                .changes
                .iter()
                .find(|change| change.selection_revision() == revision);
            if let Some(change) = change
                && !selected_change_ids.contains(&change.change_id.id)
            {
                selected_change_ids.push(change.change_id.id.clone());
            }
        }
        WindowState {
            path: vm.repo_path.to_string(),
            revset: vm.revset().to_owned(),
            selected_change_ids,
            error_message: vm.error.as_ref().map(ToString::to_string),
            notice: self
                .feedback
                .toast
                .as_ref()
                .map(|toast| toast.message.to_string()),
            activated_at: self.activated_at,
            tabs: crate::app::config::current(cx).layout.repo_tabs,
        }
    }

    pub async fn navigate(
        repo: Option<String>,
        revset: Option<String>,
        change: Option<String>,
        file: Option<String>,
        cx: &mut AsyncApp,
    ) -> Result<WindowState, String> {
        let view = match repo {
            Some(path) => Self::opened(path, cx).await?,
            None => cx
                .update(|cx| Self::controlled(None, cx))
                .ok_or("No repository is open.")?,
        };
        Self::settled(&view, cx).await?;
        if let Some(revset) = revset {
            Self::show_revset(&view, &revset, cx).await?;
        }
        if let Some(change) = change {
            Self::select_revision(&view, &change, cx).await?;
        }
        if let Some(file) = file {
            view.update(cx, |view, cx| view.show_file(&file, cx))
                .map_err(closed)??;
        }
        view.read_with(cx, |view, cx| view.control_state(cx))
            .map_err(closed)
    }

    /// Opens the link's repository and follows its revset, change and file in order; the first step that fails shows as the window's error.
    pub async fn follow(link: RepositoryLink, cx: &mut AsyncApp) -> Result<WindowState, String> {
        let view = Self::opened(link.path, cx).await?;
        // A link that only names a repository has no step to wait for, so whoever launched it is not held until the repository loads.
        if link.revset.is_some() || link.change.is_some() || link.file.is_some() {
            Self::settled(&view, cx).await?;
        }
        let failure = if let Some(revset) = &link.revset
            && Self::show_revset(&view, revset, cx).await.is_err()
        {
            Some(jayjay_i18n::repo::link_revset_failed(revset))
        } else if let Some(change) = &link.change
            && Self::select_revision(&view, change, cx).await.is_err()
        {
            Some(jayjay_i18n::repo::link_change_failed(change))
        } else if let Some(file) = &link.file
            && !matches!(
                view.update(cx, |view, cx| view.show_file(file, cx)),
                Ok(Ok(()))
            )
        {
            Some(jayjay_i18n::repo::link_file_failed(file))
        } else {
            None
        };
        view.update(cx, |view, cx| {
            if let Some(failure) = failure {
                view.show_error(failure, cx);
            }
            view.control_state(cx)
        })
        .map_err(closed)
    }

    async fn show_revset(
        view: &WeakEntity<Self>,
        revset: &str,
        cx: &mut AsyncApp,
    ) -> Result<(), String> {
        if !revset.trim().is_empty() {
            let repo = Self::repo(view, cx)?;
            let checked = revset.to_owned();
            cx.background_spawn(async move { repo.check_revset(&checked) })
                .await
                .map_err(|error| crate::app::error_text(&error))?;
        }
        view.update(cx, |view, cx| view.apply_revset(revset, cx))
            .map_err(closed)?;
        Self::settled(view, cx).await?;
        let error = view
            .read_with(cx, |view, cx| view.vm.read(cx).error.clone())
            .map_err(closed)?;
        error.map_or(Ok(()), |error| Err(error.to_string()))
    }

    fn show_file(&mut self, path: &str, cx: &mut Context<Self>) -> Result<(), String> {
        let (show_review, change_id) = self.review_file_context(cx);
        let vm = self.vm.read(cx);
        let files = vm
            .selected_change_for_file_ops()
            .and(vm.files.clone())
            .unwrap_or_default();
        let Some(ix) = files.iter().position(|hunk| hunk.path == path) else {
            return Err(format!("{path} is not a file of the selected change."));
        };
        let visible = Arc::new(self.visible_indices(&files, change_id.as_deref(), show_review, cx));
        if !visible.contains(&ix) {
            return Err(format!("The file list could not show {path}."));
        }
        self.select_file(ix, cx);
        let tree_mode = crate::app::config::current(cx).diff.tree_file_list;
        self.reveal_file(ix, &files, &visible, tree_mode);
        Ok(())
    }

    pub(crate) async fn opened(
        path: String,
        cx: &mut AsyncApp,
    ) -> Result<WeakEntity<Self>, String> {
        let candidate = PathBuf::from(&path);
        let root = cx
            .background_spawn(async move { jayjay_core::enclosing_workspace_root(&candidate) })
            .await
            .ok_or_else(|| {
                format!("Cannot open repository at {path}: it is not in a jj workspace.")
            })?;
        let (opened, view) = flume::bounded(1);
        cx.update(|cx| {
            open_repo_window_then(
                root,
                move |_, cx| {
                    let _ = opened.send(cx.entity().downgrade());
                },
                cx,
            );
        });
        view.recv_async()
            .await
            .map_err(|_| "The repository window did not open.".to_owned())
    }

    fn repo(view: &WeakEntity<Self>, cx: &mut AsyncApp) -> Result<Arc<Repo>, String> {
        view.read_with(cx, |view, cx| view.vm.read(cx).repo.clone())
            .map_err(closed)?
            .ok_or_else(|| "The repository is not open.".to_owned())
    }

    pub(crate) async fn settled(view: &WeakEntity<Self>, cx: &mut AsyncApp) -> Result<(), String> {
        for _ in 0..SETTLE_POLLS {
            let (is_open, is_loading, error) = view
                .read_with(cx, |view, cx| {
                    let vm = view.vm.read(cx);
                    (
                        vm.repo.is_some(),
                        vm.loading.refreshing || vm.loading.files,
                        vm.error.clone(),
                    )
                })
                .map_err(closed)?;
            match (is_open, error) {
                (true, _) if !is_loading => return Ok(()),
                (false, Some(error)) => return Err(error.to_string()),
                _ => cx.background_executor().timer(SETTLE_POLL).await,
            }
        }
        Err("JayJay did not finish loading within 30 seconds.".to_owned())
    }

    /// The commit ID of the one change the revision expression names.
    pub(crate) async fn resolved(
        view: &WeakEntity<Self>,
        change: &str,
        cx: &mut AsyncApp,
    ) -> Result<String, String> {
        let repo = Self::repo(view, cx)?;
        let expression = format!("latest({change}, 2)");
        let resolved = cx
            .background_spawn(async move { repo.log(&expression) })
            .await;
        match resolved.as_deref() {
            Ok([only]) => Ok(only.commit_id.id.clone()),
            Ok([]) | Err(_) => Err(format!("No change matches {change}.")),
            Ok(_) => Err(format!("{change} matches more than one change.")),
        }
    }

    async fn select_revision(
        view: &WeakEntity<Self>,
        change: &str,
        cx: &mut AsyncApp,
    ) -> Result<(), String> {
        let commit_id = Self::resolved(view, change, cx).await?;
        view.update(cx, |view, cx| {
            let changes = &view.vm.read(cx).graph.changes;
            if !changes.iter().any(|shown| shown.commit_id.id == commit_id) {
                return Err(format!("{change} is not shown by the current revset."));
            }
            view.reveal_change_id(&commit_id, cx);
            Ok(())
        })
        .map_err(closed)??;
        Self::settled(view, cx).await?;
        view.read_with(cx, |view, cx| {
            let vm = view.vm.read(cx);
            match &vm.error {
                Some(error) => Err(error.to_string()),
                None if vm.selected_change().map(|shown| &shown.commit_id.id)
                    != Some(&commit_id) =>
                {
                    Err("The selection changed before the change loaded.".to_owned())
                }
                None => Ok(()),
            }
        })
        .map_err(closed)?
    }
}
