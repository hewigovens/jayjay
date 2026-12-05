use self::Lexer::Scanner;
use super::super::spec::LangSpec;
use super::{apple, clike, dsl, formats, functional, scripting, shaders};

pub(crate) enum Lexer {
    Scanner(&'static LangSpec),
    GitPattern { attributes: bool },
    Markdown,
    Xml,
}

pub(crate) fn language(name: &str) -> Option<Lexer> {
    match name {
        "gitignore" if cfg!(feature = "lang-gitignore") => {
            Some(Lexer::GitPattern { attributes: false })
        }
        "gitattributes" if cfg!(feature = "lang-gitattributes") => {
            Some(Lexer::GitPattern { attributes: true })
        }
        "gomod" if cfg!(feature = "lang-gomod") => Some(Scanner(&formats::GO_MODULE)),
        "clojure" if cfg!(feature = "lang-clojure") => Some(Scanner(&functional::CLOJURE)),
        "objc" if cfg!(feature = "lang-objc") => Some(Scanner(&apple::OBJC)),
        "objcpp" if cfg!(feature = "lang-objcpp") => Some(Scanner(&apple::OBJCPP)),
        "openstep" if cfg!(feature = "lang-openstep") => Some(Scanner(&apple::OPENSTEP)),
        "xcconfig" if cfg!(feature = "lang-xcconfig") => Some(Scanner(&apple::XCCONFIG)),
        "codeowners" if cfg!(feature = "lang-codeowners") => Some(Scanner(&formats::CODEOWNERS)),
        "gowork" if cfg!(feature = "lang-gowork") => Some(Scanner(&formats::GO_MODULE)),
        "haskell" if cfg!(feature = "lang-haskell") => Some(Scanner(&functional::HASKELL)),
        "purescript" if cfg!(feature = "lang-purescript") => Some(Scanner(&functional::PURESCRIPT)),
        "lean" if cfg!(feature = "lang-lean") => Some(Scanner(&functional::LEAN)),
        "ocaml" if cfg!(feature = "lang-ocaml") => Some(Scanner(&functional::OCAML)),
        "fsharp" if cfg!(feature = "lang-fsharp") => Some(Scanner(&functional::FSHARP)),
        "commonlisp" if cfg!(feature = "lang-commonlisp") => Some(Scanner(&functional::COMMONLISP)),
        "elixir" if cfg!(feature = "lang-elixir") => Some(Scanner(&functional::ELIXIR)),
        "wgsl" if cfg!(feature = "lang-wgsl") => Some(Scanner(&shaders::WGSL)),
        "glsl" if cfg!(feature = "lang-glsl") => Some(Scanner(&shaders::GLSL)),
        "hlsl" if cfg!(feature = "lang-hlsl") => Some(Scanner(&shaders::HLSL)),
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
