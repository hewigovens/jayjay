use super::objc::Selectors;
use crate::syntax::SyntaxToken::{self, *};

#[derive(Default)]
pub(super) struct Names<'a> {
    pub(super) previous: &'a str,
    objc: Selectors,
    before: &'a str,
    pub previous_kind: Option<SyntaxToken>,
    declaration: &'a str,
    header_line_break: bool,
    header_delimiters: Vec<&'static str>,
    depth: usize,
    scopes: Vec<(usize, &'a str)>,
    instruction: &'a str,
    docker_options: bool,
    pub docker_exec: bool,
}

impl<'a> Names<'a> {
    pub fn toml_key_position(&self, line_start: bool) -> bool {
        line_start || matches!(self.previous, "." | "{" | ",")
    }

    pub fn classify(
        &mut self,
        language: &str,
        word: &'a str,
        tail: &str,
        token: SyntaxToken,
        line_start: bool,
        call: bool,
    ) -> SyntaxToken {
        if token == Comment || word.starts_with(char::is_whitespace) {
            if !self.declaration.is_empty() {
                self.header_line_break |= word.contains(['\r', '\n']);
            }
            return token;
        }
        if std::mem::take(&mut self.header_line_break) && !self.continues_header(word) {
            self.declaration = "";
        }
        let scope = self
            .scopes
            .last()
            .filter(|(depth, _)| *depth == self.depth)
            .map_or("", |(_, kind)| *kind);
        let next = || tail.trim_start_matches([' ', '\t']);
        let identifier = matches!(token, Variable | Type);
        let selector = matches!(language, "objc" | "objcpp")
            && self
                .objc
                .observe(word, token, tail, self.previous, line_start);
        let kind = match language {
            "commonlisp" | "clojure" if token == Variable && self.previous == "(" => Function,
            "cmake"
                if matches!(
                    word,
                    "ON" | "OFF" | "TRUE" | "FALSE" | "YES" | "NO" | "NOTFOUND"
                ) =>
            {
                Constant
            }
            "ruby"
                if matches!(word, "__FILE__" | "__LINE__" | "__ENCODING__")
                    && token == Variable =>
            {
                Constant
            }
            "ruby"
                if token == Type
                    && uppercase(word)
                    && self.previous != "::"
                    && !matches!(self.previous, "class" | "module") =>
            {
                Constant
            }
            "php" if identifier => self.php_identifier(word, token),
            "scala" | "dart" | "solidity" | "kotlin" if identifier && self.previous == "." => {
                Property
            }
            "dart" | "solidity" if identifier && next().starts_with(':') => Property,
            "solidity" if identifier && scope == "struct" && next().starts_with(';') => Property,
            "kotlin"
                if identifier
                    && self.declaration == "class"
                    && next().starts_with(':')
                    && matches!(self.previous, "(" | ",") =>
            {
                Property
            }
            "kotlin"
                if identifier
                    && matches!(self.previous, "val" | "var")
                    && (scope == "class" || self.declaration == "class") =>
            {
                Property
            }
            "proto" | "kotlin" | "solidity" | "dart"
                if identifier && scope == "enum" && matches!(self.previous, "{" | "," | ";") =>
            {
                Constant
            }
            "proto" if identifier && next().starts_with(['=', ':']) => Property,
            "csharp"
                if identifier
                    && (scope == "enum" && matches!(self.previous, "{" | ",")
                        || self.previous == "where"
                        || !self.declaration.is_empty() && matches!(self.previous, "<" | ",")) =>
            {
                Property
            }
            "scss"
                if token == Variable
                    && (matches!(self.previous, "." | "#")
                        || next().starts_with(':') && !word.starts_with('$')) =>
            {
                Property
            }
            "scss" if token == Variable && next().starts_with('{') && !word.starts_with('$') => Tag,
            "hcl" if identifier && next().starts_with('=') && !next().starts_with("==") => Property,
            "sql"
                if token == Variable
                    && !["as", "from", "join", "into", "table", "update"]
                        .iter()
                        .any(|kw| self.previous.eq_ignore_ascii_case(kw))
                    && !next().starts_with('.') =>
            {
                Property
            }
            "make"
                if identifier
                    && line_start
                    && [":=", "?=", "+=", "!=", "=", "::="]
                        .iter()
                        .any(|op| next().starts_with(op)) =>
            {
                Constant
            }
            "lean" => self.lean_name(word, tail, token),
            _ => token,
        };
        let kind =
            if selector || call && (kind == Variable || kind == Property && self.previous == ".") {
                Function
            } else {
                kind
            };
        self.update_scope(language, word, token);
        self.before = self.previous;
        self.previous = word;
        self.previous_kind = Some(kind);
        kind
    }

    fn php_identifier(&self, word: &str, token: SyntaxToken) -> SyntaxToken {
        let modifier = |s: &str| {
            matches!(
                s,
                "public" | "private" | "protected" | "static" | "readonly" | "var"
            )
        };
        if self.before == "-" && self.previous == ">"
            || word.starts_with('$')
                && (self.previous == "::"
                    || modifier(self.previous)
                    || modifier(self.before) && self.previous.starts_with(char::is_alphabetic))
        {
            Property
        } else if self.previous == "const" || uppercase(word) && word.len() > 1 {
            Constant
        } else {
            token
        }
    }

    fn continues_header(&self, word: &str) -> bool {
        let separator = |word: &str| {
            matches!(
                word,
                ":" | "," | "extends" | "implements" | "with" | "where" | "is"
            )
        };
        !self.header_delimiters.is_empty()
            || separator(word)
            || separator(self.previous)
            || matches!(word, "{" | "(" | "<" | "constructor")
            || matches!(self.previous, "class" | "struct" | "enum")
    }

    fn update_scope(&mut self, language: &str, word: &'a str, token: SyntaxToken) {
        if matches!(
            language,
            "csharp" | "kotlin" | "dart" | "solidity" | "proto"
        ) {
            match word {
                "class" | "struct" | "enum"
                    if token == Keyword && !matches!(self.previous, "::" | "." | ":") =>
                {
                    if !(self.declaration == "enum" && word == "class") {
                        self.declaration = word;
                    }
                }
                "(" if !self.declaration.is_empty() => self.header_delimiters.push(")"),
                "<" if !self.declaration.is_empty()
                    && self.header_delimiters.last() != Some(&")") =>
                {
                    self.header_delimiters.push(">")
                }
                ")" | ">" if self.header_delimiters.last() == Some(&word) => {
                    self.header_delimiters.pop();
                }
                "{" => {
                    self.depth += 1;
                    if !self.declaration.is_empty() && self.header_delimiters.is_empty() {
                        self.scopes
                            .push((self.depth, std::mem::take(&mut self.declaration)));
                    }
                }
                "}" => {
                    if self
                        .scopes
                        .last()
                        .is_some_and(|(depth, _)| *depth == self.depth)
                    {
                        self.scopes.pop();
                    }
                    self.depth = self.depth.saturating_sub(1);
                    if self.header_delimiters.is_empty() {
                        self.declaration = "";
                    }
                }
                ";" => {
                    self.declaration = "";
                    self.header_delimiters.clear();
                }
                _ => {}
            }
        }
    }

    fn lean_name(&mut self, word: &'a str, tail: &str, token: SyntaxToken) -> SyntaxToken {
        let named = matches!(
            word,
            "abbrev" | "axiom" | "def" | "instance" | "lemma" | "opaque" | "theorem"
        );
        if token == Keyword && named {
            self.declaration = word;
            return token;
        }
        if word == "rec" && self.previous == "let" {
            return Keyword;
        }
        let qualifier =
            matches!(token, Variable | Type) && tail.starts_with('.') && !tail.starts_with(".{");
        if word == "." || qualifier {
            return token;
        }
        if !std::mem::take(&mut self.declaration).is_empty() && token == Variable {
            Function
        } else {
            token
        }
    }

    pub fn ends_operand(&self) -> bool {
        self.previous_kind == Some(Number) || matches!(self.previous, ")" | "]" | "}")
    }

    pub fn docker_heredoc(&self) -> bool {
        ["run", "copy", "add"]
            .iter()
            .any(|s| self.instruction.eq_ignore_ascii_case(s))
    }

    pub fn docker_option(&self, word: &str) -> bool {
        self.docker_options && word.starts_with("--") && word.contains('=')
    }

    pub fn docker_pair(
        &mut self,
        word: &'a str,
        line_start: bool,
        token: SyntaxToken,
        word_start: bool,
        tail: &str,
    ) -> Option<usize> {
        if line_start {
            self.instruction = if token == Keyword { word } else { "" };
            self.docker_options = token == Keyword;
            self.docker_exec = false;
            return None;
        }
        let first_argument = self.docker_options;
        if self.docker_options && !word.starts_with("--") && word != "\\" {
            self.docker_options = false;
            self.docker_exec = word.starts_with('[')
                && ["run", "entrypoint", "cmd", "shell", "add", "copy"]
                    .iter()
                    .any(|s| self.instruction.eq_ignore_ascii_case(s));
        }
        if ["arg", "env", "label"]
            .iter()
            .any(|s| self.instruction.eq_ignore_ascii_case(s))
        {
            if !word_start {
                return None;
            }
            if token == Plain
                && let Some((key, _)) = word.split_once('=')
            {
                return (!key.is_empty()).then_some(key.len());
            }
            if token == StringLit && tail.starts_with('=') {
                return Some(word.len());
            }
            if first_argument && matches!(token, Plain | StringLit) {
                self.instruction = "";
                return Some(word.len());
            }
        }
        None
    }
}

fn uppercase(word: &str) -> bool {
    word.bytes().any(|b| b.is_ascii_uppercase())
        && word
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}
