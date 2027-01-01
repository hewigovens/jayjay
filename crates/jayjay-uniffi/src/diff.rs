#[cfg(feature = "desktop")]
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[cfg(feature = "desktop")]
use jayjay_core::diff::LinePosition;
use jayjay_core::diff::{
    self, ChangeGroup, ColumnCount, ConflictLineKind, DiffLine, DiffSpan, FileDiff, SideBySideRow,
    WrappedDiffLine, WrappedSbsRow,
};
use jayjay_core::image_diff::ImageDiffMode;
#[cfg(feature = "desktop")]
use jayjay_core::{
    ConflictEditorData, DiffEditSpan, MergeEditorHunk, MergeEditorHunkExt, MergeHunkPick,
    external_tools::{
        ExternalDiffFile, ExternalDiffSelection, ExternalMerge, ExternalToolInvocation,
    },
};
use jayjay_core::{FileDiffStats, SetiGlyph};

#[cfg(feature = "desktop")]
use jayjay_core::JayError;

use crate::lock_or_recover::LockOrRecover;

#[uniffi::remote(Enum)]
pub enum ImageDiffMode {
    SideBySide,
    Swipe,
    OnionSkin,
}

#[uniffi::export]
fn image_diff_modes() -> Vec<ImageDiffMode> {
    ImageDiffMode::ALL.to_vec()
}

#[uniffi::export]
fn image_diff_mode_id(mode: ImageDiffMode) -> String {
    mode.id().into()
}

#[uniffi::export]
fn image_diff_mode_label(mode: ImageDiffMode) -> String {
    mode.label()
}

#[derive(uniffi::Record)]
pub struct SetiIcon {
    pub glyph: String,
    pub scale: f32,
    pub ink_left: f32,
    pub ink_width: f32,
    pub ink_center: f32,
}

#[uniffi::export]
fn seti_icon_for_path(path: String) -> SetiIcon {
    let glyph = SetiGlyph::for_path(&path);
    let metrics = glyph.metrics();
    SetiIcon {
        glyph: glyph.0.to_string(),
        scale: metrics.scale,
        ink_left: metrics.ink_left,
        ink_width: metrics.ink_width,
        ink_center: metrics.ink_center,
    }
}

#[cfg(feature = "desktop")]
#[uniffi::export]
fn parse_external_tool_invocation(
    arguments: Vec<String>,
) -> Result<Option<ExternalToolInvocation>, JayError> {
    jayjay_core::external_tools::parse_external_tool_invocation(&arguments)
}

#[cfg(feature = "desktop")]
#[uniffi::export]
fn external_tool_cancel_exit_code(invocation: ExternalToolInvocation) -> i32 {
    invocation.cancel_exit_code()
}

#[cfg(feature = "desktop")]
#[uniffi::export]
fn load_external_diff(
    left: String,
    right: String,
    editable: bool,
) -> Result<Vec<ExternalDiffFile>, JayError> {
    jayjay_core::external_tools::load_external_diff(
        &PathBuf::from(left),
        &PathBuf::from(right),
        editable,
    )
}

#[cfg(feature = "desktop")]
#[uniffi::export]
fn load_external_merge(
    left: String,
    base: String,
    right: String,
    output: String,
    marker_length: u32,
) -> Result<ExternalMerge, JayError> {
    jayjay_core::external_tools::load_external_merge(
        &PathBuf::from(left),
        &PathBuf::from(base),
        &PathBuf::from(right),
        &PathBuf::from(output),
        marker_length as usize,
    )
}

#[cfg(feature = "desktop")]
#[uniffi::export]
fn diff_edit_spans(lines: Vec<LinePosition>) -> Vec<DiffEditSpan> {
    jayjay_core::diff_edit_spans(lines)
}

#[cfg(feature = "desktop")]
#[uniffi::export]
fn apply_external_diff(
    left: String,
    right: String,
    selections: Vec<ExternalDiffSelection>,
    ignore_whitespace: bool,
) -> Result<(), JayError> {
    jayjay_core::external_tools::apply_external_diff_selections(
        &PathBuf::from(left),
        &PathBuf::from(right),
        &selections,
        ignore_whitespace,
    )
}

#[cfg(feature = "desktop")]
#[uniffi::export]
fn write_external_merge(output: String, content: String) -> Result<(), JayError> {
    jayjay_core::external_tools::save_external_merge(
        &PathBuf::from(output),
        jayjay_core::external_tools::ExternalMergeResolution::Content(&content),
    )
}

#[cfg(feature = "desktop")]
#[uniffi::export]
fn use_external_merge_side(source: String, output: String) -> Result<(), JayError> {
    jayjay_core::external_tools::save_external_merge(
        &PathBuf::from(output),
        jayjay_core::external_tools::ExternalMergeResolution::Source(&PathBuf::from(source)),
    )
}

#[cfg(feature = "desktop")]
#[uniffi::export]
fn external_conflict_marker_count(content: String, marker_length: u32) -> u64 {
    jayjay_core::external_tools::conflict_marker_count(&content, marker_length as usize) as u64
}

#[cfg(feature = "desktop")]
#[uniffi::export]
fn merge_result_pick_hunk(
    original: String,
    hunks: Vec<MergeEditorHunk>,
    picks: Vec<MergeHunkPick>,
    result: String,
    pick: MergeHunkPick,
) -> Result<String, JayError> {
    jayjay_core::pick_merge_hunk(&original, &hunks, &picks, &result, pick)
}

#[cfg(feature = "desktop")]
#[uniffi::export]
fn conflict_agent_prompt(data: ConflictEditorData, workspace: String) -> String {
    data.agent_prompt(&workspace)
}

#[cfg(feature = "desktop")]
#[uniffi::export]
fn merge_hunk_is_unresolved(result: String, hunk: MergeEditorHunk) -> bool {
    hunk.is_unresolved(&result)
}

#[derive(uniffi::Record)]
pub struct ContextExpansionSource {
    pub diff: FileDiff,
    pub old_content: String,
    pub new_content: String,
}

#[derive(uniffi::Object)]
pub struct ContextExpansionAttempt {
    generation: u64,
    inner: Mutex<Option<diff::ContextExpansionAttempt>>,
}

#[uniffi::export]
impl ContextExpansionAttempt {
    fn generation(&self) -> u64 {
        self.generation
    }

    fn needs_source(&self) -> bool {
        self.inner
            .lock_or_recover()
            .as_ref()
            .map(diff::ContextExpansionAttempt::needs_source)
            .unwrap_or(true)
    }

    fn run(&self, source: Option<ContextExpansionSource>) -> Option<Arc<ContextExpansionOutcome>> {
        let attempt = self.inner.lock_or_recover().take()?;
        let source = source.map(|source| diff::ContextExpansionSource {
            diff: source.diff,
            old_content: Arc::from(source.old_content),
            new_content: Arc::from(source.new_content),
        });
        Some(Arc::new(ContextExpansionOutcome {
            inner: Mutex::new(Some(attempt.run(source))),
        }))
    }
}

#[derive(uniffi::Object)]
pub struct ContextExpansionOutcome {
    inner: Mutex<Option<diff::ContextExpansionOutcome>>,
}

#[derive(Default, uniffi::Object)]
pub struct ContextExpansionSession {
    inner: Mutex<diff::ContextExpansionSession>,
}

#[uniffi::export]
impl ContextExpansionSession {
    #[uniffi::constructor]
    fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    fn begin(
        &self,
        basis: String,
        request: diff::ContextExpansionRequest,
    ) -> Option<Arc<ContextExpansionAttempt>> {
        let attempt = self.inner.lock_or_recover().begin(&basis, request)?;
        Some(Arc::new(ContextExpansionAttempt {
            generation: attempt.generation(),
            inner: Mutex::new(Some(attempt)),
        }))
    }

    fn finish(
        &self,
        basis: String,
        outcome: Arc<ContextExpansionOutcome>,
    ) -> diff::ContextExpansionFinish {
        let mut session = self.inner.lock_or_recover();
        let Some(outcome) = outcome.inner.lock_or_recover().take() else {
            return diff::ContextExpansionFinish::Discarded;
        };
        session.finish(&basis, outcome)
    }

    fn is_current(&self, basis: String, generation: u64) -> bool {
        self.inner.lock_or_recover().is_current(&basis, generation)
    }

    fn reset(&self) {
        self.inner.lock_or_recover().reset();
    }
}

#[uniffi::export]
fn diff_edit_auto_collapsed_paths(stats: Vec<FileDiffStats>) -> Vec<String> {
    jayjay_core::diff_edit_auto_collapsed_paths(&stats)
}

#[uniffi::export]
fn build_side_by_side_rows(lines: Vec<DiffLine>) -> Vec<SideBySideRow> {
    diff::build_side_by_side_rows(&lines)
}

#[uniffi::export]
fn wrap_cols_for_width(width: f32, advance: f32) -> ColumnCount {
    diff::wrap_cols_for_width(width, advance)
}

#[uniffi::export]
fn wrap_diff_lines(
    lines: Vec<DiffLine>,
    cols: ColumnCount,
    moved_label_cols: ColumnCount,
) -> Vec<WrappedDiffLine> {
    diff::wrap_diff_lines(&lines, cols, moved_label_cols)
}

#[uniffi::export]
fn wrap_sbs_rows(
    rows: Vec<SideBySideRow>,
    old_cols: ColumnCount,
    new_cols: ColumnCount,
    moved_label_cols: ColumnCount,
) -> Vec<WrappedSbsRow> {
    diff::wrap_sbs_rows(&rows, old_cols, new_cols, moved_label_cols)
}

#[uniffi::export]
fn conflict_display_text(kind: ConflictLineKind, raw: String) -> Option<String> {
    diff::conflict_display_text(kind, &raw)
}

#[uniffi::export]
fn diff_display_lines(lines: Vec<DiffLine>) -> Vec<DiffLine> {
    diff::build_diff_display_lines(&lines)
}

#[uniffi::export]
pub(crate) fn compute_file_diff(
    path: String,
    old_content: String,
    new_content: String,
    ignore_whitespace: bool,
) -> FileDiff {
    let mut diff = diff::compute_file_diff(&path, &old_content, &new_content, ignore_whitespace);
    diff.detect_moves(&old_content, &new_content);
    diff
}

#[uniffi::export]
fn change_groups(lines: Vec<DiffLine>) -> Vec<ChangeGroup> {
    diff::change_groups(&lines)
}

#[uniffi::export]
fn highlight_file_lines(path: String, content: String) -> Vec<Vec<DiffSpan>> {
    diff::highlight_file(&path, &content)
}

#[uniffi::export]
fn highlight_file_against_base(path: String, base: String, content: String) -> Vec<DiffLine> {
    diff::highlight_file_against_base(&path, &base, &content)
}

#[cfg(feature = "desktop")]
#[uniffi::export]
fn merge_hunk_display_diff(path: String, result: String, hunk: MergeEditorHunk) -> FileDiff {
    hunk.display_diff(&path, &result)
}

// `visual_index_for_*` stay Rust-only — exporting would copy the full wrapped Vec across FFI per lookup.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standalone_diff_does_not_require_a_repository() {
        let diff = compute_file_diff(
            "src/lib.rs".into(),
            "fn old() {}\n".into(),
            "fn new() {}\n".into(),
            false,
        );

        assert!(
            diff.lines
                .iter()
                .any(|line| line.old_line_position.is_some() && line.new_line_position.is_none())
        );
        assert!(
            diff.lines
                .iter()
                .any(|line| line.old_line_position.is_none() && line.new_line_position.is_some())
        );
    }
}
