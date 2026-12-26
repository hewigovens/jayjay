use jayjay_core as core;
use jayjay_core::dag::{MergeParentChoice, OrderedSelection, SelectionClick, SelectionState};
use jayjay_core::{
    ChangeDetail, ChangeInfo, ChangeVersion, CommitAuthor, EdgeType, EvologEntry, EvologRow,
    GraphEdge, GraphEntry, OpLogEntry, RecentOperations, ShortId, UndoState,
};

#[uniffi::remote(Record)]
pub struct ShortId {
    pub id: String,
    pub short_len: u32,
}

#[uniffi::remote(Record)]
pub struct EvologEntry {
    pub change_id: core::ShortId,
    pub commit_id: core::ShortId,
    pub timestamp_millis: i64,
    pub operation: String,
    pub description: String,
}

#[uniffi::remote(Record)]
pub struct EvologRow {
    pub start: u32,
    pub count: u32,
}

#[uniffi::remote(Record)]
pub struct CommitAuthor {
    pub name: String,
    pub email: String,
    pub timestamp_millis: i64,
    #[uniffi(default = None)]
    pub committed_as: Option<String>,
}

#[uniffi::remote(Enum)]
pub enum ChangeVersion {
    Unique,
    Divergent,
    Hidden,
}

#[uniffi::remote(Record)]
pub struct ChangeInfo {
    pub change_id: core::ShortId,
    pub commit_id: core::ShortId,
    pub description: String,
    pub author: core::CommitAuthor,
    pub co_authors: Vec<core::CommitAuthor>,
    pub committed_at_millis: i64,
    pub parents: Vec<String>,
    pub bookmarks: Vec<String>,
    pub tags: Vec<String>,
    pub workspaces: Vec<String>,
    pub is_working_copy: bool,
    pub has_conflict: bool,
    pub is_empty: bool,
    pub is_immutable: bool,
    pub version: core::ChangeVersion,
    pub has_immutable_parent: bool,
    pub new_change: core::NewChangeEligibility,
}

#[uniffi::export]
fn change_credit_line(change: ChangeInfo) -> String {
    change.credit_line()
}

#[uniffi::export]
fn commit_author_display_name(author: CommitAuthor) -> String {
    author.display_name().to_owned()
}

#[uniffi::export]
fn commit_author_identity(author: CommitAuthor) -> String {
    author.identity()
}

#[uniffi::export]
fn commit_author_tooltip(author: CommitAuthor) -> String {
    author.tooltip()
}

#[uniffi::export]
fn change_details_line_count(change: ChangeInfo) -> u32 {
    change.details_line_count()
}

#[uniffi::export]
fn change_edits_description_in_header(change: ChangeInfo) -> bool {
    change.edits_description_in_header()
}

#[uniffi::export]
fn change_bookmarks_conflicted_first(change: ChangeInfo, conflicted: Vec<String>) -> Vec<String> {
    change.bookmarks_conflicted_first(|name| conflicted.iter().any(|other| other == name))
}

use jayjay_core::NewChangeEligibility;

#[uniffi::remote(Record)]
pub struct NewChangeEligibility {
    pub on_top: bool,
    pub before: bool,
    pub after: bool,
}

#[uniffi::remote(Record)]
pub struct GraphEntry {
    pub change: core::ChangeInfo,
    pub edges: Vec<core::GraphEdge>,
}

#[uniffi::remote(Record)]
pub struct SelectionState {
    pub can_abandon: bool,
    pub can_squash: bool,
    pub can_diff: bool,
    pub can_merge: bool,
    pub can_parallelize: bool,
    pub can_fix: bool,
    pub can_rebase_onto: Vec<bool>,
    pub available_commands: Vec<jayjay_core::dag::SelectionCommand>,
}

#[uniffi::remote(Record)]
pub struct OrderedSelection {
    pub selected: Vec<String>,
    pub primary: Option<String>,
    pub anchor: Option<String>,
}

#[uniffi::remote(Enum)]
pub enum SelectionClick {
    Replace,
    Toggle,
    Extend,
}

#[uniffi::remote(Record)]
pub struct GraphEdge {
    pub target: String,
    pub edge_type: core::EdgeType,
}

#[uniffi::remote(Enum)]
pub enum EdgeType {
    Direct,
    Indirect,
    Missing,
}

#[uniffi::remote(Record)]
pub struct ChangeDetail {
    pub info: core::ChangeInfo,
    pub diff: Vec<core::DiffHunk>,
    pub renames_pending: bool,
}

#[uniffi::remote(Record)]
pub struct OpLogEntry {
    pub id: core::ShortId,
    pub parent_ids: Vec<String>,
    pub description: String,
    pub timestamp_millis: i64,
    pub is_current: bool,
}

#[uniffi::remote(Enum)]
pub enum RecentOperations {
    Entries(Vec<core::OpLogEntry>),
    Failed(String),
}

#[uniffi::remote(Record)]
pub struct UndoState {
    pub operation_id: String,
    pub undo_description: Option<String>,
    pub redo_description: Option<String>,
}

#[uniffi::remote(Record)]
pub struct MergeParentChoice {
    pub label: String,
    pub parents: Vec<String>,
}
