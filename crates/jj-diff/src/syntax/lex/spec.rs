use super::super::SyntaxToken;
use super::calls::CallRules;
use super::heredoc::HeredocStyle;

#[derive(Clone, Copy)]
pub(super) struct BlockComment {
    pub open: &'static [u8; 2],
    pub close: &'static [u8; 2],
    pub nested: bool,
}

impl BlockComment {
    pub const C: Self = Self {
        open: b"/*",
        close: b"*/",
        nested: false,
    };
    pub const NESTED_C: Self = Self {
        nested: true,
        ..Self::C
    };
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum QuoteStyle {
    Escaped,
    DartRaw,
    Verbatim,
    Doubled,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum LineStyle {
    Normal,
    Instructions,
    Recipes,
}

pub(super) struct LangSpec {
    pub heredoc: Option<HeredocStyle>,
    pub calls: Option<CallRules>,
    pub lines: &'static [&'static str],
    pub block: Option<BlockComment>,
    pub multiline: bool,
    pub indent_groups: bool,
    pub quotes: &'static [u8],
    pub triples: &'static [u8],
    pub raw_triples: bool,
    pub quote_style: QuoteStyle,
    pub keywords: &'static [&'static str],
    pub types: &'static [&'static str],
    pub constants: &'static [&'static str],
    pub ignore_case: bool,
    pub capital_types: bool,
    pub line_style: LineStyle,
    pub symbol_initials: bool,
    pub ident_extra: &'static str,
    pub prefixes: &'static [(&'static str, SyntaxToken)],
    pub bracket_attr: Option<&'static str>,
    pub latex: bool,
}

impl LangSpec {
    pub const BASE: Self = Self {
        heredoc: None,
        calls: None,
        lines: &[],
        block: None,
        multiline: false,
        indent_groups: false,
        quotes: b"\"'",
        triples: b"",
        raw_triples: false,
        quote_style: QuoteStyle::Escaped,
        keywords: &[],
        types: &[],
        constants: &[],
        ignore_case: false,
        capital_types: false,
        line_style: LineStyle::Normal,
        symbol_initials: false,
        ident_extra: "",
        prefixes: &[],
        bracket_attr: None,
        latex: false,
    };

    pub fn contains(&self, table: &[&str], word: &str) -> bool {
        if self.ignore_case {
            table
                .binary_search_by(|entry| {
                    entry
                        .bytes()
                        .cmp(word.bytes().map(|b| b.to_ascii_lowercase()))
                })
                .is_ok()
        } else {
            table.binary_search(&word).is_ok()
        }
    }
}
