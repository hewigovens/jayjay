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
use crate::types::{DiffLine, DiffSpanStyle, FileDiff, LineCount, LineIndex, LinePosition};

static TREES: SourceCache<SyntaxTree> = SourceCache::new(64, 16 * 1024 * 1024);

const MAX_BYTES: usize = 256 * 1024;
const MAX_LINES: LineCount = LineCount::new(8_000);
const BUDGET: Duration = Duration::from_millis(200);

pub(super) fn analysis_deadline(old: &str, new: &str) -> Option<Instant> {
    let line_count = || {
        [old, new]
            .map(|text| LineCount::from_len(text.lines().count()))
            .into_iter()
            .sum::<LineCount>()
    };
    if old.len().saturating_add(new.len()) > MAX_BYTES || line_count() > MAX_LINES {
        return None;
    }
    Some(Instant::now() + BUDGET)
}

pub(crate) struct Side<'a> {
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
        let rows = diff.kept_rows(self.line_count());
        matching_subtrees(self, new, &|a, b| {
            rows[self.line_of(a).index() as usize] == Some(new.line_of(b))
        })
    }

    pub(super) fn keys(
        &self,
        atoms: Range<usize>,
    ) -> impl DoubleEndedIterator<Item = (u16, &'a str)> + '_ {
        self.tree.atoms[atoms]
            .iter()
            .map(|atom| (atom.kind, &self.text[atom.range.clone()]))
    }

    pub(super) fn line_count(&self) -> LineCount {
        LineCount::new(self.lines.line_at(self.text.len()).number())
    }

    pub(super) fn line_of(&self, atom: usize) -> LinePosition {
        self.lines.line_at(self.tree.atoms[atom].range.start)
    }

    pub(super) fn position(&self, line: &DiffLine) -> Option<usize> {
        let line = line.old_line_position.or(line.new_line_position)?;
        Some(self.lines.get(self.text, line)?.0)
    }

    pub(super) fn atoms_on(&self, line: LinePosition) -> Range<usize> {
        let Some((start, text)) = self.lines.get(self.text, line) else {
            return 0..0;
        };
        let atoms = &self.tree.atoms;
        let first = atoms.partition_point(|atom| atom.range.end <= start);
        let last = atoms.partition_point(|atom| atom.range.start < start + text.len());
        first..last.max(first)
    }

    /// `None` when the rows cut through an atomic string or comment.
    pub(super) fn atoms_in(&self, rows: &[DiffLine], style: DiffSpanStyle) -> Option<Range<usize>> {
        let mut lines = rows.iter().filter(|l| l.style == style);
        let first = lines.next()?;
        let last = lines.next_back().unwrap_or(first);
        let start = self.position(first)?;
        let end = self.position(last)? + last.spans.iter().map(|s| s.text.len()).sum::<usize>();
        let atoms = &self.tree.atoms;
        let a = atoms.partition_point(|t| t.range.end <= start);
        let b = atoms.partition_point(|t| t.range.start < end);
        (a < b && atoms[a].range.start >= start && atoms[b - 1].range.end <= end).then_some(a..b)
    }
}
