use super::super::spec::{BlockComment, LangSpec, LineStyle};
use crate::syntax::SyntaxToken::{Function, Variable};

pub(super) const BATCH: LangSpec = LangSpec {
    indent_groups: true,
    keywords: &[
        "call", "do", "echo", "else", "endlocal", "exist", "exit", "for", "goto", "if", "in",
        "not", "off", "on", "pause", "rem", "set", "setlocal", "shift", "start",
    ],
    ignore_case: true,
    quotes: b"\"",
    ..LangSpec::BASE
};

pub(super) const CMAKE: LangSpec = LangSpec {
    multiline: true,
    quotes: b"\"",
    indent_groups: true,
    keywords: &[
        "block",
        "break",
        "continue",
        "else",
        "elseif",
        "endblock",
        "endforeach",
        "endfunction",
        "endif",
        "endmacro",
        "endwhile",
        "foreach",
        "function",
        "if",
        "macro",
        "return",
        "while",
    ],
    ignore_case: true,
    lines: &["#"],
    ..LangSpec::BASE
};

pub(super) const MAKE: LangSpec = LangSpec {
    indent_groups: true,
    keywords: &[
        "define", "else", "endef", "endif", "export", "ifdef", "ifeq", "ifndef", "ifneq",
        "include", "override", "private", "unexport", "vpath",
    ],
    line_style: LineStyle::Recipes,
    lines: &["#"],
    ident_extra: "-.",
    ..LangSpec::BASE
};

pub(super) const JSON: LangSpec = LangSpec {
    constants: &["false", "null", "true"],
    lines: &["//"],
    block: Some(BlockComment::C),
    quotes: b"\"",
    ..LangSpec::BASE
};

pub(super) const TOML: LangSpec = LangSpec {
    indent_groups: true,
    constants: &["false", "inf", "nan", "true"],
    lines: &["#"],
    triples: b"\"'",
    ident_extra: "-",
    ..LangSpec::BASE
};

pub(super) const YAML: LangSpec = LangSpec {
    multiline: true,
    indent_groups: true,
    constants: &["false", "null", "true"],
    lines: &["#"],
    ignore_case: true,
    ident_extra: "-",
    ..LangSpec::BASE
};

pub(super) const INI: LangSpec = LangSpec {
    indent_groups: true,
    lines: &["#", ";"],
    constants: &["false", "null", "true"],
    ignore_case: true,
    ident_extra: "-.",
    ..LangSpec::BASE
};

pub(super) const FLUENT: LangSpec = LangSpec {
    quotes: b"\"",
    indent_groups: true,
    lines: &["#"],
    prefixes: &[("$", Variable), ("-", Function)],
    ident_extra: "-",
    ..LangSpec::BASE
};

pub(super) const SOLIDITY: LangSpec = LangSpec {
    lines: &["//"],
    block: Some(BlockComment::C),
    keywords: &[
        "abstract",
        "anonymous",
        "as",
        "assembly",
        "break",
        "calldata",
        "catch",
        "constant",
        "constructor",
        "continue",
        "contract",
        "delete",
        "do",
        "else",
        "emit",
        "enum",
        "error",
        "event",
        "external",
        "fallback",
        "for",
        "from",
        "function",
        "if",
        "immutable",
        "import",
        "indexed",
        "interface",
        "internal",
        "is",
        "library",
        "mapping",
        "memory",
        "modifier",
        "new",
        "override",
        "payable",
        "pragma",
        "private",
        "public",
        "pure",
        "receive",
        "require",
        "return",
        "returns",
        "revert",
        "solidity",
        "storage",
        "struct",
        "throw",
        "try",
        "type",
        "unchecked",
        "using",
        "view",
        "virtual",
        "while",
    ],
    types: &[
        "address", "bool", "byte", "bytes", "bytes1", "bytes10", "bytes11", "bytes12", "bytes13",
        "bytes14", "bytes15", "bytes16", "bytes17", "bytes18", "bytes19", "bytes2", "bytes20",
        "bytes21", "bytes22", "bytes23", "bytes24", "bytes25", "bytes26", "bytes27", "bytes28",
        "bytes29", "bytes3", "bytes30", "bytes31", "bytes32", "bytes4", "bytes5", "bytes6",
        "bytes7", "bytes8", "bytes9", "fixed", "int", "int104", "int112", "int120", "int128",
        "int136", "int144", "int152", "int16", "int160", "int168", "int176", "int184", "int192",
        "int200", "int208", "int216", "int224", "int232", "int24", "int240", "int248", "int256",
        "int32", "int40", "int48", "int56", "int64", "int72", "int8", "int80", "int88", "int96",
        "string", "ufixed", "uint", "uint104", "uint112", "uint120", "uint128", "uint136",
        "uint144", "uint152", "uint16", "uint160", "uint168", "uint176", "uint184", "uint192",
        "uint200", "uint208", "uint216", "uint224", "uint232", "uint24", "uint240", "uint248",
        "uint256", "uint32", "uint40", "uint48", "uint56", "uint64", "uint72", "uint8", "uint80",
        "uint88", "uint96",
    ],
    constants: &["false", "true"],
    capital_types: true,
    ..LangSpec::BASE
};

pub(super) const CODEOWNERS: LangSpec = LangSpec {
    quotes: b"",
    ident_extra: "-/",
    ..LangSpec::BASE
};

pub(super) const GO_MODULE: LangSpec = LangSpec {
    line_style: LineStyle::Instructions,
    lines: &["//"],
    quotes: b"\"`",
    keywords: &[
        "exclude",
        "go",
        "godebug",
        "ignore",
        "module",
        "replace",
        "require",
        "retract",
        "tool",
        "toolchain",
        "use",
    ],
    ..LangSpec::BASE
};
