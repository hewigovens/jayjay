use jayjay_core as core;
use jayjay_core::diff::{
    ChangeGroup, CollapsedLineMapping, ColumnCount, ColumnSpan, ConflictLineKind, ContextExpansion,
    ContextExpansionFinish, ContextExpansionRequest, ContextExpansionReveal, ContextRegion,
    DiffLine, DiffSide, DiffSpan, DiffSpanStyle, FileDiff, LineCount, LinePosition, LineSpan,
    MovedRow, RowSide, SideBySideRow, WrappedDiffLine, WrappedSbsRow, WrappedSide,
};
use jayjay_core::diff_edit::{DiffEditFile, DiffEditFileDiff};
use jayjay_core::syntax::SyntaxToken;
use jayjay_core::{
    DiffContent, DiffEditDestination, DiffEditFileSelection, DiffEditSpan, DiffHunk, DiffPreview,
    DiffProjection, DiffProjectionMode, DiffRenderKind, DiffStats, FileDiffStats, HunkType,
};

#[uniffi::remote(Enum)]
pub enum HunkType {
    Added,
    Removed,
    Modified,
    Renamed,
    Copied,
}

#[uniffi::remote(Enum)]
pub enum DiffEditDestination {
    RemoveFromSource,
    MoveToWorkingCopy,
    NewParent,
    NewChild,
    NewParallel,
}

#[uniffi::remote(Record)]
pub struct DiffEditSpan {
    pub lines: LineSpan,
}

#[uniffi::remote(Record)]
pub struct DiffEditFile {
    pub path: String,
    pub old_path: Option<String>,
    pub hunk_type: core::HunkType,
    pub old_content: Option<String>,
    pub new_content: Option<String>,
    pub changed_lines: Vec<LinePosition>,
}

#[uniffi::remote(Record)]
pub struct DiffEditFileDiff {
    pub collapsed_diff: FileDiff,
    pub collapsed_to_full: Vec<CollapsedLineMapping>,
    pub changed_lines: Vec<LinePosition>,
}

#[uniffi::remote(Record)]
pub struct DiffEditFileSelection {
    pub path: String,
    pub old_path: Option<String>,
    pub old_content: Option<String>,
    pub new_content: Option<String>,
    pub hunk_type: core::HunkType,
    pub line_spans: Vec<core::DiffEditSpan>,
}

#[uniffi::remote(Record)]
pub struct DiffHunk {
    pub path: String,
    pub old_path: Option<String>,
    pub old: core::DiffContent,
    pub new: core::DiffContent,
    pub hunk_type: core::HunkType,
    pub supports_conflict_editor: bool,
    pub supports_file_editor: bool,
    pub review_identity: String,
    pub projection: Option<core::DiffProjection>,
    #[uniffi(default = false)]
    pub matches_source: bool,
}

#[uniffi::remote(Record)]
pub struct DiffContent {
    pub content: Option<String>,
    pub preview: Option<core::DiffPreview>,
}

#[uniffi::remote(Enum)]
pub enum DiffPreview {
    Image { path: String },
}

#[uniffi::remote(Record)]
pub struct DiffProjection {
    pub plugin_id: String,
    pub plugin_label: String,
    pub plugin_version: u32,
    pub mode: core::DiffProjectionMode,
    pub render_kind: core::DiffRenderKind,
    pub virtual_path: String,
    pub diagnostics: Vec<String>,
}

#[uniffi::remote(Enum)]
pub enum DiffProjectionMode {
    Raw,
    Processed,
}

#[uniffi::remote(Enum)]
pub enum DiffRenderKind {
    Text,
    Markdown,
    Table,
}

#[uniffi::remote(Enum)]
pub enum DiffSpanStyle {
    Context,
    Added,
    Removed,
    Unchanged,
    Separator,
}

#[uniffi::remote(Enum)]
pub enum ConflictLineKind {
    None,
    Start,
    End,
    Section,
    Content,
    Removed,
    Added,
}

#[uniffi::remote(Enum)]
pub enum DiffSide {
    Old,
    New,
}

#[uniffi::remote(Record)]
pub struct ContextRegion {
    pub id: u32,
    pub old_start_line: LinePosition,
    pub new_start_line: LinePosition,
    pub line_count: LineCount,
    pub initial_line_count: LineCount,
}

#[uniffi::remote(Enum)]
pub enum ContextExpansion {
    ShowMore { line_count: LineCount },
    ShowAll,
}

#[uniffi::remote(Record)]
pub struct ChangeGroup {
    pub index: u32,
    pub lines: LineSpan,
    pub anchor_side: core::diff::DiffSide,
    pub anchor_line: LinePosition,
    pub anchor_excerpt: String,
    pub anchor_context: Vec<String>,
}

#[uniffi::remote(Enum)]
pub enum SyntaxToken {
    Plain,
    Keyword,
    StringLit,
    Comment,
    Number,
    Type,
    Function,
    Variable,
    Operator,
    Punctuation,
    Attribute,
    Constant,
    Property,
    Escape,
    Section,
    Tag,
}

#[uniffi::remote(Record)]
pub struct DiffSpan {
    pub text: String,
    pub style: core::diff::DiffSpanStyle,
    pub token: core::syntax::SyntaxToken,
    #[uniffi(default = None)]
    pub tooltip: Option<String>,
}

#[uniffi::remote(Record)]
pub struct DiffLine {
    #[uniffi(name = "old_line_number")]
    pub old_line_position: Option<LinePosition>,
    #[uniffi(name = "new_line_number")]
    pub new_line_position: Option<LinePosition>,
    pub style: core::diff::DiffSpanStyle,
    pub spans: Vec<core::diff::DiffSpan>,
    pub conflict_kind: core::diff::ConflictLineKind,
    pub no_eof_newline: bool,
    pub context_region: Option<core::diff::ContextRegion>,
    #[uniffi(default = None)]
    pub moved: Option<core::diff::MovedRow>,
    #[uniffi(default = false)]
    pub reflowed: bool,
}

#[uniffi::remote(Record)]
pub struct MovedRow {
    pub counterpart_line: LinePosition,
    pub starts_block: bool,
}

#[uniffi::remote(Record)]
pub struct FileDiff {
    pub path: String,
    pub language: String,
    pub lines: Vec<core::diff::DiffLine>,
    pub whitespace_only_hidden: bool,
}

#[uniffi::remote(Enum)]
pub enum ContextExpansionRequest {
    Region {
        region_id: u32,
        expansion: core::diff::ContextExpansion,
    },
    AllRegions,
}

#[uniffi::remote(Record)]
pub struct ContextExpansionReveal {
    pub generation: u64,
    pub new_lines: LineSpan,
}

#[uniffi::remote(Enum)]
pub enum ContextExpansionFinish {
    Discarded,
    Applied {
        diff: core::diff::FileDiff,
        reveal: Option<core::diff::ContextExpansionReveal>,
        selection_generation: u64,
        next: Option<core::diff::ContextExpansionRequest>,
    },
    Failed {
        message: String,
    },
}

#[uniffi::remote(Record)]
pub struct CollapsedLineMapping {
    pub collapsed_line: LinePosition,
    pub full_line: LinePosition,
}

#[uniffi::remote(Record)]
pub struct RowSide {
    #[uniffi(name = "line_number")]
    pub line_position: Option<LinePosition>,
    pub spans: Vec<core::diff::DiffSpan>,
    pub style: core::diff::DiffSpanStyle,
    pub conflict_kind: core::diff::ConflictLineKind,
    #[uniffi(default = None)]
    pub moved: Option<core::diff::MovedRow>,
    #[uniffi(default = false)]
    pub reflowed: bool,
}

#[uniffi::remote(Record)]
pub struct SideBySideRow {
    pub old: core::diff::RowSide,
    pub new: core::diff::RowSide,
    pub full_width: bool,
    pub context_region: Option<core::diff::ContextRegion>,
}

#[uniffi::remote(Record)]
pub struct WrappedDiffLine {
    #[uniffi(name = "line_number")]
    pub line_position: LinePosition,
    pub line_columns: ColumnCount,
    pub columns: ColumnSpan,
    pub line: core::diff::DiffLine,
}

#[uniffi::remote(Record)]
pub struct WrappedSide {
    pub line_columns: ColumnCount,
    pub columns: ColumnSpan,
}

#[uniffi::remote(Record)]
pub struct WrappedSbsRow {
    #[uniffi(name = "row_number")]
    pub row_position: LinePosition,
    pub old: core::diff::WrappedSide,
    pub new: core::diff::WrappedSide,
    pub row: core::diff::SideBySideRow,
}

#[uniffi::remote(Record)]
pub struct DiffStats {
    pub files_changed: u32,
    pub insertions: LineCount,
    pub deletions: LineCount,
}

#[uniffi::remote(Record)]
pub struct FileDiffStats {
    pub path: String,
    pub insertions: LineCount,
    pub deletions: LineCount,
}
