use super::super::spec::{BlockComment, LangSpec};
use crate::syntax::SyntaxToken::*;

pub(super) const OBJC: LangSpec = LangSpec {
    block: Some(BlockComment::C),
    lines: &["//"],
    capital_types: true,
    prefixes: &[("@", Keyword), ("#", Keyword)],
    keywords: &[
        "auto",
        "break",
        "case",
        "catch",
        "class",
        "const",
        "constexpr",
        "continue",
        "default",
        "delete",
        "do",
        "else",
        "enum",
        "extern",
        "for",
        "if",
        "inline",
        "namespace",
        "new",
        "private",
        "protected",
        "public",
        "return",
        "static",
        "struct",
        "switch",
        "template",
        "typedef",
        "typename",
        "using",
        "virtual",
        "volatile",
        "while",
    ],
    types: &[
        "BOOL", "Class", "IMP", "SEL", "bool", "char", "double", "float", "id", "int", "long",
        "short", "signed", "size_t", "unsigned", "void",
    ],
    constants: &[
        "NO", "NULL", "YES", "false", "nil", "nullptr", "self", "super", "true",
    ],
    ..LangSpec::BASE
};

pub(super) const OBJCPP: LangSpec = OBJC;

pub(super) const OPENSTEP: LangSpec = LangSpec {
    block: Some(BlockComment::C),
    lines: &["//"],
    quotes: b"\"",
    ..LangSpec::BASE
};

pub(super) const XCCONFIG: LangSpec = LangSpec {
    lines: &["//"],
    quotes: b"\"",
    prefixes: &[("#", Keyword)],
    ..LangSpec::BASE
};
