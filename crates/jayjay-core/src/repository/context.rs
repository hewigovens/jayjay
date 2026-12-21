use super::backend::match_backend;
use crate::repo::{AvatarLookups, RepoHost};
use crate::*;
use std::sync::Arc;

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct RepositoryContext {
    pub bookmarks: Vec<BookmarkInfo>,
    pub tags: Vec<TagInfo>,
    pub vocabulary: RevsetVocabulary,
    pub workspaces: Option<Vec<WorkspaceInfo>>,
    pub trunk_name: String,
    pub pr_host_name: Option<String>,
    #[serde(default)]
    pub has_web_remote: bool,
    #[serde(default)]
    pub github_remote: Option<String>,
    pub upload_title: Option<String>,
    pub gerrit_update_title: Option<String>,
    pub fix_unavailable_reason: Option<String>,
    pub working_copy_stats: Option<DiffStats>,
    pub operation: String,
    #[serde(default)]
    pub undo: UndoState,
    #[serde(default)]
    pub operations: RecentOperations,
    pub bisect_state: Option<BisectState>,
    /// Tracked bookmarks the last remote check found moved, as `name@remote`.
    #[serde(default)]
    pub remote_updates: Vec<String>,
}

impl Repo {
    pub fn repository_context(&self) -> JayResult<RepositoryContext> {
        let mut context: RepositoryContext = match_backend!(&self.backend,
            Local(repo) => repo.repository_context()?,
            Remote(repo) => repo.call("repository_context", vec![], None, true)?,
            Server(repo) => return crate::server_workspace::dispatch::server_read!(repo, repository_context),
        );
        // Older SSH helpers report only the forge name.
        if self.is_remote()
            && context.github_remote.is_none()
            && context.pr_host_name.as_deref() == Some(RepoHost::GitHub.display_name())
        {
            context.github_remote = self.remote_web_url();
        }
        let mut avatars = self.avatars.lock().unwrap_or_else(|e| e.into_inner());
        if avatars.remote != context.github_remote {
            *avatars = Arc::new(AvatarLookups::new(context.github_remote.clone()));
        }
        Ok(context)
    }
}

impl crate::repo::Repo {
    pub(crate) fn repository_context(&self) -> JayResult<RepositoryContext> {
        let bookmarks = self.list_bookmarks()?;
        let vocabulary = self.revset_vocabulary(&bookmarks);
        let remote = self.remote_web_url();
        Ok(RepositoryContext {
            bookmarks,
            vocabulary,
            tags: self.list_tags()?,
            workspaces: self.workspace_list().ok(),
            trunk_name: self.trunk_name(),
            pr_host_name: self.pr_host_name(),
            has_web_remote: remote.is_some(),
            github_remote: remote.filter(|url| url.starts_with("https://github.com/")),
            upload_title: self.upload_title(),
            gerrit_update_title: self.gerrit_update_title(),
            fix_unavailable_reason: self.fix_unavailable_reason(),
            working_copy_stats: self.diff_stats("@").ok(),
            operation: self.current_operation_description(),
            undo: self.undo_state(),
            operations: self.recent_operations(),
            bisect_state: self.bisect_state(),
            remote_updates: self.remote_updates(),
        })
    }
}
