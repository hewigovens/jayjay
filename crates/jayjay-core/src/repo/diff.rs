mod content;
mod copies;
mod copy_cache;
mod current_text;
mod entry;
mod materialize;

use std::sync::Arc;

use futures::TryStreamExt as _;
use jayjay_primitives::hex_sha256;
#[cfg(feature = "review-server")]
use jj_lib::backend::TreeValue;
use jj_lib::backend::{CommitId, MergedTreeValueExt as _};
use jj_lib::commit::Commit;
use jj_lib::copies::CopyRecords;
use jj_lib::matchers::FilesMatcher;
use jj_lib::merged_tree::MergedTree;
use jj_lib::repo::{ReadonlyRepo, Repo as _};
use jj_lib::repo_path::RepoPath;

use crate::types::*;

use self::copies::{SourceLookup, apply_copy_records, is_rename_target};
pub(super) use self::copy_cache::CopyRecordsCache;
use self::entry::{
    compute_review_identity, first_diff_content, materialize_diff_content, source_values,
};
use super::Repo;
use super::support::block_on_result;

pub(super) struct TreePair {
    repo: Arc<ReadonlyRepo>,
    before: MergedTree,
    after: MergedTree,
    copy_endpoints: Vec<(CommitId, CommitId)>,
}

impl TreePair {
    fn between(repo: Arc<ReadonlyRepo>, from: &Commit, to: &Commit) -> Self {
        TreePair {
            repo,
            before: from.tree(),
            after: to.tree(),
            copy_endpoints: vec![(from.id().clone(), to.id().clone())],
        }
    }

    #[cfg(feature = "review-server")]
    pub(super) fn mode_change(
        &self,
        file: &DiffHunk,
    ) -> JayResult<Option<(&'static str, &'static str)>> {
        if matches!(file.hunk_type, HunkType::Added | HunkType::Removed) {
            return Ok(None);
        }
        let mode = |tree: &MergedTree, path: &str| -> JayResult<_> {
            let path = RepoPath::from_internal_string(path)
                .map_err(|e| JayError::review(e.to_string()))?;
            let value = block_on_result("read file mode", tree.path_value(path))?;
            Ok(match value.into_resolved() {
                Ok(Some(TreeValue::File { executable, .. })) => {
                    Some(if executable { "100755" } else { "100644" })
                }
                _ => None,
            })
        };
        let before = mode(&self.before, file.moved_from().unwrap_or(&file.path))?;
        let after = mode(&self.after, &file.path)?;
        Ok(before.zip(after).filter(|(old, new)| old != new))
    }

    fn load_copies(&self, cache: &CopyRecordsCache) -> JayResult<CopyRecords> {
        let store = self.repo.store();
        let mut copies = CopyRecords::default();
        for endpoints in &self.copy_endpoints {
            let records = cache.get_or_load(endpoints, || {
                block_on_result("load copy records", async {
                    store
                        .get_copy_records(None, &endpoints.0, &endpoints.1)?
                        .try_collect::<Vec<_>>()
                        .await
                })
            })?;
            copies.add_records(records.iter().cloned());
        }
        Ok(copies)
    }

    fn apply_copies(&self, cache: &CopyRecordsCache, hunks: &mut Vec<DiffHunk>) -> JayResult<()> {
        apply_copy_records(hunks, &self.load_copies(cache)?, self)
    }

    fn sourced_hunk_type(
        &self,
        cache: &CopyRecordsCache,
        source: &RepoPath,
        target: &RepoPath,
    ) -> JayResult<HunkType> {
        let source_after = block_on_result("load source after", self.after.path_value(source))?;
        let removed = source_after.is_absent() || source_after.is_tree();
        if removed && is_rename_target(&self.load_copies(cache)?, source, target, self)? {
            Ok(HunkType::Renamed)
        } else {
            Ok(HunkType::Copied)
        }
    }

    /// Past this many added-file and source-file pairs, a summary can show its files before their renames are known.
    const DEFERRED_RENAME_PAIRS: usize = 10_000;

    fn renames_are_slow(&self, cache: &CopyRecordsCache, hunks: &[DiffHunk]) -> bool {
        let count = |matches: fn(HunkType) -> bool| {
            hunks.iter().filter(|hunk| matches(hunk.hunk_type)).count()
        };
        let added = count(|kind| kind == HunkType::Added);
        let sources = count(|kind| matches!(kind, HunkType::Removed | HunkType::Modified));
        added * sources > Self::DEFERRED_RENAME_PAIRS
            && !self
                .copy_endpoints
                .iter()
                .all(|endpoints| cache.contains(endpoints))
    }
}

impl SourceLookup for TreePair {
    fn exists_before(&self, path: &RepoPath) -> JayResult<bool> {
        let before = block_on_result("load source", self.before.path_value(path))?;
        Ok(!before.is_absent() && !before.is_tree())
    }

    fn matches_source(&self, source: &RepoPath, target: &RepoPath) -> JayResult<bool> {
        let source = block_on_result("load source", self.before.path_value(source))?;
        let target = block_on_result("load target", self.after.path_value(target))?;
        Ok(source == target)
    }
}

fn hunk_line_stats(hunk: &DiffHunk, ignore_whitespace: bool) -> FileDiffStats {
    let old = hunk.old.content.as_deref();
    let new = hunk.new.content.as_deref();
    // The canonical classifier covers every core placeholder (symlink, too-large, ...), unlike jj_diff's narrower display set.
    let editable = |text: Option<&str>| text.is_none_or(crate::placeholder::is_editable_text);
    let (insertions, deletions) = if editable(old) && editable(new) {
        jj_diff::count_changed_lines(
            old.unwrap_or_default(),
            new.unwrap_or_default(),
            ignore_whitespace,
        )
    } else {
        (0, 0)
    };
    FileDiffStats {
        path: hunk.path.clone(),
        insertions,
        deletions,
    }
}

impl Repo {
    pub(super) fn commit_tree_pair(&self, rev: &str) -> JayResult<TreePair> {
        let repo = self.get_repo();
        let commit = self.resolve_commit(&repo, rev)?;
        self.parent_tree_pair(repo, &commit)
    }

    fn parent_tree_pair(&self, repo: Arc<ReadonlyRepo>, commit: &Commit) -> JayResult<TreePair> {
        let before = self.load_parent_tree(&repo, commit, "load parent tree")?;
        let copy_endpoints = commit
            .parent_ids()
            .iter()
            .map(|parent| (parent.clone(), commit.id().clone()))
            .collect();
        Ok(TreePair {
            repo,
            before,
            after: commit.tree(),
            copy_endpoints,
        })
    }

    fn commit_trees(&self, rev: &str) -> JayResult<(TreePair, ChangeInfo)> {
        let repo = self.get_repo();
        let commit = self.resolve_commit(&repo, rev)?;
        let info = self.commit_to_change_info(&repo, &commit, &self.immutability(&repo))?;
        Ok((self.parent_tree_pair(repo, &commit)?, info))
    }

    fn interdiff_tree_pair(&self, from_rev: &str, to_rev: &str) -> JayResult<TreePair> {
        let repo = self.get_repo();
        let from_commit = self.resolve_commit(&repo, from_rev)?;
        let to_commit = self.resolve_commit(&repo, to_rev)?;
        Ok(TreePair::between(repo, &from_commit, &to_commit))
    }

    fn interdiff_trees(&self, from_rev: &str, to_rev: &str) -> JayResult<(TreePair, ChangeInfo)> {
        let repo = self.get_repo();
        let from_commit = self.resolve_commit(&repo, from_rev)?;
        let to_commit = self.resolve_commit(&repo, to_rev)?;
        let info = self.commit_to_change_info(&repo, &to_commit, &self.immutability(&repo))?;
        Ok((TreePair::between(repo, &from_commit, &to_commit), info))
    }

    fn parse_named_diff_path(
        &self,
        role: &str,
        path: &str,
    ) -> JayResult<jj_lib::repo_path::RepoPathBuf> {
        self.parse_repo_path(path).map_err(|error| match error {
            JayError::Internal { message } => JayError::Internal {
                message: message.replacen("invalid path", &format!("invalid {role} path"), 1),
            },
            other => other,
        })
    }

    /// Fast: returns change info + file list WITHOUT content.
    pub fn show_summary(&self, rev: &str) -> JayResult<ChangeDetail> {
        self.summary(rev, false)
    }

    /// `show_summary` that leaves renames out when detecting them would hold up the file list, and says so in `renames_pending`; `show_summary` then completes it.
    pub fn show_summary_deferring_renames(&self, rev: &str) -> JayResult<ChangeDetail> {
        self.summary(rev, true)
    }

    fn summary(&self, rev: &str, defers_slow_renames: bool) -> JayResult<ChangeDetail> {
        let (trees, info) = self.commit_trees(rev)?;
        let mut diff = self.diff_paths(&trees)?;
        let renames_pending =
            defers_slow_renames && trees.renames_are_slow(&self.copy_records, &diff);
        if !renames_pending {
            trees.apply_copies(&self.copy_records, &mut diff)?;
        }
        if info.has_conflict {
            for (path, supported) in self.conflict_summaries(rev)? {
                if let Some(hunk) = diff.iter_mut().find(|hunk| hunk.path == path) {
                    hunk.supports_conflict_editor = supported;
                } else {
                    diff.push(conflict_summary_hunk(path, supported));
                }
            }
        }
        Ok(ChangeDetail {
            info,
            diff,
            renames_pending,
        })
    }

    /// Full: returns change info + file list WITH content (slow for large changesets).
    pub fn show(&self, rev: &str) -> JayResult<ChangeDetail> {
        let (trees, info) = self.commit_trees(rev)?;
        let diff = self.diff_all_files(&trees)?;
        Ok(ChangeDetail {
            info,
            diff,
            renames_pending: false,
        })
    }

    /// A file's text at `rev` with conflict markers materialized; empty when the path is absent. Binary, oversized and non-file paths yield the diff view's placeholder text rather than raw bytes.
    pub fn file_content(&self, rev: &str, path: &str) -> JayResult<String> {
        let repo = self.get_repo();
        let commit = self.resolve_commit(&repo, rev)?;
        let repo_path = self.parse_repo_path(path)?;
        Ok(self
            .materialize_path_text(&repo, &commit.tree(), repo_path.as_ref())?
            .unwrap_or_default())
    }

    /// Show a single file's diff content — only materializes that one file.
    pub fn show_file(&self, rev: &str, path: &str) -> JayResult<DiffHunk> {
        let trees = self.commit_tree_pair(rev)?;
        self.diff_single_file(&trees, path)
    }

    pub fn show_file_rename(
        &self,
        rev: &str,
        old_path: &str,
        new_path: &str,
    ) -> JayResult<DiffHunk> {
        self.show_file_rename_with_mode(rev, old_path, new_path, DiffProjectionMode::Processed)
    }

    fn show_file_rename_with_mode(
        &self,
        rev: &str,
        old_path: &str,
        new_path: &str,
        projection_mode: DiffProjectionMode,
    ) -> JayResult<DiffHunk> {
        let trees = self.commit_tree_pair(rev)?;
        self.load_sourced_file(&trees, old_path, new_path, projection_mode)
    }

    fn load_sourced_file(
        &self,
        trees: &TreePair,
        old_path: &str,
        new_path: &str,
        projection_mode: DiffProjectionMode,
    ) -> JayResult<DiffHunk> {
        let source = self.parse_named_diff_path("old", old_path)?;
        let target = self.parse_named_diff_path("new", new_path)?;
        let hunk_type = trees.sourced_hunk_type(&self.copy_records, &source, &target)?;
        self.diff_sourced_file_with_mode(trees, hunk_type, old_path, new_path, projection_mode)
    }

    fn diff_sourced_file_with_mode(
        &self,
        trees: &TreePair,
        hunk_type: HunkType,
        old_path: &str,
        new_path: &str,
        projection_mode: DiffProjectionMode,
    ) -> JayResult<DiffHunk> {
        let old_repo_path = self.parse_named_diff_path("old", old_path)?;
        let new_repo_path = self.parse_named_diff_path("new", new_path)?;

        let source = source_values(trees, &old_repo_path)?;
        let old_content =
            materialize_diff_content(trees, &old_repo_path, source.clone(), projection_mode)?;
        let old_identity = compute_review_identity(&source, old_content.projection.as_ref());

        let new_matcher = FilesMatcher::new(std::iter::once(new_repo_path.as_ref()));
        let new_diff = first_diff_content(trees, &new_matcher, projection_mode)?;
        let (new, new_identity, projection, supports_file_editor) = new_diff
            .map(|(_, content, identity)| {
                (
                    content.new,
                    identity,
                    content.projection,
                    content.supports_file_editor,
                )
            })
            .unwrap_or_default();

        let review_identity = if hunk_type == HunkType::Renamed {
            hex_sha256(format!("rename|{old_identity}|{new_identity}").as_bytes())
        } else {
            new_identity
        };
        Ok(DiffHunk {
            path: new_repo_path.as_internal_file_string().to_owned(),
            old_path: Some(old_repo_path.as_internal_file_string().to_owned()),
            old: old_content.old,
            new,
            hunk_type,
            supports_conflict_editor: false,
            supports_file_editor,
            review_identity,
            projection,
            matches_source: trees.matches_source(&old_repo_path, &new_repo_path)?,
        })
    }

    pub fn show_file_raw(&self, rev: &str, path: &str) -> JayResult<DiffHunk> {
        let trees = self.commit_tree_pair(rev)?;
        self.diff_single_file_with_mode(&trees, path, DiffProjectionMode::Raw)
    }

    pub fn show_file_rename_raw(
        &self,
        rev: &str,
        old_path: &str,
        new_path: &str,
    ) -> JayResult<DiffHunk> {
        self.show_file_rename_with_mode(rev, old_path, new_path, DiffProjectionMode::Raw)
    }

    /// Totals of the per-file counts the detail header shows, so the two agree and neither spawns `jj diff --stat`.
    pub fn diff_stats(&self, rev: &str) -> JayResult<DiffStats> {
        let files = self.diff_file_stats(rev, false)?;
        Ok(DiffStats {
            files_changed: files.len() as u32,
            insertions: files.iter().map(|file| file.insertions).sum(),
            deletions: files.iter().map(|file| file.deletions).sum(),
        })
    }

    /// Per-file line counts for the revision, matching what Diff Edit presents: raw (unprojected) text, rename-aware, placeholder-only sides counted as zero.
    pub fn diff_file_stats(
        &self,
        rev: &str,
        ignore_whitespace: bool,
    ) -> JayResult<Vec<FileDiffStats>> {
        let trees = self.commit_tree_pair(rev)?;
        self.diff_file_stats_walk(&trees, ignore_whitespace)
    }

    /// Fast: file list between two arbitrary revisions WITHOUT content.
    pub fn interdiff_summary(&self, from_rev: &str, to_rev: &str) -> JayResult<ChangeDetail> {
        let (trees, info) = self.interdiff_trees(from_rev, to_rev)?;
        let diff = self.diff_file_list(&trees)?;
        Ok(ChangeDetail {
            info,
            diff,
            renames_pending: false,
        })
    }

    pub fn interdiff_file(&self, from_rev: &str, to_rev: &str, path: &str) -> JayResult<DiffHunk> {
        let trees = self.interdiff_tree_pair(from_rev, to_rev)?;
        self.diff_single_file(&trees, path)
    }

    pub fn interdiff_file_raw(
        &self,
        from_rev: &str,
        to_rev: &str,
        path: &str,
    ) -> JayResult<DiffHunk> {
        let trees = self.interdiff_tree_pair(from_rev, to_rev)?;
        self.diff_single_file_with_mode(&trees, path, DiffProjectionMode::Raw)
    }

    pub fn interdiff_file_with_mode(
        &self,
        from_rev: &str,
        to_rev: &str,
        path: &str,
        projection_mode: DiffProjectionMode,
    ) -> JayResult<DiffHunk> {
        let trees = self.interdiff_tree_pair(from_rev, to_rev)?;
        self.diff_single_file_with_mode(&trees, path, projection_mode)
    }

    pub fn interdiff_file_rename_with_mode(
        &self,
        from_rev: &str,
        to_rev: &str,
        old_path: &str,
        new_path: &str,
        projection_mode: DiffProjectionMode,
    ) -> JayResult<DiffHunk> {
        let trees = self.interdiff_tree_pair(from_rev, to_rev)?;
        self.load_sourced_file(&trees, old_path, new_path, projection_mode)
    }
}

fn conflict_summary_hunk(path: String, supports_conflict_editor: bool) -> DiffHunk {
    DiffHunk {
        path,
        old_path: None,
        old: DiffContent::new(Some(String::new()), None),
        new: DiffContent::new(Some(String::new()), None),
        hunk_type: HunkType::Modified,
        supports_conflict_editor,
        supports_file_editor: false,
        review_identity: String::new(),
        projection: None,
        matches_source: false,
    }
}
