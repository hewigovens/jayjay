use crate::*;

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct RepositoryContext {
    pub bookmarks: Vec<BookmarkInfo>,
    pub tags: Vec<TagInfo>,
    pub vocabulary: RevsetVocabulary,
    pub workspaces: Option<Vec<WorkspaceInfo>>,
    pub trunk_name: String,
    pub pr_host_name: Option<String>,
    /// The URL itself is fetched on demand, where the SSH client validates it.
    #[serde(default)]
    pub has_web_remote: bool,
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

impl crate::repo::Repo {
    pub(crate) fn repository_context(&self) -> JayResult<RepositoryContext> {
        let bookmarks = self.list_bookmarks()?;
        let vocabulary = self.revset_vocabulary(&bookmarks);
        Ok(RepositoryContext {
            bookmarks,
            vocabulary,
            tags: self.list_tags()?,
            workspaces: self.workspace_list().ok(),
            trunk_name: self.trunk_name(),
            pr_host_name: self.pr_host_name(),
            has_web_remote: self.remote_web_url().is_some(),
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
