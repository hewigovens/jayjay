use super::spans::Spans;
use super::spec::LangSpec;
use crate::syntax::SyntaxToken::{self, *};

const MAX_REFERENCE: usize = 512;

pub(super) fn variable_len(name: &str, text: &str, shell: bool) -> Option<usize> {
    if name == "batch" {
        let rest = text.strip_prefix('%')?;
        return match rest.as_bytes() {
            [b'%', letter, ..] if letter.is_ascii_alphabetic() => Some(3),
            [b'0'..=b'9' | b'*', ..] => Some(2),
            [b'~', modifiers @ ..] => {
                let n = modifiers
                    .iter()
                    .take_while(|b| b"fdpnxsatz".contains(&b.to_ascii_lowercase()))
                    .count();
                modifiers.get(n)?.is_ascii_digit().then_some(n + 3)
            }
            _ => {
                let end = rest.find(|c: char| c.is_whitespace() || matches!(c, '%' | '$'))?;
                (end > 0 && rest[end..].starts_with('%')).then_some(end + 2)
            }
        };
    }
    if shell
        && name == "just"
        && let Some(rest) = text.strip_prefix("{{")
    {
        return rest
            .split(['\r', '\n'])
            .next()?
            .find("}}")
            .map(|end| end + 4);
    }
    let (open, close) = if text.starts_with("$(") && name != "cmake" {
        ('(', ')')
    } else if text.starts_with("${") {
        ('{', '}')
    } else if shell {
        let rest = text.strip_prefix('$')?;
        let width = rest
            .find(|c: char| !c.is_alphanumeric() && c != '_')
            .unwrap_or(rest.len());
        return (width > 0).then_some(width + 1);
    } else {
        return None;
    };
    let mut depth = 1;
    for (offset, c) in text[2..].char_indices().take(MAX_REFERENCE) {
        if matches!(c, '\r' | '\n') {
            break;
        }
        if c == open {
            depth += 1;
        }
        if c == close {
            depth -= 1;
            if depth == 0 {
                return Some(offset + 3);
            }
        }
    }
    None
}

impl LangSpec {
    pub(super) fn shell_token(
        &self,
        name: &str,
        text: &str,
        intraword: bool,
        previous: Option<u8>,
    ) -> (usize, SyntaxToken) {
        if text.starts_with('#') && previous.is_none_or(|b| b.is_ascii_whitespace()) {
            return (text.find(['\r', '\n']).unwrap_or(text.len()), Comment);
        }
        if let Some(len) = variable_len(name, text, true) {
            return (len, Variable);
        }
        if !intraword && let Some(end) = self.string_end(text.as_bytes(), name, &[]) {
            return (end, StringLit);
        }
        let end = text
            .char_indices()
            .skip(1)
            .find(|&(i, c)| {
                c.is_whitespace()
                    || c == '$'
                    || (name == "just" && text[i..].starts_with("{{"))
                    || (c.is_ascii()
                        && self.quotes.contains(&(c as u8))
                        && !(c == '\'' && text[..i].ends_with(char::is_alphanumeric)))
            })
            .map_or(text.len(), |(i, _)| i);
        let token = match &text[..end] {
            "&&" | "||" | "|" | ">" | ">>" | "<" | ";" | "\\" => Operator,
            _ => Plain,
        };
        (end, token)
    }
}

impl Spans {
    pub(super) fn push_variable(&mut self, start: usize, text: &str, name: &str) {
        if name == "make" && (text.starts_with("$(") || text.starts_with("${")) && text.len() > 3 {
            let key = &text[2..text.len() - 1];
            if key
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '-'))
            {
                self.push(start, start + 2, Punctuation);
                self.push(start + 2, start + text.len() - 1, Constant);
                self.push(start + text.len() - 1, start + text.len(), Punctuation);
                return;
            }
        }
        self.push(start, start + text.len(), Variable);
    }

    pub(super) fn push_scanned(
        &mut self,
        start: usize,
        text: &str,
        token: SyntaxToken,
        name: &str,
        shell: bool,
    ) {
        let quote = text.as_bytes()[0];
        let quoted = matches!(quote, b'"' | b'\'' | b'`');
        let interpolate = quoted
            && token == StringLit
            && (matches!(name, "batch" | "make" | "cmake" | "xcconfig")
                || shell && (name == "just" || quote != b'\''));
        let graphql_block = name == "graphql" && text.starts_with("\"\"\"");
        let escaped = quoted
            && match name {
                "sql" | "batch" | "ini" => false,
                "yaml" | "toml" | "just" => quote == b'"',
                "make" | "dockerfile" => shell && quote == b'"',
                "scala" | "kotlin" | "csharp" => !text.starts_with("\"\"\""),
                _ => true,
            };
        if !interpolate && !escaped {
            self.push(start, start + text.len(), token);
            return;
        }
        let mut cursor = 0;
        let mut search = 1;
        while let Some(offset) = text[search..].find(['\\', '$', '{', '%']) {
            let pos = search + offset;
            let tail = &text[pos..];
            let piece = if graphql_block {
                tail.starts_with(r#"\""""#).then_some((4, Escape))
            } else if name == "hcl" && (tail.starts_with("$${") || tail.starts_with("%%{")) {
                Some((3, Escape))
            } else if escaped && tail.starts_with('\\') {
                escape_len(name, quote, tail, shell).map(|len| (len, Escape))
            } else if interpolate {
                variable_len(name, tail, shell).map(|len| (len, Variable))
            } else {
                None
            };
            if let Some((len, inner)) = piece {
                self.push(start + cursor, start + pos, token);
                if inner == Variable {
                    self.push_variable(start + pos, &tail[..len], name);
                } else {
                    self.push_distinct(start + pos, start + pos + len, inner);
                }
                cursor = pos + len;
                search = cursor;
            } else {
                search = pos + 1;
            }
        }
        self.push(start + cursor, start + text.len(), token);
    }
}

pub(super) fn escape_len(name: &str, quote: u8, text: &str, shell: bool) -> Option<usize> {
    let c = text[1..].chars().next()?;
    if shell && !matches!(c, '"' | '\\' | '$' | '`' | '\n')
        || quote == b'\'' && matches!(name, "ruby" | "php") && !matches!(c, '\'' | '\\')
    {
        return None;
    }
    let tail = &text[1 + c.len_utf8()..];
    let valid = match name {
        "json" | "graphql" => r#""\/bfnrtu"#.contains(c),
        "fluent" => matches!(c, '"' | '\\' | 'u' | 'U'),
        "toml" => "\"\\btenfruxU\r\n".contains(c),
        "hcl" => "\"\\nrtuU".contains(c),
        _ => true,
    };
    if !valid {
        return None;
    }
    if name == "scss" && c.is_ascii_hexdigit() {
        let digits = text[1..]
            .bytes()
            .take(6)
            .take_while(u8::is_ascii_hexdigit)
            .count();
        let end = 1 + digits;
        return Some(end + usize::from(text[end..].starts_with([' ', '\t', '\n'])));
    }
    let digits = match c {
        'u' | 'U' | 'x'
            if matches!(name, "dart" | "graphql" | "just" | "php" | "r" | "ruby")
                && tail.starts_with('{') =>
        {
            let n = tail[1..].bytes().take_while(u8::is_ascii_hexdigit).count();
            if n > 0 && tail[1 + n..].starts_with('}') {
                n + 2
            } else {
                0
            }
        }
        'u' | 'U' | 'x' => {
            let max = match c {
                'u' => 4,
                'U' if name == "fluent" => 6,
                'U' => 8,
                _ if name == "csharp" => 4,
                _ => 2,
            };
            tail.bytes()
                .take(max)
                .take_while(u8::is_ascii_hexdigit)
                .count()
        }
        '0'..='7' if matches!(name, "groovy" | "php" | "proto" | "r" | "ruby") => tail
            .bytes()
            .take(2)
            .take_while(|b| matches!(b, b'0'..=b'7'))
            .count(),
        '\r' if tail.starts_with('\n') => 1,
        _ => 0,
    };
    Some(1 + c.len_utf8() + digits)
}
