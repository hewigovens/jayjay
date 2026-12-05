use super::fluent::Fluent;
use super::heredoc::Heredocs;
use super::langs::{Lexer, language};
use super::literals::LiteralContext;
use super::names::Names;
use super::php::Php;
use super::shell::variable_len;
use super::spec::{BlockComment, LangSpec, LineStyle, QuoteStyle};
use super::{git_pattern, markdown, spans::Spans, xml};
use crate::syntax::{HighlightSpan, SyntaxToken};
use SyntaxToken::*;

pub fn supports(name: &str) -> bool {
    language(name).is_some()
}

pub(crate) fn groups_by_indent(name: &str) -> bool {
    match language(name) {
        Some(Lexer::Markdown | Lexer::Xml) => true,
        Some(Lexer::Scanner(spec)) => spec.indent_groups,
        Some(Lexer::GitPattern { .. }) | None => false,
    }
}

pub(crate) fn highlight(source: &str, name: &str) -> Option<Vec<HighlightSpan>> {
    scan(source, name, true)
}

pub(crate) fn scan(
    source: &str,
    name: &str,
    highlight_strings: bool,
) -> Option<Vec<HighlightSpan>> {
    let spec = match language(name)? {
        Lexer::GitPattern { attributes } => {
            return Some(git_pattern::highlight(source, attributes));
        }
        Lexer::Markdown => return Some(markdown::highlight(source)),
        Lexer::Xml => return Some(xml::highlight(source, highlight_strings)),
        Lexer::Scanner(spec) => spec,
    };
    Some(Scanner::new(source, name, spec).scan(source, highlight_strings))
}

struct Scanner<'a> {
    name: &'a str,
    spec: &'a LangSpec,
    heredocs: Heredocs<'a>,
    names: Names<'a>,
    fluent: Fluent,
    php: Php,
    scalar: bool,
    block_indent: Option<usize>,
    yaml_parent: usize,
    flow_depth: usize,
    toml_tables: Vec<bool>,
    line_start: bool,
    line_offset: usize,
    continued: bool,
}

impl<'a> Scanner<'a> {
    fn new(source: &str, name: &'a str, spec: &'a LangSpec) -> Self {
        Self {
            name,
            spec,
            heredocs: Heredocs::default(),
            names: Names::default(),
            fluent: Fluent::default(),
            php: Php::new(name, source),
            scalar: false,
            block_indent: None,
            yaml_parent: 0,
            flow_depth: 0,
            toml_tables: Vec::new(),
            line_start: true,
            line_offset: 0,
            continued: false,
        }
    }

    fn scan(mut self, source: &'a str, highlight_strings: bool) -> Vec<HighlightSpan> {
        let mut spans = Spans::default();
        let mut start = 0;
        while start < source.len() {
            let (rest, heredoc_body) = self.heredocs.segment(source, start);
            let previous = source.as_bytes()[..start].last().copied();
            let indent = &source[self.line_offset..start];
            let shell = match self.name {
                "dockerfile" => !self.line_start || self.continued,
                "just" => indent.starts_with([' ', '\t']),
                "make" => indent.starts_with('\t'),
                _ => false,
            };
            let content_start = self.line_start && !rest.starts_with(char::is_whitespace);
            if content_start
                && self
                    .block_indent
                    .is_some_and(|column| indent.len() <= column)
            {
                self.block_indent = None;
            }
            let block_text = content_start && self.block_indent.is_some();
            let (mut len, mut token) =
                self.next_token(&source[..start], rest, shell, heredoc_body, block_text);
            let (word, tail) = rest.split_at(len);
            let word_start = previous.is_some_and(|b| b.is_ascii_whitespace());
            let instruction_start = content_start && !self.continued;
            if self.name == "dockerfile"
                && !word.starts_with(char::is_whitespace)
                && let Some(key) =
                    self.names
                        .docker_pair(word, instruction_start, token, word_start, tail)
            {
                len = key;
                token = Property;
            }
            let (word, tail) = rest.split_at(len);
            let call =
                token == Variable && self.spec.is_call(word, indent, self.names.previous, tail);
            let halted = self.php.halted(word, token, self.names.previous);
            token = self
                .names
                .classify(self.name, word, tail, token, self.line_start, call);
            if self.name == "yaml" && (content_start || token == Property) {
                self.yaml_parent = indent.len();
            }
            self.update_mapping(rest, len, token);
            let end = start + len;
            let text = &rest[..len];
            if highlight_strings && self.name == "dockerfile" && self.names.docker_option(text) {
                spans.docker_option(start, text);
            } else if highlight_strings
                && !block_text
                && (self.name != "fluent" || self.fluent.in_placeable())
                && matches!(token, StringLit | Property)
            {
                let string_language = if self.names.docker_exec {
                    "json"
                } else {
                    self.name
                };
                spans.push_scanned(
                    start,
                    text,
                    token,
                    string_language,
                    shell && !self.names.docker_exec,
                );
            } else if highlight_strings && token == Variable {
                spans.push_variable(start, &rest[..len], self.name);
            } else if !highlight_strings && token == StringLit {
                spans.push_distinct(start, end, token);
            } else {
                spans.push(start, end, token);
            }
            if let Some(offset) = rest[..len].rfind(['\r', '\n']) {
                let newline = start + offset;
                self.continued = self.name == "dockerfile"
                    && source[..newline].trim_end_matches('\r').ends_with('\\');
                self.line_offset = newline + 1;
                self.scalar = false;
            }
            if token == SyntaxToken::Plain && rest.as_bytes()[0].is_ascii_whitespace() {
                self.line_start |= rest[..len].contains(['\r', '\n']);
            } else {
                self.line_start = false;
            }
            if halted {
                spans.push(end, source.len(), Plain);
                break;
            }
            start = end;
        }
        spans.finish(source.len())
    }

    fn update_mapping(&mut self, rest: &str, len: usize, token: SyntaxToken) {
        if matches!(self.name, "toml" | "yaml") && token == Punctuation {
            if self.name == "toml" {
                match &rest[..len] {
                    "{" | "[" => self.toml_tables.push(rest.starts_with('{')),
                    "}" | "]" => {
                        self.toml_tables.pop();
                    }
                    _ => {}
                }
            } else {
                match &rest[..len] {
                    "[" | "{" => self.flow_depth += 1,
                    "]" | "}" => self.flow_depth = self.flow_depth.saturating_sub(1),
                    _ => {}
                }
            }
        }
        self.scalar |= match self.name {
            "yaml" => {
                token == Punctuation
                    && (rest.starts_with(':')
                        || self.flow_depth > 0 && rest.starts_with(['[', '{', ',']))
            }
            "ini" => {
                rest.starts_with(['=', ':']) && token != StringLit
                    || self.line_start
                        && token == Property
                        && rest[len..].starts_with([' ', '\t'])
                        && !rest[len..]
                            .trim_start_matches([' ', '\t'])
                            .starts_with(['=', ':'])
            }
            _ => false,
        };
    }

    fn next_token(
        &mut self,
        prefix: &str,
        rest: &'a str,
        shell: bool,
        heredoc_body: bool,
        block_text: bool,
    ) -> (usize, SyntaxToken) {
        let previous = prefix.as_bytes().last().copied();
        let indent = &prefix[self.line_offset..];
        let intraword = rest.starts_with('\'') && prefix.ends_with(char::is_alphanumeric);
        let literal = LiteralContext {
            previous: self.names.previous,
            previous_kind: self.names.previous_kind,
            line_start: self.line_start,
            column_zero: indent.is_empty(),
            adjacent: previous.is_some_and(|b| !b.is_ascii_whitespace()),
        };
        if self.name == "codeowners"
            && !self.line_start
            && previous.is_some_and(|c| c.is_ascii_whitespace())
            && !rest.starts_with('#')
            && !rest.starts_with(char::is_whitespace)
        {
            (
                rest.find(char::is_whitespace).unwrap_or(rest.len()),
                Attribute,
            )
        } else if heredoc_body {
            (rest.len(), StringLit)
        } else if self.name == "fluent" {
            self.fluent.token(
                self.spec,
                rest,
                self.line_start,
                indent.is_empty(),
                previous,
            )
        } else if block_text {
            (rest.find(['\r', '\n']).unwrap_or(rest.len()), StringLit)
        } else if let Some(token) = self.php.token(rest) {
            token
        } else if let Some(style) = self.spec.heredoc
            && (self.name != "dockerfile" || self.names.docker_heredoc())
            && !(self.name == "ruby" && self.names.ends_operand())
            && let Some(len) = self.heredocs.open(style, rest, prefix.len(), previous)
        {
            (len, StringLit)
        } else if let Some(token) = literal.token(self.spec, self.name, rest) {
            token
        } else if self.name == "scss"
            && prefix.ends_with("url(")
            && !rest.starts_with(['\'', '"', ')', '\r', '\n'])
        {
            (
                rest.find([')', '\r', '\n']).unwrap_or(rest.len()),
                StringLit,
            )
        } else if shell && !rest.starts_with(char::is_whitespace) {
            self.spec.shell_token(self.name, rest, intraword, previous)
        } else if (self.scalar || (self.name == "yaml" && self.line_start))
            && !rest.starts_with(char::is_whitespace)
        {
            let list_item = self.name == "yaml"
                && self.flow_depth == 0
                && rest
                    .strip_prefix('-')
                    .is_some_and(|tail| tail.is_empty() || tail.starts_with(char::is_whitespace));
            if list_item {
                self.yaml_parent = indent.len();
                self.scalar = true;
                (1, Punctuation)
            } else if self.name == "yaml"
                && self.scalar
                && self.flow_depth == 0
                && rest.starts_with(['|', '>'])
            {
                self.block_indent = Some(self.yaml_parent);
                self.scalar = false;
                (1, Punctuation)
            } else {
                self.scalar = false;
                self.spec
                    .scalar_token(self.name, rest, self.line_start, previous, self.flow_depth)
            }
        } else if self.name == "toml"
            && self.toml_tables.last() != Some(&false)
            && self.names.toml_key_position(self.line_start)
            && let Some(len) = toml_key_len(rest)
        {
            (len, Property)
        } else if self.name == "toml" && !self.toml_tables.is_empty() && rest.starts_with('[') {
            (1, Punctuation)
        } else if intraword && matches!(self.name, "ini" | "yaml" | "make" | "just") {
            (1, Plain)
        } else {
            self.spec
                .format_token(self.name, rest, self.line_start, previous)
        }
    }
}

impl LangSpec {
    fn scalar_token(
        &self,
        name: &str,
        text: &str,
        line_start: bool,
        previous: Option<u8>,
        flow_depth: usize,
    ) -> (usize, SyntaxToken) {
        let yaml = name == "yaml";
        let flow = yaml && flow_depth > 0;
        if text.starts_with(['\'', '"', '#'])
            || (!yaml && text.starts_with(';'))
            || (yaml
                && (text.starts_with(['{', '[', '&', '*', '!', '|', '>'])
                    || text == "-"
                    || text
                        .strip_prefix('-')
                        .is_some_and(|s| s.starts_with(char::is_whitespace))
                    || flow && text.starts_with([',', ']', '}'])))
        {
            return self.format_token(name, text, line_start, previous);
        }
        let mut end = text.len();
        let mut key = false;
        for (i, c) in text.char_indices() {
            key = yaml
                && i > 0
                && c == ':'
                && (text[i + 1..].is_empty()
                    || text[i + 1..].starts_with(char::is_whitespace)
                    || flow && text[i + 1..].starts_with([',', '}', ']']));
            if key
                || matches!(c, '\r' | '\n')
                || flow && matches!(c, ',' | ']' | '}')
                || (c == '#' || (!yaml && c == ';')) && text[..i].ends_with(char::is_whitespace)
            {
                end = i;
                break;
            }
        }
        let value = text[..end].trim_end();
        if key {
            return (value.len(), Property);
        }
        if self.contains(self.constants, value) {
            return (value.len(), Constant);
        }
        let numeric = value.parse::<f64>().is_ok()
            || value.strip_prefix("0x").is_some_and(|digits| {
                !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_hexdigit())
            })
            || value.strip_prefix("0o").is_some_and(|digits| {
                !digits.is_empty() && digits.bytes().all(|b| matches!(b, b'0'..=b'7'))
            });
        (value.len(), if numeric { Number } else { StringLit })
    }

    fn format_token(
        &self,
        name: &str,
        text: &str,
        line_start: bool,
        previous: Option<u8>,
    ) -> (usize, SyntaxToken) {
        if matches!(name, "gomod" | "gowork")
            && text.starts_with('v')
            && text.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
        {
            let len = text
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'))
                .count();
            return (len, Number);
        }
        if name == "codeowners"
            && text.starts_with('#')
            && (line_start || previous.is_some_and(|c| c.is_ascii_whitespace()))
        {
            return (text.find(['\r', '\n']).unwrap_or(text.len()), Comment);
        }
        if name == "batch" && line_start {
            let command = text.strip_prefix('@').unwrap_or(text);
            if command.starts_with("::")
                || command
                    .get(..3)
                    .is_some_and(|s| s.eq_ignore_ascii_case("rem"))
                    && command[3..].chars().next().is_none_or(char::is_whitespace)
            {
                return (text.find(['\r', '\n']).unwrap_or(text.len()), Comment);
            }
        }
        if matches!(name, "batch" | "make" | "cmake" | "xcconfig")
            && let Some(len) = variable_len(name, text, false)
        {
            return (len, Variable);
        }
        if line_start && matches!(name, "toml" | "ini") && text.starts_with('[') {
            let close = if name == "toml" && text.starts_with("[[") {
                "]]"
            } else {
                "]"
            };
            if let Some(end) = text.lines().next().and_then(|line| line.find(close)) {
                return (end + close.len(), Type);
            }
        }
        if name == "ini"
            && line_start
            && let Some(len) = ini_key_len(text)
        {
            return (len, Property);
        }
        if matches!(name, "just" | "lean") && text.starts_with(":=") {
            return (2, Operator);
        }
        if name == "cmake"
            && let Some(body) = text.strip_prefix("#[").or_else(|| text.strip_prefix('['))
        {
            let equals = body.bytes().take_while(|&b| b == b'=').count();
            if let Some(body) = body[equals..].strip_prefix('[') {
                let close = format!("]{}]", "=".repeat(equals));
                return (
                    body.find(&close)
                        .map_or(text.len(), |i| text.len() - body.len() + i + close.len()),
                    if text.starts_with('#') {
                        Comment
                    } else {
                        StringLit
                    },
                );
            }
        }
        if name == "yaml"
            && text.starts_with('#')
            && !line_start
            && previous.is_some_and(|b| !b.is_ascii_whitespace())
        {
            return (1, Plain);
        }
        let (len, token) = self.token(name, text, line_start);
        let token = match (name, token) {
            ("openstep", StringLit) if plist_key(&text[len..]) => Property,
            ("xcconfig", Variable) if line_start => Property,
            ("json" | "yaml", StringLit) if text[len..].trim_start().starts_with(':') => Property,
            ("just", Variable)
                if line_start
                    && text[len..].lines().next().is_some_and(|line| {
                        line.split_once(':')
                            .is_some_and(|(_, suffix)| !suffix.starts_with('='))
                    }) =>
            {
                Function
            }
            ("yaml", Variable) if !text[len..].trim_start().starts_with(':') => StringLit,
            ("toml", StringLit)
                if text[len..]
                    .trim_start_matches([' ', '\t'])
                    .starts_with(['=', '.']) =>
            {
                Property
            }
            _ => token,
        };
        (len, token)
    }

    pub(super) fn token(&self, name: &str, text: &str, line_start: bool) -> (usize, SyntaxToken) {
        let bytes = text.as_bytes();
        let first = bytes[0];
        if first.is_ascii_whitespace() {
            return (
                bytes.iter().take_while(|b| b.is_ascii_whitespace()).count(),
                Plain,
            );
        }
        if let Some(prefix) = self.bracket_attr
            && (prefix != "[" || line_start)
            && let Some(rest) = text.strip_prefix(prefix)
        {
            let word = self.identifier(rest);
            let tail = &rest[word.len()..];
            if prefix == "#["
                || (!word.is_empty()
                    && !self.contains(self.constants, word)
                    && tail.starts_with([']', '(', ','])
                    && !rest
                        .lines()
                        .next()
                        .and_then(|line| line.split_once(']'))
                        .is_some_and(|(_, after)| after.trim_start().starts_with([',', '='])))
            {
                let end = prefix.len() + word.len() + usize::from(tail.starts_with(']'));
                return (end, Attribute);
            }
        }
        if matches!(name, "purescript" | "haskell")
            && let Some(token) = haskell_operator(text)
        {
            return token;
        }
        if name == "lean"
            && let Some(token) = lean_symbol(text)
        {
            return token;
        }
        if self.lines.iter().any(|prefix| text.starts_with(prefix)) {
            return (text.find(['\r', '\n']).unwrap_or(text.len()), Comment);
        }
        if let Some(block) = self.block
            && bytes.starts_with(block.open)
            && !(name == "fsharp" && text.starts_with("(*)"))
        {
            return (block.end(text, self, name), Comment);
        }
        if let Some(end) = self.string_end(bytes, name, self.triples) {
            return (end, StringLit);
        }
        for &(prefix, token) in self.prefixes {
            if let Some(rest) = text.strip_prefix(prefix) {
                let word = self.identifier(rest);
                if !word.is_empty() {
                    return (prefix.len() + word.len(), token);
                }
            }
        }
        if text.starts_with("::") {
            return (2, Punctuation);
        }
        if name == "openstep"
            && let Some(width) = plist_atom(text)
        {
            return (width, StringLit);
        }
        if self.latex {
            if first == b'\\' {
                let command = bytes[1..]
                    .iter()
                    .take_while(|b| b.is_ascii_alphabetic() || **b == b'@')
                    .count();
                return (
                    1 + if command > 0 {
                        command
                    } else {
                        text[1..].chars().next().map_or(0, char::len_utf8)
                    },
                    Keyword,
                );
            }
            if first == b'$' {
                return (1, Punctuation);
            }
        }
        if first.is_ascii_digit()
            || (first == b'.' && name != "lean" && bytes.get(1).is_some_and(u8::is_ascii_digit))
        {
            return (number_end(bytes), Number);
        }
        let word = self.identifier(text);
        if !word.is_empty() {
            let tail = &text[word.len()..];
            let suffix = self.calls.as_ref().is_some_and(|calls| calls.suffix)
                && tail.starts_with(['?', '!'])
                && !tail.starts_with("!=")
                && !tail.starts_with("!~");
            let token = if suffix && word != "defined" {
                Variable
            } else {
                self.word_token(name, word, tail, line_start)
            };
            return (word.len() + usize::from(suffix), token);
        }
        let ch = text.chars().next().unwrap();
        let token = match first {
            b'(' | b')' | b'[' | b']' | b'{' | b'}' | b',' | b'.' | b':' | b';' => Punctuation,
            b'+' | b'-' | b'*' | b'/' | b'%' | b'=' | b'!' | b'<' | b'>' | b'&' | b'|' | b'^'
            | b'~' | b'?' => Operator,
            _ => Plain,
        };
        (ch.len_utf8(), token)
    }

    fn word_token(&self, name: &str, word: &str, tail: &str, line_start: bool) -> SyntaxToken {
        if (line_start || self.line_style == LineStyle::Normal)
            && self.contains(self.keywords, word)
        {
            Keyword
        } else if self.contains(self.types, word)
            || matches!(
                name,
                "haskell" | "purescript" | "lean" | "ocaml" | "fsharp" | "wgsl"
            ) && word.starts_with(char::is_uppercase)
        {
            Type
        } else if self.contains(self.constants, word) {
            Constant
        } else if self.latex {
            Plain
        } else if !self.symbol_initials && tail.trim_start().starts_with('(')
            || (line_start
                && self.line_style == LineStyle::Recipes
                && tail.starts_with(':')
                && !tail.starts_with(":="))
        {
            Function
        } else if self.capital_types && word.starts_with(char::is_uppercase) {
            Type
        } else {
            Variable
        }
    }

    pub(super) fn identifier<'a>(&self, text: &'a str) -> &'a str {
        if !text.starts_with(|c: char| {
            c == '_' || c.is_alphabetic() || self.symbol_initials && self.ident_extra.contains(c)
        }) {
            return "";
        }
        let end = text
            .find(|c: char| !(c == '_' || c.is_alphanumeric() || self.ident_extra.contains(c)))
            .unwrap_or(text.len());
        &text[..end]
    }

    pub(super) fn string_end(&self, bytes: &[u8], name: &str, triples: &[u8]) -> Option<usize> {
        if name == "r" && matches!(bytes, [b'r' | b'R', b'"' | b'\'', ..]) {
            let dashes = bytes[2..].iter().take_while(|&&b| b == b'-').count();
            let open = 2 + dashes;
            let close = match bytes.get(open) {
                Some(b'(') => b')',
                Some(b'[') => b']',
                Some(b'{') => b'}',
                _ => return None,
            };
            let mut i = open + 1;
            while i < bytes.len() {
                if bytes[i] == close
                    && bytes[i + 1..].starts_with(&bytes[2..open])
                    && bytes.get(i + 1 + dashes) == Some(&bytes[1])
                {
                    return Some(i + 2 + dashes);
                }
                i += 1;
            }
            return Some(bytes.len());
        }
        if name == "csharp" && bytes.starts_with(b"\"\"\"") {
            let width = bytes.iter().take_while(|&&b| b == b'"').count();
            let mut i = width;
            while i < bytes.len() {
                if bytes[i] == b'"' {
                    let run = bytes[i..].iter().take_while(|&&b| b == b'"').count();
                    i += run;
                    if run >= width {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            return Some(i);
        }
        let start = match (self.quote_style, bytes) {
            (QuoteStyle::Verbatim, [b'$', b'@', b'"', ..] | [b'@', b'$', b'"', ..]) => 2,
            (QuoteStyle::Verbatim, [b'@', b'"', ..])
            | (QuoteStyle::DartRaw, [b'r', b'"' | b'\'', ..]) => 1,
            _ => 0,
        };
        let prefixed = start != 0;
        let quote = bytes[start];
        if !self.quotes.contains(&quote) {
            return None;
        }
        let triple = triples.contains(&quote) && bytes[start..].starts_with(&[quote; 3]);
        let width = if triple { 3 } else { 1 };
        let delimiter = &bytes[start..start + width];
        let doubled = name == "yaml" && quote == b'\''
            || self.quote_style == QuoteStyle::Doubled
            || (prefixed && self.quote_style == QuoteStyle::Verbatim);
        let escaped = !(prefixed
            || matches!(name, "batch" | "ini")
            || matches!(name, "make" | "dockerfile") && quote == b'\''
            || triple && self.raw_triples
            || matches!(name, "toml" | "just" | "yaml") && quote == b'\'');
        let multiline =
            self.multiline || triple || prefixed && self.quote_style == QuoteStyle::Verbatim;
        let mut i = start + width;
        while i < bytes.len() {
            if !multiline && matches!(bytes[i], b'\r' | b'\n') {
                break;
            }
            if bytes[i..].starts_with(delimiter) {
                i += width;
                if !doubled || bytes.get(i) != Some(&quote) {
                    break;
                }
                i += 1;
            } else if escaped && bytes[i] == b'\\' {
                i += 1;
                if name == "sql"
                    && quote == b'\''
                    && bytes.get(i) == Some(&quote)
                    && bytes[i + 1..]
                        .iter()
                        .find(|&&b| !matches!(b, b' ' | b'\t'))
                        .is_none_or(|b| matches!(b, b';' | b',' | b')' | b'\r' | b'\n'))
                {
                    return Some(i + 1);
                }
                if i < bytes.len() && (multiline || !matches!(bytes[i], b'\r' | b'\n')) {
                    i += 1;
                }
            } else {
                i += 1;
            }
        }
        Some(i)
    }
}

fn plist_atom(text: &str) -> Option<usize> {
    let mut width = 0;
    for (index, c) in text.char_indices() {
        if !(c.is_alphanumeric() || "_$./:-".contains(c))
            || c == '/' && (text[index..].starts_with("//") || text[index..].starts_with("/*"))
        {
            break;
        }
        width = index + c.len_utf8();
    }
    (width > 0).then_some(width)
}

fn plist_key(mut tail: &str) -> bool {
    loop {
        tail = tail.trim_start();
        if let Some(comment) = tail.strip_prefix("/*") {
            let Some((_, rest)) = comment.split_once("*/") else {
                return false;
            };
            tail = rest;
        } else if let Some(comment) = tail.strip_prefix("//") {
            let Some(end) = comment.find(['\n', '\r']) else {
                return false;
            };
            tail = &comment[end..];
        } else {
            return tail.starts_with('=');
        }
    }
}

fn lean_symbol(text: &str) -> Option<(usize, SyntaxToken)> {
    if let Some(rest) = text.strip_prefix("@[") {
        let line = rest.lines().next().unwrap_or_default();
        let end = line.find(']').map_or(line.len(), |close| close + 1);
        return Some((2 + end, Attribute));
    }
    if let Some(rest) = text.strip_prefix('«')
        && let Some(end) = rest.lines().next().and_then(|line| line.find('»'))
    {
        return Some(("«»".len() + end, Variable));
    }
    if text.starts_with("::") {
        return Some((2, Operator));
    }
    let symbol = |ch: &char| !(ch.is_ascii() || ch.is_alphabetic() || ch.is_whitespace());
    let ch = text.chars().next().filter(symbol)?;
    let token = match ch {
        '⟨' | '⟩' | '⦃' | '⦄' | '⟦' | '⟧' | '‹' | '›' => Punctuation,
        _ => Operator,
    };
    Some((ch.len_utf8(), token))
}

fn haskell_operator(text: &str) -> Option<(usize, SyntaxToken)> {
    let len = text
        .find(|c: char| {
            if c.is_ascii() {
                !"!#$%&*+./<=>?@\\^|-~:".contains(c)
            } else {
                c.is_alphanumeric() || c.is_whitespace()
            }
        })
        .unwrap_or(text.len());
    if len == 0 {
        return None;
    }
    if text.starts_with("--") && text[..len].bytes().all(|b| b == b'-') {
        Some((text.find(['\r', '\n']).unwrap_or(text.len()), Comment))
    } else {
        Some((len, Operator))
    }
}

fn ini_key_len(text: &str) -> Option<usize> {
    if text.starts_with(char::is_whitespace) || text.starts_with(['#', ';', '[']) {
        return None;
    }
    let mut escaped = false;
    let mut blank = None;
    for (i, c) in text.char_indices() {
        if matches!(c, '\n' | '\r') {
            return Some(blank.unwrap_or(i));
        }
        if !escaped {
            if matches!(c, '=' | ':') {
                let key = text[..i].trim_end();
                return (!key.is_empty()).then_some(key.len());
            }
            if c.is_whitespace() {
                blank.get_or_insert(i);
            }
        }
        escaped = !escaped && c == '\\';
    }
    Some(blank.unwrap_or(text.len()))
}

fn toml_key_len(text: &str) -> Option<usize> {
    let len = text
        .bytes()
        .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        .count();
    (len > 0
        && text[len..]
            .trim_start_matches([' ', '\t'])
            .starts_with(['=', '.']))
    .then_some(len)
}

impl BlockComment {
    fn end(self, text: &str, spec: &LangSpec, language: &str) -> usize {
        let bytes = text.as_bytes();
        let ml = matches!(language, "ocaml" | "fsharp");
        let mut depth = 1usize;
        let mut i = 2;
        while i + 1 < bytes.len() {
            if ml
                && bytes[i] == b'\''
                && let Some((width, _)) = spec.apostrophe(&text[i..], false)
            {
                i += width;
            } else if ml
                && bytes[i] == b'"'
                && let Some(width) = spec.string_end(&bytes[i..], language, spec.triples)
            {
                i += width;
            } else if language == "fsharp" && bytes[i..].starts_with(b"(*)") {
                i += 3;
            } else if bytes[i..].starts_with(self.close) {
                depth -= 1;
                i += 2;
                if depth == 0 {
                    return i;
                }
            } else if self.nested && bytes[i..].starts_with(self.open) {
                depth += 1;
                i += 2;
            } else {
                i += 1;
            }
        }
        bytes.len()
    }
}

fn number_end(bytes: &[u8]) -> usize {
    let radix = match bytes {
        [b'0', b'x' | b'X', ..] => 16,
        [b'0', b'b' | b'B', ..] => 2,
        [b'0', b'o' | b'O', ..] => 8,
        _ => 10,
    };
    let digits = |start: usize, base| {
        bytes[start..]
            .iter()
            .take_while(|&&b| b == b'_' || char::from(b).is_digit(base))
            .count()
    };
    let mut end = if radix == 10 { 0 } else { 2 };
    end += digits(end, radix);
    if radix == 10 {
        if bytes.get(end) == Some(&b'.')
            && (end == 0 || bytes.get(end + 1).is_some_and(u8::is_ascii_digit))
        {
            end += 1;
            end += digits(end, 10);
        }
        if matches!(bytes.get(end), Some(b'e' | b'E')) {
            let start = end + 1 + usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
            if bytes.get(start).is_some_and(u8::is_ascii_digit) {
                end = start + digits(start, 10);
            }
        }
    }
    let suffix = bytes[end..]
        .iter()
        .take_while(|b| b.is_ascii_alphanumeric())
        .count();
    if matches!(
        &bytes[end..end + suffix],
        b"u8"
            | b"u16"
            | b"u32"
            | b"u64"
            | b"i8"
            | b"i16"
            | b"i32"
            | b"i64"
            | b"f32"
            | b"f64"
            | b"l"
            | b"L"
            | b"f"
            | b"F"
            | b"d"
            | b"D"
            | b"u"
            | b"U"
            | b"UL"
            | b"ul"
            | b"m"
            | b"M"
    ) {
        end += suffix;
    }
    end
}
