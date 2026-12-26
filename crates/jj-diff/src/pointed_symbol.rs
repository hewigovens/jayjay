use crate::DiffSpan;
use crate::syntax::SyntaxToken;

/// The name under the pointer in one line of a diff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PointedSymbol {
    /// With the type, module or variable written before it: `Store::load`, `store.load`.
    pub name: String,
    /// Where the bare name is in the line, in UTF-16 units.
    pub start: u32,
    pub length: u32,
}

/// The name at `offset`, in UTF-16 units, of the line `spans` make up. `None` over keywords, literals, comments and punctuation.
pub fn symbol_at(spans: &[DiffSpan], offset: u32) -> Option<PointedSymbol> {
    let text = tokens(spans);
    let mut units = 0;
    let pointed = text.iter().position(|(c, _)| {
        units += c.len_utf16() as u32;
        units > offset
    })?;
    let is_name = |ix: usize| text.get(ix).is_some_and(|(c, _)| is_name_char(*c));
    if !is_name(pointed) || !can_name(text[pointed].1) {
        return None;
    }
    let start_of = |end: usize| (0..end).rev().take_while(|ix| is_name(*ix)).last();
    let start = start_of(pointed).unwrap_or(pointed);
    let end = (pointed..).find(|ix| !is_name(*ix))?;
    if text[start].0.is_numeric() {
        return None;
    }
    let separator = match text[..start] {
        [.., (':', _), (':', _)] => 2,
        [.., ('.', _)] => 1,
        _ => 0,
    };
    let qualified_start = if separator > 0 {
        start_of(start - separator).unwrap_or(start)
    } else {
        start
    };
    Some(PointedSymbol {
        name: text[qualified_start..end].iter().map(|(c, _)| c).collect(),
        start: utf16_len(&text[..start]),
        length: utf16_len(&text[start..end]),
    })
}

/// Where `name` first stands on its own in the line. One pass, since a minified line can repeat a short name thousands of times.
pub fn find_name(spans: &[DiffSpan], name: &str) -> Option<PointedSymbol> {
    let text = tokens(spans);
    let mut start = 0;
    for word in text.chunk_by(|a, b| is_name_char(a.0) == is_name_char(b.0)) {
        if can_name(word[0].1) && word.iter().map(|(c, _)| *c).eq(name.chars()) {
            return Some(PointedSymbol {
                name: name.to_owned(),
                start,
                length: utf16_len(word),
            });
        }
        start += utf16_len(word);
    }
    None
}

fn tokens(spans: &[DiffSpan]) -> Vec<(char, SyntaxToken)> {
    spans
        .iter()
        .flat_map(|span| span.text.chars().map(|c| (c, span.token)))
        .collect()
}

fn utf16_len(text: &[(char, SyntaxToken)]) -> u32 {
    text.iter().map(|(c, _)| c.len_utf16() as u32).sum()
}

fn is_name_char(c: char) -> bool {
    c == '_' || c == '$' || c.is_alphanumeric()
}

fn can_name(token: SyntaxToken) -> bool {
    !matches!(
        token,
        SyntaxToken::Keyword
            | SyntaxToken::StringLit
            | SyntaxToken::Comment
            | SyntaxToken::Number
            | SyntaxToken::Escape
    )
}

#[cfg(all(test, feature = "syntax"))]
mod tests {
    use super::*;

    #[test]
    fn the_name_under_the_pointer_comes_with_what_qualifies_it() {
        let line = "let é = Store::load(self.size, \"load\"); // load";
        let spans = &crate::highlight_file("a.rs", line)[0];
        let at = |text: &str| {
            let start = line.find(text).unwrap();
            let offset = line[..start].encode_utf16().count() as u32;
            symbol_at(spans, offset).map(|found| (found.name, found.start - offset, found.length))
        };
        let found = |name: &str, length| Some((name.to_owned(), 0, length));

        assert_eq!(at("load("), found("Store::load", 4));
        assert_eq!(at("Store"), found("Store", 5));
        assert_eq!(at("size"), found("self.size", 4));
        for nothing in [
            "let",
            "::",
            "\"load",
            "load\"",
            "// load",
            "load\"); // load",
        ] {
            assert_eq!(at(nothing), None, "{nothing}");
        }
        assert_eq!(symbol_at(spans, line.encode_utf16().count() as u32), None);
    }

    #[test]
    fn a_name_is_placed_where_it_stands_on_its_own() {
        let line = "/* 😀 load */ reload(\"load\"); fn load() {}";
        let spans = &crate::highlight_file("a.rs", line)[0];
        let start = line[..line.find("load()").unwrap()].encode_utf16().count() as u32;
        let found = |name| find_name(spans, name).map(|found| (found.start, found.length));
        assert_eq!(found("load"), Some((start, 4)));
        assert_eq!(found("loa"), None);
    }
}
