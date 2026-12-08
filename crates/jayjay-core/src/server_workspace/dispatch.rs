// New repository operations are unavailable to JJ Server until explicitly implemented as reads.
macro_rules! server_read {
    ($s:expr, check_revset, $rev:expr) => {
        $s.expanded_revset($rev).map(|_| ())
    };
    ($s:expr, log_graph, $rev:expr) => {
        $s.log_graph($rev)
    };
    ($s:expr, log, $rev:expr) => {
        $s.log($rev)
    };
    ($s:expr, show_summary, $rev:expr) => {
        $s.detail($rev, false)
    };
    ($s:expr, show_summary_deferring_renames, $rev:expr) => {
        $s.detail($rev, false)
    };
    ($s:expr, show, $rev:expr) => {
        $s.detail($rev, true)
    };
    ($s:expr, show_file, $rev:expr, $path:expr) => {
        $s.file($rev, $path)
    };
    ($s:expr, show_file_raw, $rev:expr, $path:expr) => {
        $s.file($rev, $path)
    };
    ($s:expr, repository_context) => {
        Ok(RepositoryContext {
            vocabulary: $s.vocabulary().unwrap_or_default(),
            fix_unavailable_reason: Some(jayjay_i18n::repo::server_action_unavailable()),
            ..Default::default()
        })
    };
    ($s:expr, list_bookmarks) => {
        Ok(vec![])
    };
    ($s:expr, list_tags) => {
        Ok(vec![])
    };
    ($s:expr, workspace_list) => {
        Ok(vec![])
    };
    ($s:expr, git_lfs_paths, $paths:expr) => {
        Ok(vec![])
    };
    ($s:expr, resolve_list, $rev:expr) => {
        Ok(vec![])
    };
    ($s:expr, diff_file_stats, $rev:expr, $ignore:expr) => {
        Ok(vec![])
    };
    ($s:expr, check_remote_updates, $sync:expr) => {
        Ok(vec![])
    };
    ($s:expr, shutdown_bisect) => {
        Ok(())
    };
    ($s:expr, $name:ident $(,$arg:expr)*) => {
        Err(JayError::refused(
            jayjay_i18n::repo::server_action_unavailable(),
        ))
    };
}
macro_rules! server_value {
    ($s:expr, revset_vocabulary, $bookmarks:expr) => {
        $s.vocabulary().unwrap_or_default()
    };
    ($s:expr, fix_unavailable_reason) => {
        Some(jayjay_i18n::repo::server_action_unavailable())
    };
    ($s:expr, default_revset_preset) => {
        crate::revset_presets()
            .into_iter()
            .find(|p| p.revset == "all()")
            .unwrap()
    };
    ($s:expr, workspace_presence) => {
        WorkspacePresence::Exists
    };
    ($s:expr, $name:ident $(, $arg:expr)*) => {
        Default::default()
    };
}

pub(crate) use {server_read, server_value};
