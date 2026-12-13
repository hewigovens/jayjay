use std::sync::Arc;

use crate::source_cache::{RetainedSize, SourceCache};
use crate::syntax::{self, HighlightSpan, SyntaxToken};

use super::highlights::apply_highlights;
use super::types::{DiffLine, DiffSide, DiffSpan, DiffSpanStyle, LineIndex};
use super::word_diff::word_diff_paired_line;

type HighlightCache = SourceCache<SideHighlights>;

// Shared across rendering and expansion workers, with bounded retention when a file is never expanded.
static HIGHLIGHTS: HighlightCache = HighlightCache::new(64, 64 * 1024 * 1024);

pub(super) fn plain_spans(text: &str, style: DiffSpanStyle) -> Vec<DiffSpan> {
    if text.is_empty() {
        return vec![];
    }
    vec![DiffSpan {
        text: text.to_owned(),
        style,
        token: SyntaxToken::Plain,
        tooltip: None,
    }]
}

pub(crate) fn apply_side_highlights(
    lines: &mut [DiffLine],
    old_highlights: &SideHighlights,
    new_highlights: &SideHighlights,
) {
    let mut index = 0usize;
    while index < lines.len() {
        if lines[index].style == DiffSpanStyle::Removed
            && index + 1 < lines.len()
            && lines[index + 1].style == DiffSpanStyle::Added
            && let (Some(old_ln), Some(new_ln)) =
                (lines[index].old_line_no, lines[index + 1].new_line_no)
        {
            let old_text = lines[index].text();
            let new_text = lines[index + 1].text();
            let (removed_spans, added_spans) = word_diff_paired_line(
                &old_text,
                old_highlights.offset(old_ln),
                old_highlights.spans(),
                &new_text,
                new_highlights.offset(new_ln),
                new_highlights.spans(),
            );
            lines[index].spans = removed_spans;
            lines[index + 1].spans = added_spans;
            index += 2;
            continue;
        }

        if let Some((side, line_no, style)) = highlight_side_for_line(&lines[index]) {
            let text = lines[index].text();
            let highlights = match side {
                DiffSide::Old => &old_highlights,
                DiffSide::New => &new_highlights,
            };
            lines[index].spans =
                apply_highlights(&text, highlights.offset(line_no), highlights.spans(), style);
        }
        index += 1;
    }
}

fn highlight_side_for_line(line: &DiffLine) -> Option<(DiffSide, u32, DiffSpanStyle)> {
    match line.style {
        DiffSpanStyle::Context => line
            .new_line_no
            .map(|line_no| (DiffSide::New, line_no, DiffSpanStyle::Context))
            .or_else(|| {
                line.old_line_no
                    .map(|line_no| (DiffSide::Old, line_no, DiffSpanStyle::Context))
            }),
        DiffSpanStyle::Removed => line
            .old_line_no
            .map(|line_no| (DiffSide::Old, line_no, DiffSpanStyle::Unchanged)),
        DiffSpanStyle::Added => line
            .new_line_no
            .map(|line_no| (DiffSide::New, line_no, DiffSpanStyle::Unchanged)),
        DiffSpanStyle::Unchanged | DiffSpanStyle::Separator => None,
    }
}

#[derive(Default)]
pub(crate) struct SideHighlights {
    spans: Vec<HighlightSpan>,
    offsets: Vec<usize>,
}

impl SideHighlights {
    /// Offsets cover every source line, so lines revealed after construction still resolve.
    #[cfg_attr(feature = "hotpath", hotpath::measure(impl_type = "SideHighlights"))]
    pub(crate) fn full(source: &str, line_index: &LineIndex, language: &str) -> Arc<Self> {
        // A grammar the web engine has not linked yet may arrive later, so its plain result is not cached.
        if language == "plaintext"
            || source.is_empty()
            || (!syntax::lex::supports(language) && syntax::grammar(language).is_none())
        {
            return Arc::new(Self::default());
        }
        // Embedded grammars can become available after a transient download failure.
        #[cfg(target_family = "wasm")]
        if language == "markdown"
            || syntax::embedded_languages(language)
                .iter()
                .any(|name| syntax::grammar(name).is_none())
        {
            return Arc::new(Self::uncached(source, line_index, language));
        }
        // Highlight the whole source so collapsed rows still inherit string and comment state.
        HIGHLIGHTS.get_or_insert_with(source, language, || {
            Self::uncached(source, line_index, language)
        })
    }

    fn uncached(source: &str, line_index: &LineIndex, language: &str) -> Self {
        let spans = syntax::highlight(source, language);
        // Without a grammar there are no spans to index, so avoid retaining a per-line table.
        let offsets = if spans.is_empty() {
            Vec::new()
        } else {
            (1..)
                .map_while(|line_no| line_index.get(source, line_no).map(|(offset, _)| offset))
                .collect()
        };
        Self { spans, offsets }
    }

    fn spans(&self) -> &[HighlightSpan] {
        &self.spans
    }

    fn offset(&self, line_no: u32) -> usize {
        line_no
            .checked_sub(1)
            .and_then(|index| self.offsets.get(index as usize))
            .copied()
            .unwrap_or(0)
    }
}

impl RetainedSize for SideHighlights {
    fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.spans.capacity() * std::mem::size_of::<HighlightSpan>()
            + self.offsets.capacity() * std::mem::size_of::<usize>()
    }
}

impl HighlightCache {
    fn get_or_insert_with(
        &self,
        source: &str,
        language: &str,
        compute: impl FnOnce() -> SideHighlights,
    ) -> Arc<SideHighlights> {
        self.get_or_try_insert_with(source, language, || Some(compute()))
            .expect("highlighting always returns a result")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_without_a_grammar_build_no_offset_table() {
        let source = "fn main() {}\n";
        let line_index = LineIndex::from_text(source);
        for (language, mapped) in [("plaintext", false), ("rust", true)] {
            let highlights = SideHighlights::full(source, &line_index, language);
            assert_eq!(!highlights.offsets.is_empty(), mapped, "{language}");
        }
    }

    fn load(cache: &HighlightCache, source: &str, language: &str) -> Arc<SideHighlights> {
        cache.get_or_insert_with(source, language, || {
            SideHighlights::uncached(source, &LineIndex::from_text(source), language)
        })
    }

    #[test]
    fn reuse_crosses_threads_but_content_and_language_changes_miss() {
        let cache = Arc::new(HighlightCache::new(8, 1024 * 1024));
        let source = "const value: usize = 1;\n";
        let first = load(&cache, source, "rust");
        let other_thread = cache.clone();
        let reused = std::thread::spawn(move || {
            other_thread.get_or_insert_with(source, "rust", || panic!("source parsed again"))
        })
        .join()
        .unwrap();
        assert!(Arc::ptr_eq(&first, &reused));
        assert!(!Arc::ptr_eq(
            &first,
            &load(&cache, "const value: usize = 2;\n", "rust")
        ));
        let plain = load(&cache, source, "plaintext");
        assert!(!Arc::ptr_eq(&first, &plain));
        assert!(plain.spans().is_empty());
    }

    #[test]
    fn eviction_respects_recency_and_memory_without_invalidating_live_highlights() {
        let sample = load(&HighlightCache::new(0, 0), "let a = 1;\n", "rust");
        let bytes = sample.retained_bytes();
        for cache in [
            HighlightCache::new(2, usize::MAX),
            HighlightCache::new(8, bytes * 2),
        ] {
            let first = load(&cache, "let a = 1;\n", "rust");
            let second = load(&cache, "let b = 2;\n", "rust");
            assert!(Arc::ptr_eq(&first, &load(&cache, "let a = 1;\n", "rust")));
            load(&cache, "let c = 3;\n", "rust");
            assert!(Arc::ptr_eq(&first, &load(&cache, "let a = 1;\n", "rust")));
            assert!(!Arc::ptr_eq(&second, &load(&cache, "let b = 2;\n", "rust")));
            assert!(!second.spans().is_empty());
        }
        let cache = HighlightCache::new(8, bytes - 1);
        let first = load(&cache, "let a = 1;\n", "rust");
        assert!(!Arc::ptr_eq(&first, &load(&cache, "let a = 1;\n", "rust")));
    }
}
