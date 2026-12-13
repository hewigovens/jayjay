use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;
#[cfg(not(target_family = "wasm"))]
pub(super) use std::time::Instant;

use tree_sitter::Language;
#[cfg(target_family = "wasm")]
pub(super) use web_time::Instant;

use super::anchors::{Match, matching_subtrees};
use super::tree::SyntaxTree;
use crate::source_cache::SourceCache;
use crate::types::{FileDiff, LineIndex};

static TREES: SourceCache<SyntaxTree> = SourceCache::new(64, 16 * 1024 * 1024);

const MAX_BYTES: usize = 256 * 1024;
const MAX_LINES: usize = 8_000;
const BUDGET: Duration = Duration::from_millis(200);

pub(super) fn analysis_deadline(old: &str, new: &str) -> Option<Instant> {
    if old.len().saturating_add(new.len()) > MAX_BYTES
        || old.lines().count().saturating_add(new.lines().count()) > MAX_LINES
    {
        return None;
    }
    Some(Instant::now() + BUDGET)
}

pub(super) struct Side<'a> {
    pub(super) text: &'a str,
    pub(super) tree: Arc<SyntaxTree>,
    pub(super) lines: LineIndex,
}

impl<'a> Side<'a> {
    #[cfg(not(target_family = "wasm"))]
    pub(super) fn cached(text: &str, language: &str) -> bool {
        TREES
            .get_or_try_insert_with(text, language, || None)
            .is_some()
    }

    pub(super) fn parse(
        text: &'a str,
        grammar: Option<&Language>,
        language: &str,
        check: &dyn Fn() -> Option<()>,
    ) -> Option<Self> {
        Some(Self {
            text,
            tree: match grammar {
                Some(grammar) => TREES.get_or_try_insert_with(text, language, || {
                    SyntaxTree::parse(text, grammar, check)
                })?,
                None => Arc::new(SyntaxTree::parse_lexical(text, language, check)?),
            },
            lines: LineIndex::from_text(text),
        })
    }

    /// Unchanged subtrees as (in order, moved).
    pub(super) fn matches(&self, new: &Self, diff: &FileDiff) -> (Vec<Match>, Vec<Match>) {
        let rows = diff.kept_rows(self.lines.line_at(self.text.len()) + 1);
        matching_subtrees(self, new, &|a, b| rows[self.line_of(a)] == new.line_of(b))
    }

    pub(super) fn keys(
        &self,
        atoms: Range<usize>,
    ) -> impl DoubleEndedIterator<Item = (u16, &'a str)> + '_ {
        self.tree.atoms[atoms]
            .iter()
            .map(|atom| (atom.kind, &self.text[atom.range.clone()]))
    }

    pub(super) fn line_of(&self, atom: usize) -> usize {
        self.lines.line_at(self.tree.atoms[atom].range.start)
    }
}
