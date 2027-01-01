use crate::LineCount;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DiffHunk {
    /// Repo-relative path, always `/`-separated (jj's canonical form); do not build this from `format_file_path`, which emits `\` on Windows and breaks the `/`-based file-tree and basename logic downstream.
    pub path: String,
    pub old_path: Option<String>,
    pub old: DiffContent,
    pub new: DiffContent,
    pub hunk_type: HunkType,
    pub supports_conflict_editor: bool,
    pub supports_file_editor: bool,
    /// Stable per-(path, content) key used by review state — computed from blob IDs.
    pub review_identity: String,
    pub projection: Option<DiffProjection>,
    /// The rename or copy's tree value equals its source's; summary hunks carry no content to compare.
    pub matches_source: bool,
}

impl DiffHunk {
    /// A rename or copy identical to its source: there is nothing to diff, and loading by the new path alone would show every line as added.
    pub fn is_content_free_rename_or_copy(&self) -> bool {
        self.hunk_type.has_source() && self.matches_source
    }

    /// Paths a file action on this card must touch: a rename's removed source travels with it, a copy's source is a separate card.
    pub fn changed_paths(&self) -> impl Iterator<Item = &str> {
        let renamed_from = self
            .old_path
            .as_deref()
            .filter(|_| self.hunk_type == HunkType::Renamed);
        std::iter::once(self.path.as_str()).chain(renamed_from)
    }

    /// The source of a rename or copy whose path changed.
    pub fn moved_from(&self) -> Option<&str> {
        self.old_path
            .as_deref()
            .filter(|old| self.hunk_type.has_source() && *old != self.path)
    }

    /// The line under a file's name: a move's full source → destination, otherwise the containing folder, and nothing for a root file.
    pub fn path_detail(&self) -> Option<String> {
        match self.moved_from() {
            Some(old) => Some(format!("{old} → {}", self.path)),
            None => self
                .path
                .rsplit_once('/')
                .map(|(folder, _)| folder.to_owned()),
        }
    }

    /// A conflicted path can equal its parents' auto-merge and therefore have no ordinary tree-diff entry; summary loading inserts this card so shells can still open the resolver.
    pub fn is_conflict_only_placeholder(&self) -> bool {
        self.review_identity.is_empty()
            && self.old.content.as_deref() == Some("")
            && self.new.content.as_deref() == Some("")
    }
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct DiffContent {
    pub content: Option<String>,
    pub preview: Option<DiffPreview>,
}

impl DiffContent {
    pub fn new(content: Option<String>, preview: Option<DiffPreview>) -> Self {
        Self { content, preview }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum DiffPreview {
    Image { path: String },
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DiffProjection {
    pub plugin_id: String,
    pub plugin_label: String,
    pub plugin_version: u32,
    pub mode: DiffProjectionMode,
    pub render_kind: DiffRenderKind,
    pub virtual_path: String,
    pub diagnostics: Vec<String>,
}

impl DiffProjection {
    pub fn identity_part(&self) -> String {
        format!(
            "{}:v{}:{}",
            self.plugin_id,
            self.plugin_version,
            self.mode.identity_key()
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DiffProjectionMode {
    Raw,
    Processed,
}

impl DiffProjectionMode {
    pub fn identity_key(self) -> &'static str {
        match self {
            DiffProjectionMode::Raw => "raw",
            DiffProjectionMode::Processed => "processed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DiffRenderKind {
    Text,
    Markdown,
    Table,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum HunkType {
    Added,
    Removed,
    Modified,
    Renamed,
    Copied,
}

impl HunkType {
    /// Renames and copies carry their source path in `DiffHunk::old_path`.
    pub fn has_source(self) -> bool {
        matches!(self, HunkType::Renamed | HunkType::Copied)
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DiffStats {
    pub files_changed: u32,
    pub insertions: LineCount,
    pub deletions: LineCount,
}

impl DiffStats {
    pub fn changed_lines(&self) -> LineCount {
        self.insertions.saturating_add(self.deletions)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FileDiffStats {
    pub path: String,
    pub insertions: LineCount,
    pub deletions: LineCount,
}

impl FileDiffStats {
    pub fn changed_lines(&self) -> LineCount {
        self.insertions.saturating_add(self.deletions)
    }
}

const DIFF_EDIT_AUTO_EXPAND_MAX_FILES: usize = 30;
const DIFF_EDIT_AUTO_COLLAPSE_TOTAL_LINES: LineCount = LineCount::new(1000);
const DIFF_EDIT_AUTO_COLLAPSE_FILE_LINES: LineCount = LineCount::new(300);

pub fn diff_edit_starts_collapsed(file_count: usize, total_changed_lines: LineCount) -> bool {
    file_count > DIFF_EDIT_AUTO_EXPAND_MAX_FILES
        && total_changed_lines > DIFF_EDIT_AUTO_COLLAPSE_TOTAL_LINES
}

pub fn diff_edit_collapses_while_stats_pending(file_count: usize) -> bool {
    file_count > DIFF_EDIT_AUTO_EXPAND_MAX_FILES
}

pub fn diff_edit_auto_collapsed_paths(stats: &[FileDiffStats]) -> Vec<String> {
    if stats.len() <= DIFF_EDIT_AUTO_EXPAND_MAX_FILES {
        return Vec::new();
    }
    let total: LineCount = stats.iter().map(FileDiffStats::changed_lines).sum();
    stats
        .iter()
        .filter(|file| {
            total > DIFF_EDIT_AUTO_COLLAPSE_TOTAL_LINES
                || file.changed_lines() > DIFF_EDIT_AUTO_COLLAPSE_FILE_LINES
        })
        .map(|file| file.path.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_only_the_conflict_only_summary_placeholder() {
        let placeholder = DiffHunk {
            path: "conflicted.txt".to_owned(),
            old_path: None,
            old: DiffContent::new(Some(String::new()), None),
            new: DiffContent::new(Some(String::new()), None),
            hunk_type: HunkType::Modified,
            supports_conflict_editor: false,
            supports_file_editor: false,
            review_identity: String::new(),
            projection: None,
            matches_source: false,
        };
        assert!(placeholder.is_conflict_only_placeholder());

        let mut ordinary_empty_file = placeholder.clone();
        ordinary_empty_file.review_identity = "blob-identity".to_owned();
        assert!(!ordinary_empty_file.is_conflict_only_placeholder());
    }

    #[test]
    fn path_detail_names_the_folder_or_the_whole_move() {
        let hunk = |path: &str, old_path: Option<&str>, hunk_type| DiffHunk {
            path: path.to_owned(),
            old_path: old_path.map(str::to_owned),
            old: DiffContent::default(),
            new: DiffContent::default(),
            hunk_type,
            supports_conflict_editor: false,
            supports_file_editor: false,
            review_identity: String::new(),
            projection: None,
            matches_source: false,
        };
        let detail = |path, old_path, hunk_type| hunk(path, old_path, hunk_type).path_detail();
        assert_eq!(detail("README.md", None, HunkType::Modified), None);
        assert_eq!(
            detail(
                "shell/mac/Sources/Detail Header.swift",
                None,
                HunkType::Added
            )
            .as_deref(),
            Some("shell/mac/Sources")
        );
        assert_eq!(
            detail("文档/设计/说明.md", None, HunkType::Modified).as_deref(),
            Some("文档/设计")
        );
        assert_eq!(
            detail("new/name.rs", Some("old.rs"), HunkType::Renamed).as_deref(),
            Some("old.rs → new/name.rs")
        );
        assert_eq!(
            detail("src/same.rs", Some("src/same.rs"), HunkType::Copied).as_deref(),
            Some("src")
        );
    }

    fn stats(path: &str, [insertions, deletions]: [LineCount; 2]) -> FileDiffStats {
        FileDiffStats {
            path: path.to_owned(),
            insertions,
            deletions,
        }
    }

    fn small_files(count: usize) -> Vec<FileDiffStats> {
        (0..count)
            .map(|i| stats(&i.to_string(), [5, 2].map(LineCount::new)))
            .collect()
    }

    #[test]
    fn diffs_at_the_file_cap_stay_expanded_even_when_huge() {
        let mut files = small_files(DIFF_EDIT_AUTO_EXPAND_MAX_FILES - 1);
        files.push(stats("huge", [5000, 5000].map(LineCount::new)));
        assert!(diff_edit_auto_collapsed_paths(&files).is_empty());
    }

    #[test]
    fn medium_diff_collapses_only_oversized_files() {
        let mut files = small_files(DIFF_EDIT_AUTO_EXPAND_MAX_FILES);
        files.push(stats("big", [400, 0].map(LineCount::new)));
        assert_eq!(diff_edit_auto_collapsed_paths(&files), ["big"]);
    }

    #[test]
    fn large_total_collapses_every_file() {
        let mut files = small_files(DIFF_EDIT_AUTO_EXPAND_MAX_FILES);
        files.push(stats("big", [900, 200].map(LineCount::new)));
        let collapsed = diff_edit_auto_collapsed_paths(&files);
        assert_eq!(collapsed.len(), files.len());
    }

    #[test]
    fn small_diff_with_many_files_stays_expanded() {
        assert!(
            diff_edit_auto_collapsed_paths(&small_files(DIFF_EDIT_AUTO_EXPAND_MAX_FILES + 5))
                .is_empty()
        );
    }

    #[test]
    fn entry_decision_matches_the_collapse_all_rule() {
        assert!(diff_edit_starts_collapsed(
            DIFF_EDIT_AUTO_EXPAND_MAX_FILES + 1,
            LineCount::new(1001)
        ));
        assert!(!diff_edit_starts_collapsed(
            DIFF_EDIT_AUTO_EXPAND_MAX_FILES + 1,
            LineCount::new(1000)
        ));
        assert!(!diff_edit_starts_collapsed(
            DIFF_EDIT_AUTO_EXPAND_MAX_FILES,
            LineCount::new(50_000)
        ));
        assert!(!diff_edit_starts_collapsed(0, LineCount::ZERO));
    }

    #[test]
    fn pending_stats_collapse_only_past_the_file_cap() {
        assert!(diff_edit_collapses_while_stats_pending(
            DIFF_EDIT_AUTO_EXPAND_MAX_FILES + 1
        ));
        assert!(!diff_edit_collapses_while_stats_pending(
            DIFF_EDIT_AUTO_EXPAND_MAX_FILES
        ));
        assert!(!diff_edit_collapses_while_stats_pending(0));
    }
}
