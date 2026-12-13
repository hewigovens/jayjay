use super::anchors::Match;
use super::side::{Instant, Side, analysis_deadline};
use crate::types::{DiffLine, DiffSpanStyle, FileDiff, LineSpan, MovedRow};

pub(super) struct MovedLines {
    pub(super) atoms: Match,
    pub(super) old_lines: LineSpan,
    pub(super) new_lines: LineSpan,
}

impl MovedLines {
    pub(super) fn new([old, new]: [&Side<'_>; 2], atoms: Match) -> Option<Self> {
        Some(Self {
            old_lines: old.lines.lines_within(old.text, old.tree.span(&atoms.0))?,
            new_lines: new.lines.lines_within(new.text, new.tree.span(&atoms.1))?,
            atoms,
        })
    }

    pub(super) fn find(diff: &FileDiff, old: &str, new: &str) -> Option<Vec<Self>> {
        let deadline = analysis_deadline(old, new)?;
        let grammar = crate::syntax::grammar(&diff.language);
        if grammar.is_none() && !crate::syntax::lex::supports(&diff.language) {
            return None;
        }
        let check = || (Instant::now() < deadline).then_some(());
        let old = Side::parse(old, grammar.as_ref(), &diff.language, &check)?;
        let new = Side::parse(new, grammar.as_ref(), &diff.language, &check)?;
        let moved = old.matches(&new, diff).1;
        check()?;
        Some(
            moved
                .into_iter()
                .filter_map(|atoms| {
                    let block = Self::new([&old, &new], atoms)?;
                    let old_atoms = &block.atoms.0;
                    // Single lines help align the surrounding context. A complete JSON record can also move as a single line.
                    let mut keys = old.keys(old_atoms.clone()).map(|(_, text)| text);
                    let record = diff.language == "json"
                        && keys.next() == Some("{")
                        && keys.next() != Some("}")
                        && old
                            .keys(old_atoms.clone())
                            .rev()
                            .find(|(_, text)| *text != ",")
                            .is_some_and(|(_, text)| text == "}");
                    (grammar.is_some()
                        || record
                        || block.old_lines.count > 1 && block.new_lines.count > 1)
                        .then_some(block)
                })
                .collect(),
        )
    }

    pub(super) fn row(&self, line: &DiffLine) -> Option<MovedRow> {
        MovedRow::of(line, self.lines())
    }

    pub(super) fn lines(&self) -> [LineSpan; 2] {
        [self.old_lines, self.new_lines]
    }
}

impl MovedRow {
    /// Links a changed line inside `[old, new]` copies of a block to the other copy.
    pub(super) fn of(line: &DiffLine, [old, new]: [LineSpan; 2]) -> Option<Self> {
        let (number, own, other) = match line.style {
            DiffSpanStyle::Removed => (line.old_line_no?, old, new),
            DiffSpanStyle::Added => (line.new_line_no?, new, old),
            _ => return None,
        };
        (own.start..own.start + own.count)
            .contains(&number)
            .then_some(Self {
                counterpart_line: other.start,
                starts_block: number == own.start,
            })
    }
}
