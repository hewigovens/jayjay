use std::collections::HashSet;
use std::path::Path;

use crate::diff::{DiffSpanStyle, FileDiff, collapse_context_with_mapping, compute_file_diff_full};
use crate::{
    DiffEditFileSelection, DiffHunk, FileDiffStats, JayResult, LineCount, LinePosition,
    diff::CollapsedLineMapping,
};

use super::scan::{ScannedExternalDiff, scan_external_diff};

#[derive(Clone, Debug)]
pub struct ExternalDiffFile {
    pub hunk: DiffHunk,
    pub topology_group: Option<String>,
    pub collapsed_diff: FileDiff,
    pub collapsed_to_full: Vec<CollapsedLineMapping>,
    pub changed_lines: Vec<LinePosition>,
    pub supports_editing: bool,
    pub old_exists: bool,
    pub new_exists: bool,
    pub old_executable: Option<bool>,
    pub new_executable: Option<bool>,
    pub stats: FileDiffStats,
}

#[derive(Clone, Debug)]
pub struct ExternalDiffSelection {
    pub file: DiffEditFileSelection,
    pub selected_exists: bool,
    pub selected_executable: Option<bool>,
    pub whole_file_side: Option<ExternalDiffSide>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExternalDiffSide {
    Old,
    New,
}

pub fn load_external_diff(
    left: &Path,
    right: &Path,
    editable: bool,
) -> JayResult<Vec<ExternalDiffFile>> {
    let mut files: Vec<_> = scan_external_diff(left, right, editable)?
        .into_iter()
        .map(prepare_file)
        .collect();
    let groups: Vec<_> = {
        let topology = PathTopology::new(files.iter().map(|file| file.hunk.path.as_str()));
        files
            .iter()
            .map(|file| topology.group(&file.hunk.path))
            .collect()
    };
    for (file, group) in files.iter_mut().zip(groups) {
        file.topology_group = group;
    }
    Ok(files)
}

fn prepare_file(scanned: ScannedExternalDiff) -> ExternalDiffFile {
    let ScannedExternalDiff {
        hunk,
        old_exists,
        new_exists,
        old_is_regular_file,
        new_is_regular_file,
        old_is_text,
        new_is_text,
        old_executable,
        new_executable,
    } = scanned;
    let old = hunk.old.content.as_deref().unwrap_or_default();
    let new = hunk.new.content.as_deref().unwrap_or_default();
    let full_diff = compute_file_diff_full(&hunk.path, old, new, false);
    let insertions = changed_line_count(&full_diff, DiffSpanStyle::Added);
    let deletions = changed_line_count(&full_diff, DiffSpanStyle::Removed);
    let changed_lines: Vec<LinePosition> = LinePosition::all()
        .zip(&full_diff.lines)
        .filter(|(_, line)| line.is_changed())
        .map(|(position, _)| position)
        .collect();
    let mut collapsed = collapse_context_with_mapping(&full_diff);
    collapsed.collapsed_to_full.retain(|mapping| {
        full_diff
            .lines
            .get(mapping.full_line.index() as usize)
            .is_some_and(|line| line.is_changed())
    });
    let executable_changed = matches!(
        (old_executable, new_executable),
        (Some(old), Some(new)) if old != new
    );
    let existence_changed = old_exists != new_exists;
    let supports_editing = hunk.old.preview.is_none()
        && hunk.new.preview.is_none()
        && old_is_regular_file
        && new_is_regular_file
        && (!changed_lines.is_empty() || executable_changed || existence_changed)
        && !hunk.hunk_type.has_source()
        && old_is_text
        && new_is_text;
    let stats = FileDiffStats {
        path: hunk.path.clone(),
        insertions,
        deletions,
    };
    ExternalDiffFile {
        hunk,
        topology_group: None,
        collapsed_diff: collapsed.diff,
        collapsed_to_full: collapsed.collapsed_to_full,
        changed_lines,
        supports_editing,
        old_exists,
        new_exists,
        old_executable,
        new_executable,
        stats,
    }
}

/// A file and a path beneath it cannot coexist in one tree; such paths are grouped under the shallowest of them.
struct PathTopology<'a> {
    paths: HashSet<&'a str>,
    parents: HashSet<&'a str>,
}

impl<'a> PathTopology<'a> {
    fn new(paths: impl IntoIterator<Item = &'a str>) -> Self {
        let paths: HashSet<&str> = paths.into_iter().collect();
        let parents = paths
            .iter()
            .flat_map(|path| proper_ancestors(path))
            .collect();
        Self { paths, parents }
    }

    fn group(&self, selected: &str) -> Option<String> {
        proper_ancestors(selected)
            .filter(|ancestor| self.paths.contains(ancestor))
            .last()
            .or_else(|| self.parents.contains(selected).then_some(selected))
            .map(str::to_owned)
    }
}

/// Nearest first.
fn proper_ancestors(path: &str) -> impl Iterator<Item = &str> {
    Path::new(path)
        .ancestors()
        .skip(1)
        .filter_map(Path::to_str)
        .filter(|ancestor| !ancestor.is_empty())
}

fn changed_line_count(diff: &FileDiff, style: DiffSpanStyle) -> LineCount {
    LineCount::from_len(diff.lines.iter().filter(|line| line.style == style).count())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use crate::mock::diff_hunk;
    use crate::{DiffContent, DiffHunk, HunkType};

    use super::{PathTopology, ScannedExternalDiff, load_external_diff, prepare_file};

    fn scanned(hunk: crate::DiffHunk) -> ScannedExternalDiff {
        let old_exists = hunk.old.content.is_some() || hunk.old.preview.is_some();
        let new_exists = hunk.new.content.is_some() || hunk.new.preview.is_some();
        ScannedExternalDiff {
            hunk,
            old_exists,
            new_exists,
            old_is_regular_file: true,
            new_is_regular_file: true,
            old_is_text: true,
            new_is_text: true,
            old_executable: None,
            new_executable: None,
        }
    }

    #[test]
    fn groups_paths_that_cannot_coexist_in_one_tree() {
        let topology =
            PathTopology::new(["item", "item/child.txt", "item/sub/deep.txt", "other.txt"]);

        assert_eq!(topology.group("item"), Some("item".to_owned()));
        assert_eq!(topology.group("item/child.txt"), Some("item".to_owned()));
        assert_eq!(topology.group("item/sub/deep.txt"), Some("item".to_owned()));
        assert_eq!(topology.group("other.txt"), None);
    }

    #[test]
    fn selection_mapping_excludes_unchanged_context() {
        let unchanged = (1..=10)
            .map(|line| format!("line {line}"))
            .collect::<Vec<_>>();
        let old = unchanged.join("\n") + "\n";
        let mut new = unchanged;
        new[4] = "changed".to_owned();
        let file = prepare_file(scanned(DiffHunk {
            old: DiffContent::new(Some(old), None),
            new: DiffContent::new(Some(new.join("\n") + "\n"), None),
            supports_file_editor: true,
            ..diff_hunk("file.txt")
        }));

        assert_eq!(file.collapsed_to_full.len(), file.changed_lines.len());
        assert!(
            file.collapsed_to_full
                .iter()
                .all(|mapping| file.changed_lines.contains(&mapping.full_line))
        );
    }

    #[test]
    fn empty_file_existence_changes_support_file_selection() {
        let file = prepare_file(scanned(DiffHunk {
            new: DiffContent::new(Some(String::new()), None),
            hunk_type: HunkType::Added,
            supports_file_editor: true,
            ..diff_hunk("empty.txt")
        }));

        assert!(file.supports_editing);
        assert!(!file.old_exists);
        assert!(file.new_exists);
    }

    #[test]
    fn placeholder_prefixed_regular_text_supports_line_selection() {
        let left = tempfile::tempdir().expect("left");
        let right = tempfile::tempdir().expect("right");
        fs::write(left.path().join("literal.txt"), "symlink -> old\n").expect("left text");
        fs::write(right.path().join("literal.txt"), "symlink -> new\n").expect("right text");
        let files = load_external_diff(left.path(), right.path(), true).expect("load diff");
        let file = files.first().expect("changed file");

        assert!(file.supports_editing);
        assert!(!file.changed_lines.is_empty());
    }

    #[test]
    fn executable_only_changes_support_file_selection() {
        let file = prepare_file(ScannedExternalDiff {
            hunk: crate::DiffHunk {
                path: "script.sh".to_owned(),
                old_path: None,
                old: DiffContent::new(Some("#!/bin/sh\n".to_owned()), None),
                new: DiffContent::new(Some("#!/bin/sh\n".to_owned()), None),
                hunk_type: HunkType::Modified,
                supports_conflict_editor: false,
                supports_file_editor: true,
                review_identity: String::new(),
                projection: None,
                matches_source: false,
            },
            old_exists: true,
            new_exists: true,
            old_is_regular_file: true,
            new_is_regular_file: true,
            old_is_text: true,
            new_is_text: true,
            old_executable: Some(false),
            new_executable: Some(true),
        });

        assert!(file.changed_lines.is_empty());
        assert!(file.supports_editing);
    }
}
