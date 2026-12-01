use super::fluent::Fluent;
use super::langs::{Lexer, language};
use super::names::Names;
use super::shell::variable_len;
use super::spec::{BlockComment, LangSpec, LineStyle, QuoteStyle};
use super::{markdown, spans::Spans, xml};
use crate::syntax::{HighlightSpan, SyntaxToken};
use SyntaxToken::*;

pub fn supports(name: &str) -> bool {
    language(name).is_some()
}

pub(crate) fn groups_by_indent(name: &str) -> bool {
    match language(name) {
        Some(Lexer::Markdown | Lexer::Xml) => true,
        Some(Lexer::Scanner(spec)) => spec.indent_groups,
        None => false,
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
        Lexer::Markdown => return Some(markdown::highlight(source)),
        Lexer::Xml => return Some(xml::highlight(source, highlight_strings)),
        Lexer::Scanner(spec) => spec,
    };
    let mut spans = Spans::default();
    let mut start = 0;
    let mut line_start = true;
    let mut line_offset = 0;
    let mut continued = false;
    let mut names = Names::default();
    let mut scalar = false;
    let mut fluent = Fluent::default();
    let mut block_indent = None;
    let mut yaml_parent = 0;
    let mut flow_depth = 0usize;
    let mut toml_tables = Vec::new();
    let tagged_php =
        name == "php" && (source.contains("<?") || source.trim_start().starts_with('<'));
    let mut php_body = !tagged_php;
    while start < source.len() {
        let rest = &source[start..];
        let previous = source.as_bytes()[..start].last().copied();
        let indent = &source[line_offset..start];
        let shell = match name {
            "dockerfile" => !line_start || continued,
            "just" => indent.starts_with([' ', '\t']),
            "make" => indent.starts_with('\t'),
            _ => false,
        };
        let intraword = rest.starts_with('\'') && source[..start].ends_with(char::is_alphanumeric);
        let content_start = line_start && !rest.starts_with(char::is_whitespace);
        if content_start && block_indent.is_some_and(|column| indent.len() <= column) {
            block_indent = None;
        }
        let block_text = content_start && block_indent.is_some();
        let (mut len, mut token) = if name == "fluent" {
            fluent.token(spec, rest, line_start, indent.is_empty(), previous)
        } else if block_text {
            (rest.find(['\r', '\n']).unwrap_or(rest.len()), StringLit)
        } else if tagged_php && !php_body {
            if rest.starts_with("<?") {
                php_body = true;
                let width = if rest
                    .get(..5)
                    .is_some_and(|prefix| prefix.eq_ignore_ascii_case("<?php"))
                {
                    5
                } else if rest.starts_with("<?=") {
                    3
                } else {
                    2
                };
                (width, Tag)
            } else {
                (rest.find("<?").unwrap_or(rest.len()), Plain)
            }
        } else if name == "scss"
            && source[..start].ends_with("url(")
            && !rest.starts_with(['\'', '"', ')', '\r', '\n'])
        {
            (
                rest.find([')', '\r', '\n']).unwrap_or(rest.len()),
                StringLit,
            )
        } else if tagged_php && rest.starts_with("?>") {
            php_body = false;
            (2, Tag)
        } else if shell && !rest.starts_with(char::is_whitespace) {
            spec.shell_token(name, rest, intraword, previous)
        } else if (scalar || (name == "yaml" && line_start))
            && !rest.starts_with(char::is_whitespace)
        {
            let list_item = name == "yaml"
                && flow_depth == 0
                && rest
                    .strip_prefix('-')
                    .is_some_and(|tail| tail.is_empty() || tail.starts_with(char::is_whitespace));
            if list_item {
                yaml_parent = indent.len();
                scalar = true;
                (1, Punctuation)
            } else if name == "yaml" && scalar && flow_depth == 0 && rest.starts_with(['|', '>']) {
                block_indent = Some(yaml_parent);
                scalar = false;
                (1, Punctuation)
            } else {
                scalar = false;
                spec.scalar_token(name, rest, line_start, previous, flow_depth)
            }
        } else if name == "toml"
            && toml_tables.last() != Some(&false)
            && names.toml_key_position(line_start)
            && let Some(len) = toml_key_len(rest)
        {
            (len, Property)
        } else if name == "toml" && !toml_tables.is_empty() && rest.starts_with('[') {
            (1, Punctuation)
        } else if intraword && matches!(name, "ini" | "yaml" | "make" | "just") {
            (1, Plain)
        } else {
            spec.format_token(name, rest, line_start, previous)
        };
        let (word, tail) = rest.split_at(len);
        let word_start = previous.is_some_and(|b| b.is_ascii_whitespace());
        let instruction_start = content_start && !continued;
        if name == "dockerfile"
            && !word.starts_with(char::is_whitespace)
            && let Some(key) = names.docker_pair(word, instruction_start, token, word_start, tail)
        {
            len = key;
            token = Property;
        }
        token = names.classify(name, &rest[..len], &rest[len..], token, line_start);
        if name == "yaml" && (content_start || token == Property) {
            yaml_parent = indent.len();
        }
        if tagged_php
            && token == Comment
            && !rest.starts_with("/*")
            && let Some(close) = rest[..len].find("?>")
        {
            len = close;
        }
        if matches!(name, "toml" | "yaml") && token == Punctuation {
            if name == "toml" {
                match &rest[..len] {
                    "{" | "[" => toml_tables.push(rest.starts_with('{')),
                    "}" | "]" => {
                        toml_tables.pop();
                    }
                    _ => {}
                }
            } else {
                match &rest[..len] {
                    "[" | "{" => flow_depth += 1,
                    "]" | "}" => flow_depth = flow_depth.saturating_sub(1),
                    _ => {}
                }
            }
        }
        scalar |= match name {
            "yaml" => {
                token == Punctuation
                    && (rest.starts_with(':')
                        || flow_depth > 0 && rest.starts_with(['[', '{', ',']))
            }
            "ini" => {
                rest.starts_with(['=', ':']) && token != StringLit
                    || line_start
                        && token == Property
                        && rest[len..].starts_with([' ', '\t'])
                        && !rest[len..]
                            .trim_start_matches([' ', '\t'])
                            .starts_with(['=', ':'])
            }
            _ => false,
        };
        let end = start + len;
        let text = &rest[..len];
        if highlight_strings && name == "dockerfile" && names.docker_option(text) {
            spans.docker_option(start, text);
        } else if highlight_strings
            && !block_text
            && (name != "fluent" || fluent.in_placeable())
            && matches!(token, StringLit | Property)
        {
            let string_language = if names.docker_exec { "json" } else { name };
            spans.push_scanned(
                start,
                text,
                token,
                string_language,
                shell && !names.docker_exec,
            );
        } else if highlight_strings && token == Variable {
            spans.push_variable(start, &rest[..len], name);
        } else if !highlight_strings && token == StringLit {
            spans.push_distinct(start, end, token);
        } else {
            spans.push(start, end, token);
        }
        if let Some(offset) = rest[..len].rfind(['\r', '\n']) {
            let newline = start + offset;
            continued =
                name == "dockerfile" && source[..newline].trim_end_matches('\r').ends_with('\\');
            line_offset = newline + 1;
            scalar = false;
        }
        if token == SyntaxToken::Plain && rest.as_bytes()[0].is_ascii_whitespace() {
            line_start |= rest[..len].contains(['\r', '\n']);
        } else {
            line_start = false;
        }
        start = end;
    }
    Some(spans.finish(source.len()))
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
        if matches!(name, "batch" | "make" | "cmake")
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
        if name == "just" && text.starts_with(":=") {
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
        if name == "ruby"
            && text.starts_with('/')
            && previous.is_none_or(|c| {
                b"(=,[!".contains(&c)
                    || c.is_ascii_whitespace() && !text[1..].starts_with(char::is_whitespace)
            })
        {
            let mut escaped = false;
            let mut class = false;
            for (i, c) in text[1..].char_indices() {
                if matches!(c, '\r' | '\n') {
                    break;
                }
                if !escaped {
                    match c {
                        '[' => class = true,
                        ']' => class = false,
                        '/' if !class => return (i + 2, StringLit),
                        _ => {}
                    }
                }
                escaped = c == '\\' && !escaped;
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
        if self.lines.iter().any(|prefix| text.starts_with(prefix)) {
            return (text.find(['\r', '\n']).unwrap_or(text.len()), Comment);
        }
        if self.block != BlockComment::None && text.starts_with("/*") {
            return (block_end(bytes, self.block), Comment);
        }
        if let Some(end) = self.string_end(bytes, name, self.triples) {
            return (end, StringLit);
        }
        if text.starts_with("::") {
            return (2, Punctuation);
        }
        for &(prefix, token) in self.prefixes {
            if let Some(rest) = text.strip_prefix(prefix) {
                let word = self.identifier(rest);
                if !word.is_empty() {
                    return (prefix.len() + word.len(), token);
                }
            }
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
        if first.is_ascii_digit() || (first == b'.' && bytes.get(1).is_some_and(u8::is_ascii_digit))
        {
            return (number_end(bytes), Number);
        }
        let word = self.identifier(text);
        if !word.is_empty() {
            let tail = &text[word.len()..];
            return (word.len(), self.word_token(word, tail, line_start));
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

    fn word_token(&self, word: &str, tail: &str, line_start: bool) -> SyntaxToken {
        if (line_start || self.line_style == LineStyle::Normal)
            && self.contains(self.keywords, word)
        {
            Keyword
        } else if self.contains(self.types, word) {
            Type
        } else if self.contains(self.constants, word) {
            Constant
        } else if self.latex {
            Plain
        } else if tail.trim_start().starts_with('(')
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

    fn identifier<'a>(&self, text: &'a str) -> &'a str {
        if !text.starts_with(|c: char| c == '_' || c.is_alphabetic()) {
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

fn block_end(bytes: &[u8], style: BlockComment) -> usize {
    let mut depth = 1usize;
    let mut i = 2;
    while i + 1 < bytes.len() {
        if bytes[i..].starts_with(b"*/") {
            depth -= 1;
            i += 2;
            if depth == 0 {
                return i;
            }
        } else if style == BlockComment::Nested && bytes[i..].starts_with(b"/*") {
            depth += 1;
            i += 2;
        } else {
            i += 1;
        }
    }
    bytes.len()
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
