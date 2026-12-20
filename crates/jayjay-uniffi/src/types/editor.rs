use jayjay_core as core;
use jayjay_core::{
    ConflictEditorData, ConflictSide, FileEditorData, MergeEditorHunk, MergeHunkChoice,
    MergeHunkPick, MergeHunkSource, MergePane,
};

#[uniffi::remote(Record)]
pub struct ConflictEditorData {
    pub path: String,
    pub is_working_copy: bool,
    pub change_id: String,
    pub conflict_id: String,
    pub inherited_from: Option<core::ShortId>,
    pub left: core::ConflictSide,
    pub base: core::ConflictSide,
    pub right: core::ConflictSide,
    pub result: String,
    pub marker_length: u32,
    pub side_count: u32,
    pub is_text: bool,
    pub hunks: Vec<core::MergeEditorHunk>,
}

#[uniffi::remote(Record)]
pub struct ConflictSide {
    pub content: String,
    pub label: Option<String>,
    pub detail: Option<String>,
    pub description: String,
}

#[uniffi::remote(Enum)]
pub enum MergeHunkChoice {
    Left,
    Base,
    Right,
    LeftThenRight,
    RightThenLeft,
    Reset,
}

#[uniffi::remote(Enum)]
pub enum MergeHunkSource {
    Left,
    Base,
    Right,
}

#[uniffi::remote(Record)]
pub struct MergeHunkPick {
    pub index: u32,
    pub source: MergeHunkChoice,
}

#[uniffi::remote(Record)]
pub struct MergeEditorHunk {
    pub index: u32,
    pub occurrence: u32,
    pub raw: String,
    pub left: String,
    pub base: String,
    pub right: String,
}

#[uniffi::remote(Record)]
pub struct FileEditorData {
    pub path: String,
    pub change_id: String,
    pub file_id: String,
    pub content: String,
}

#[uniffi::remote(Enum)]
pub enum MergePane {
    Left,
    Base,
    Right,
    Result,
}
