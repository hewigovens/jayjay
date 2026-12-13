use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;

use super::{MAX_ATOMS, Subtree};
use crate::syntax::{SyntaxToken, lex};

pub(super) struct Atom<'a> {
    pub(super) key: (u16, &'a str),
    pub(super) range: Range<usize>,
}

pub(super) fn subtrees(
    text: &str,
    language: &str,
    atoms: &[Atom<'_>],
    check: &dyn Fn() -> Option<()>,
) -> Option<Vec<Subtree>> {
    let hashes = RangeHashes::new(atoms);
    let group_by_indent = lex::groups_by_indent(language);
    let mut ranges = Vec::new();
    let mut frames = Vec::new();
    let mut line = 0;
    let mut adjacent = 0;
    let mut statement = 0;
    let mut section = None;
    let mut paragraph = 0;
    let mut indents = Vec::new();
    let mut ruby_blocks = Vec::new();
    let mut end = 0;

    for (i, atom) in atoms.iter().enumerate() {
        check()?;
        let gap = &text[end..atom.range.start];
        end = atom.range.end;
        if i == 0 || gap.contains('\n') {
            ranges.push(line..i);
            adjacent = line;
            line = i;
            let blank = gap.bytes().filter(|&b| b == b'\n').count() > 1;
            if blank {
                adjacent = i;
                if group_by_indent {
                    ranges.push(paragraph..i);
                    paragraph = i;
                }
            }
            if group_by_indent {
                let indent = gap.rsplit('\n').next()?.len();
                while let Some(&(col, first)) = indents.last()
                    && col >= indent
                {
                    indents.pop();
                    ranges.push(first..i);
                }
                indents.push((indent, i));
            }
        }

        if language == "markdown" {
            let heading = atom.key.0 == SyntaxToken::Section as u16;
            let fence = atom.key.0 == SyntaxToken::StringLit as u16;
            if (heading || fence)
                && let Some(first) = section
            {
                ranges.push(first..i);
            }
            if heading {
                section = Some(i);
            }
        }
        if language == "ruby" && atom.key.0 == SyntaxToken::Keyword as u16 {
            let previous = (i > line).then(|| atoms[i - 1].key.1);
            if atom.opens_ruby_block(previous, atoms[line].key.1, text) {
                ruby_blocks.push(if atom.key.1 == "do" { line } else { i });
            } else if atom.key.1 == "end"
                && !matches!(previous, Some("." | "::"))
                && let Some(first) = ruby_blocks.pop()
            {
                ranges.push(first..i + 1);
            }
        }
        match atom.delimiter() {
            Some(open @ ("(" | "[" | "{")) => {
                let first = if i == line { adjacent } else { line };
                let header = if open == "{" { first.max(statement) } else { i };
                frames.push((open, i, header, statement));
                statement = i + 1;
            }
            Some(close @ (")" | "]" | "}")) => {
                let Some((open, start, header, enclosing_statement)) = frames.pop() else {
                    continue;
                };
                if !matches!((open, close), ("(", ")") | ("[", "]") | ("{", "}")) {
                    statement = i + 1;
                    continue;
                }
                ranges.push(start..i + 1);
                if header < start {
                    ranges.push(header..i + 1);
                }
                statement = if open == "{" {
                    i + 1
                } else {
                    enclosing_statement
                };
            }
            Some(";") => statement = i + 1,
            _ => {}
        }
    }
    ranges.push(line..atoms.len());
    if let Some(first) = section {
        ranges.push(first..atoms.len());
    }
    if group_by_indent {
        ranges.push(paragraph..atoms.len());
        ranges.extend(indents.into_iter().map(|(_, first)| first..atoms.len()));
    }
    ranges.sort_unstable_by_key(|r| (r.start, r.end));
    ranges.dedup();
    let mut subtrees = Vec::new();
    for range in ranges {
        check()?;
        if range.len() < 2 {
            continue;
        }
        subtrees.push(Subtree {
            hash: hashes.get(&range),
            atoms: range,
        });
    }
    Some(subtrees)
}

fn endless_method(tail: &str) -> bool {
    let line = tail.lines().next().unwrap_or("").trim_start();
    let name = line
        .find(|c: char| c.is_whitespace() || c == '(')
        .unwrap_or(line.len());
    let mut tail = line[name..].trim_start();
    if tail.starts_with('(') {
        let mut depth = 0;
        for (i, c) in tail.char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        tail = tail[i + 1..].trim_start();
                        break;
                    }
                }
                _ => {}
            }
        }
    }
    tail.starts_with('=')
}

impl Atom<'_> {
    fn opens_ruby_block(&self, previous: Option<&str>, first: &str, text: &str) -> bool {
        if matches!(previous, Some("." | "::")) {
            return false;
        }
        match self.key.1 {
            "class" | "module" | "begin" | "case" => true,
            "def" => !endless_method(&text[self.range.end..]),
            "if" | "unless" | "for" | "while" | "until" => {
                matches!(previous, None | Some("=" | "(" | "," | "then"))
            }
            "do" => !matches!(first, "for" | "while" | "until"),
            _ => false,
        }
    }

    fn delimiter(&self) -> Option<&str> {
        (self.key.0 == SyntaxToken::Punctuation as u16).then_some(self.key.1)
    }
}

pub(super) fn tokenize<'a>(
    text: &'a str,
    language: &str,
    check: &dyn Fn() -> Option<()>,
) -> Option<Vec<Atom<'a>>> {
    let mut atoms = Vec::new();
    if language == "markdown" {
        for span in lex::document_spans(text) {
            check()?;
            if atoms.len() == MAX_ATOMS {
                return None;
            }
            atoms.push(Atom {
                key: (span.token as u16, &text[span.start..span.end]),
                range: span.start..span.end,
            });
        }
        return Some(atoms);
    }
    for span in lex::scan(text, language, false)? {
        let mut start = span.start;
        while start < span.end {
            check()?;
            let rest = &text[start..span.end];
            let first = rest.chars().next()?;
            let attribute =
                matches!(language, "csharp" | "php") && span.token == SyntaxToken::Attribute;
            let embedded_bracket = attribute && matches!(first, '[' | ']');
            let token = if embedded_bracket {
                SyntaxToken::Punctuation
            } else {
                span.token
            };
            let len = match token {
                SyntaxToken::Attribute if attribute => rest.find(['[', ']']).unwrap_or(rest.len()),
                SyntaxToken::Plain if first.is_whitespace() => rest.len() - rest.trim_start().len(),
                SyntaxToken::Plain if language == "xml" => {
                    rest.split(['\r', '\n']).next()?.trim_end().len()
                }
                SyntaxToken::Plain if first.is_alphanumeric() => rest
                    .find(|c: char| !c.is_alphanumeric())
                    .unwrap_or(rest.len()),
                SyntaxToken::Plain | SyntaxToken::Punctuation | SyntaxToken::Operator => {
                    first.len_utf8()
                }
                _ => rest.len(),
            };
            let end = start + len;
            if !first.is_whitespace() || span.token != SyntaxToken::Plain {
                if atoms.len() == MAX_ATOMS {
                    return None;
                }
                atoms.push(Atom {
                    key: (token as u16, &text[start..end]),
                    range: start..end,
                });
            }
            start = end;
        }
    }
    Some(atoms)
}

// Nested ranges share prefixes so hashing deeply nested input takes linear work. The matcher verifies exact atom keys after comparing hashes.
struct RangeHashes {
    prefix: Vec<u64>,
    powers: Vec<u64>,
}

impl RangeHashes {
    fn new(atoms: &[Atom<'_>]) -> Self {
        const BASE: u64 = 0x100000001b3;
        let mut prefix = vec![0u64];
        let mut powers = vec![1u64];
        for atom in atoms {
            let mut hash = DefaultHasher::new();
            atom.key.hash(&mut hash);
            prefix.push(
                prefix
                    .last()
                    .unwrap()
                    .wrapping_mul(BASE)
                    .wrapping_add(hash.finish()),
            );
            powers.push(powers.last().unwrap().wrapping_mul(BASE));
        }
        Self { prefix, powers }
    }

    fn get(&self, range: &Range<usize>) -> u64 {
        self.prefix[range.end]
            .wrapping_sub(self.prefix[range.start].wrapping_mul(self.powers[range.len()]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adjacent_strings_with_interpolation_and_escapes_are_separate_atoms() {
        let source = r#""a\n${name}""b\t界""#;
        let atoms = tokenize(source, "cmake", &|| Some(())).unwrap();
        let keys: Vec<_> = atoms.iter().map(|atom| atom.key).collect();
        assert_eq!(
            keys,
            [
                (SyntaxToken::StringLit as u16, r#""a\n${name}""#),
                (SyntaxToken::StringLit as u16, r#""b\t界""#)
            ]
        );
    }
}
