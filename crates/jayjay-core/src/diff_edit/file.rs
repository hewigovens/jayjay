use jayjay_primitives::HunkType;

use crate::diff::{
    CollapsedLineMapping, DiffSpanStyle, FileDiff, LinePosition, collapse_context_with_mapping,
    compute_file_diff_full, compute_file_diff_full_plain,
};

#[derive(Debug, Clone)]
pub struct DiffEditFile {
    pub path: String,
    pub old_path: Option<String>,
    pub hunk_type: HunkType,
    pub old_content: Option<String>,
    pub new_content: Option<String>,
    /// Rows of the uncollapsed diff, which is what selections and the tree rewrite are keyed by.
    pub changed_lines: Vec<LinePosition>,
}

#[derive(Debug, Clone)]
pub struct DiffEditFileDiff {
    pub collapsed_diff: FileDiff,
    pub collapsed_to_full: Vec<CollapsedLineMapping>,
    pub changed_lines: Vec<LinePosition>,
}

impl DiffEditFileDiff {
    pub fn compute(
        path: &str,
        old_content: &str,
        new_content: &str,
        ignore_whitespace: bool,
        highlight: bool,
    ) -> Self {
        let full = if highlight {
            compute_file_diff_full(path, old_content, new_content, ignore_whitespace)
        } else {
            compute_file_diff_full_plain(path, old_content, new_content, ignore_whitespace)
        };
        let changed_lines = LinePosition::all()
            .zip(&full.lines)
            .filter(|(_, line)| matches!(line.style, DiffSpanStyle::Added | DiffSpanStyle::Removed))
            .map(|(position, _)| position)
            .collect();
        let collapsed = collapse_context_with_mapping(&full);
        Self {
            collapsed_diff: collapsed.diff,
            collapsed_to_full: collapsed.collapsed_to_full,
            changed_lines,
        }
    }
}
