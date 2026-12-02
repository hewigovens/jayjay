use self::Lexer::Scanner;
use super::super::spec::LangSpec;
use super::{clike, dsl, formats, scripting};

pub(crate) enum Lexer {
    Scanner(&'static LangSpec),
    Markdown,
    Xml,
}

pub(crate) fn language(name: &str) -> Option<Lexer> {
    match name {
        "batch" if cfg!(feature = "lang-batch") => Some(Scanner(&formats::BATCH)),
        "cmake" if cfg!(feature = "lang-cmake") => Some(Scanner(&formats::CMAKE)),
        "fluent" if cfg!(feature = "lang-fluent") => Some(Scanner(&formats::FLUENT)),
        "ini" if cfg!(feature = "lang-ini") => Some(Scanner(&formats::INI)),
        "json" if cfg!(feature = "lang-json") => Some(Scanner(&formats::JSON)),
        "make" if cfg!(feature = "lang-make") => Some(Scanner(&formats::MAKE)),
        "solidity" if cfg!(feature = "lang-solidity") => Some(Scanner(&formats::SOLIDITY)),
        "toml" if cfg!(feature = "lang-toml") => Some(Scanner(&formats::TOML)),
        "yaml" if cfg!(feature = "lang-yaml") => Some(Scanner(&formats::YAML)),
        "csharp" if cfg!(feature = "lang-csharp") => Some(Scanner(&clike::CSHARP)),
        "dart" if cfg!(feature = "lang-dart") => Some(Scanner(&clike::DART)),
        "groovy" if cfg!(feature = "lang-groovy") => Some(Scanner(&clike::GROOVY)),
        "kotlin" if cfg!(feature = "lang-kotlin") => Some(Scanner(&clike::KOTLIN)),
        "proto" if cfg!(feature = "lang-proto") => Some(Scanner(&clike::PROTO)),
        "scala" if cfg!(feature = "lang-scala") => Some(Scanner(&clike::SCALA)),
        "php" if cfg!(feature = "lang-php") => Some(Scanner(&scripting::PHP)),
        "r" if cfg!(feature = "lang-r") => Some(Scanner(&scripting::R)),
        "ruby" if cfg!(feature = "lang-ruby") => Some(Scanner(&scripting::RUBY)),
        "dockerfile" if cfg!(feature = "lang-dockerfile") => Some(Scanner(&dsl::DOCKERFILE)),
        "graphql" if cfg!(feature = "lang-graphql") => Some(Scanner(&dsl::GRAPHQL)),
        "hcl" if cfg!(feature = "lang-hcl") => Some(Scanner(&dsl::HCL)),
        "just" if cfg!(feature = "lang-just") => Some(Scanner(&dsl::JUST)),
        "latex" if cfg!(feature = "lang-latex") => Some(Scanner(&dsl::LATEX)),
        "scss" if cfg!(feature = "lang-scss") => Some(Scanner(&dsl::SCSS)),
        "sql" if cfg!(feature = "lang-sql") => Some(Scanner(&dsl::SQL)),
        "markdown" if cfg!(feature = "lang-markdown") => Some(Lexer::Markdown),
        "xml" if cfg!(feature = "lang-xml") => Some(Lexer::Xml),
        _ => None,
    }
}
