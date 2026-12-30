#![doc = include_str!("../README.md")]

use sha2::{Digest, Sha256};
use similar::{Algorithm, TextDiff, TextDiffConfig};

mod change_groups;
mod compute;
mod conflicts;
mod context;
mod expand;
mod expand_session;
mod highlight;
mod highlights;
mod line_diff;
pub mod placeholders;
mod pointed_symbol;
mod render_highlights;
mod review_fingerprint;
pub mod side_by_side;
mod source_cache;
mod stats;
mod structural;
#[cfg(all(feature = "syntax", not(target_family = "wasm")))]
pub mod symbols;
pub mod syntax;
mod types;
mod word_diff;
pub mod wrap;

/// Diff algorithm — histogram matches `jj diff` and reads better on code than Myers.
const DIFF_ALGORITHM: Algorithm = Algorithm::Histogram;

pub(crate) fn text_diff_config() -> TextDiffConfig {
    let mut config = TextDiff::configure();
    config.algorithm(DIFF_ALGORITHM);
    config
}

pub(crate) fn hex_sha256(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

pub use change_groups::{anchor_side_and_number, change_group_for_anchor, change_groups};
pub use compute::{
    compute_file_diff, compute_file_diff_full, compute_file_diff_full_plain,
    compute_file_diff_full_syntax, compute_file_diff_plain, compute_file_diff_syntax,
};
pub use conflicts::{ConflictSideLabel, build_diff_display_lines, conflict_display_text};
pub use context::collapse_context_with_mapping;
pub use expand::ExpandableDiff;
pub use expand_session::{
    ContextExpansionAttempt, ContextExpansionFinish, ContextExpansionOutcome,
    ContextExpansionRequest, ContextExpansionReveal, ContextExpansionSession,
    ContextExpansionSource,
};
pub use highlight::{highlight_file, highlight_file_against_base};
pub use placeholders::{is_git_lfs, is_git_submodule};
pub use pointed_symbol::{PointedSymbol, find_name, symbol_at};
pub use review_fingerprint::{
    REVIEW_FINGERPRINT_VERSION, ReviewFileSnapshot, ReviewGroupFingerprint,
    canonical_review_snapshot, display_group_canonical_indices,
};
pub use side_by_side::{RowSide, SideBySideRow, build_side_by_side_rows};
pub use stats::count_changed_lines;
pub use syntax::SyntaxToken;
pub use types::{
    ChangeGroup, CollapsedDiff, ConflictBlock, ConflictBlockSection, ConflictLineKind,
    ContextExpansion, ContextExpansionError, ContextExpansionResult, ContextRegion,
    DiffDisplayItem, DiffLine, DiffSide, DiffSpan, DiffSpanStyle, DisplayLineMapping, FileDiff,
    LineSpan, MovedRow,
};
pub use wrap::{
    DEFAULT_WRAP_COLS, TAB_SPACES, WrappedDiffLine, WrappedSbsRow, WrappedSide, grapheme_cells,
    sbs_line_to_row, visual_index_for_line, visual_index_for_sbs_row, wrap_cols_for_width,
    wrap_diff_lines, wrap_sbs_rows,
};

#[cfg(test)]
mod tests;
