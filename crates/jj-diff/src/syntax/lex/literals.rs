use std::iter::Peekable;
use std::str::CharIndices;

use super::shell::escape_len;
use super::spec::LangSpec;
use super::{clojure, elixir};
use crate::syntax::SyntaxToken::{self, *};

pub(super) struct LiteralContext<'a> {
    pub previous: &'a str,
    pub previous_kind: Option<SyntaxToken>,
    pub line_start: bool,
    pub column_zero: bool,
    pub adjacent: bool,
}

impl LiteralContext<'_> {
    fn operand(&self) -> bool {
        self.line_start
            || self.previous_kind == Some(Operator)
            || matches!(
                self.previous,
                "" | "("
                    | "["
                    | "{"
                    | ","
                    | ":"
                    | ";"
                    | "return"
                    | "yield"
                    | "when"
                    | "if"
                    | "elsif"
                    | "unless"
                    | "while"
                    | "until"
                    | "then"
                    | "else"
                    | "and"
                    | "or"
                    | "not"
                    | "case"
                    | "in"
            )
    }

    fn in_word(&self) -> bool {
        self.adjacent
            && self
                .previous
                .ends_with(|c: char| c == '_' || c.is_alphanumeric())
    }

    fn command_argument(&self) -> bool {
        !self.adjacent && matches!(self.previous_kind, Some(Variable | Function))
    }

    pub fn token(&self, spec: &LangSpec, lang: &str, text: &str) -> Option<(usize, SyntaxToken)> {
        if matches!(lang, "ruby" | "php") && text.starts_with(['"', '`']) {
            return Some((interpolated_end(text, lang, text.as_bytes()[0]), StringLit));
        }
        let prefix = match lang {
            "csharp" => usize::from(text.starts_with("$\"")),
            "scala" => usize::from(
                text.starts_with(['s', 'f']) && text[1..].starts_with('"') && !self.in_word(),
            ),
            _ => 0,
        };
        let quotes: &[char] = match lang {
            "hcl" | "kotlin" | "groovy" => &['"'],
            "csharp" | "scala" if prefix > 0 => &['"'],
            "dart" | "scss" => &['"', '\''],
            _ => &[],
        };
        let body = &text[prefix..];
        if body.starts_with(quotes) && !body[1..].starts_with(&body[..1]) {
            let line = &body[..body.find(['\r', '\n']).unwrap_or(body.len())];
            let end = interpolated_end(line, lang, line.as_bytes()[0]);
            return Some((prefix + end, StringLit));
        }
        match lang {
            "objcpp"
                if text.starts_with('\'')
                    && self.previous_kind == Some(Number)
                    && self.adjacent
                    && text.as_bytes().get(1).is_some_and(u8::is_ascii_hexdigit) =>
            {
                Some((1, Number))
            }
            "objcpp" if text.starts_with(['R', 'u', 'U', 'L']) => {
                cpp_raw_string(text).map(|len| (len, StringLit))
            }
            "ocaml" if text.starts_with('{') => {
                let body = &text[1..];
                let width = body
                    .bytes()
                    .take_while(|c| c.is_ascii_lowercase() || *c == b'_')
                    .count();
                body[width..].strip_prefix('|').map(|rest| {
                    (
                        delimited_end(text, rest, &format!("|{}}}", &body[..width])),
                        StringLit,
                    )
                })
            }
            "elixir" if text.starts_with('?') && !self.in_word() => {
                let body = &text[1..];
                let c = body.chars().next()?;
                let width = if c == '\\' {
                    escape_len(lang, b'"', body, false)?
                } else {
                    c.len_utf8()
                };
                (!c.is_whitespace()).then_some((1 + width, StringLit))
            }
            "elixir" => elixir::literal_end(text.as_bytes()).map(|len| (len, StringLit)),
            "objc" | "objcpp" if text.starts_with("@\"") => spec
                .string_end(&text.as_bytes()[1..], lang, &[])
                .map(|len| (len + 1, StringLit)),
            "ocaml" | "fsharp" | "purescript" | "haskell" | "lean" if text.starts_with('\'') => {
                spec.apostrophe(text, matches!(lang, "ocaml" | "fsharp"))
            }
            "clojure" => clojure::reader_token(spec, text),
            "commonlisp" if text.starts_with("#\\") => {
                let body = &text[2..];
                let c = body.chars().next()?;
                Some((2 + spec.identifier(body).len().max(c.len_utf8()), StringLit))
            }
            "commonlisp" if text.starts_with('|') => {
                let mut chars = text[1..].char_indices();
                while let Some((i, c)) = chars.next() {
                    match c {
                        '\\' => {
                            chars.next();
                        }
                        '|' => return Some((i + 2, Variable)),
                        _ => {}
                    }
                }
                Some((text.len(), Variable))
            }
            "kotlin" | "scala" if text.starts_with('`') => {
                let end = delimited_end(text, &text[1..], "`");
                let token = if text[end..].trim_start().starts_with('(') {
                    Function
                } else {
                    Variable
                };
                Some((end, token))
            }
            "ruby" => self.ruby(text),
            "groovy" if text.starts_with("$/") => {
                let mut chars = text[2..].char_indices().peekable();
                while let Some((i, c)) = chars.next() {
                    if c == '/' && chars.next_if(|&(_, c)| c == '$').is_some() {
                        return Some((4 + i, StringLit));
                    }
                    if c == '$' {
                        chars.next_if(|&(_, c)| matches!(c, '$' | '/'));
                    }
                }
                Some((text.len(), StringLit))
            }
            "groovy"
                if self.operand()
                    && text.starts_with('/')
                    && !text.starts_with("//")
                    && !text.starts_with("/*") =>
            {
                Some((slash_end(text, false), StringLit))
            }
            "sql" => self.sql(text, spec),
            "r" => {
                let tail = text.strip_prefix('%')?;
                let end = tail
                    .find(['%', '\r', '\n'])
                    .filter(|&i| tail[i..].starts_with('%'))
                    .map_or(text.len(), |i| i + 2);
                Some((end, Operator))
            }
            "latex" => {
                for (open, close) in [
                    (r"\begin{verbatim}", r"\end{verbatim}"),
                    (r"\begin{verbatim*}", r"\end{verbatim*}"),
                ] {
                    if let Some(body) = text.strip_prefix(open) {
                        return Some((delimited_end(text, body, close), StringLit));
                    }
                }
                let tail = text.strip_prefix(r"\verb")?;
                let tail = tail.strip_prefix('*').unwrap_or(tail);
                let c = tail.chars().next()?;
                if c.is_alphabetic() || c.is_whitespace() {
                    return None;
                }
                Some((
                    delimited_end(text, &tail[c.len_utf8()..], &tail[..c.len_utf8()]),
                    StringLit,
                ))
            }
            _ => None,
        }
    }

    fn sql(&self, text: &str, spec: &LangSpec) -> Option<(usize, SyntaxToken)> {
        if let Some(tail) = text.strip_prefix('$') {
            let tag = LangSpec::BASE.identifier(tail);
            let body = tail[tag.len()..].strip_prefix('$')?;
            return Some((delimited_end(text, body, &text[..tag.len() + 2]), StringLit));
        }
        if text.starts_with('#')
            && (self.line_start || self.previous == ";")
            && !text.starts_with("#>")
            && !text.starts_with("#-")
        {
            return Some((text.find(['\r', '\n']).unwrap_or(text.len()), Comment));
        }
        if text.starts_with('[')
            && ((!self.previous.is_empty() && self.operand())
                || self.previous == "."
                || spec.contains(spec.keywords, self.previous))
        {
            let mut chars = text.char_indices().peekable();
            while let Some((i, c)) = chars.next() {
                if c == ']' && chars.next_if(|&(_, c)| c == ']').is_none() {
                    return Some((i + 1, StringLit));
                }
            }
            return Some((text.len(), StringLit));
        }
        let tail = text.strip_prefix(['q', 'Q'])?.strip_prefix('\'')?;
        let open = tail.chars().next()?;
        if open.is_whitespace() {
            return None;
        }
        let close = format!("{}'", paired_close(open));
        Some((
            delimited_end(text, &tail[open.len_utf8()..], &close),
            StringLit,
        ))
    }

    fn ruby(&self, text: &str) -> Option<(usize, SyntaxToken)> {
        if self.column_zero {
            if text
                .strip_prefix("__END__")
                .is_some_and(|tail| tail.is_empty() || tail.starts_with(['\r', '\n']))
            {
                return Some((text.len(), Plain));
            }
            if marker(text, "=begin") {
                let mut end = 0;
                for line in text.split_inclusive(['\r', '\n']) {
                    end += line.len();
                    if marker(line, "=end") {
                        end -= usize::from(line.ends_with(['\r', '\n']));
                        break;
                    }
                }
                return Some((end, Comment));
            }
        }
        match text.as_bytes() {
            [b'$', b'\'' | b'"' | b'`', ..] => Some((2, Variable)),
            [b'%', ..] if self.operand() || self.command_argument() && !text.starts_with("%=") => {
                Some((percent_end(text)?, StringLit))
            }
            [b'?', ..] if self.operand() || self.command_argument() => {
                let tail = &text[1..];
                let c = tail.chars().next()?;
                let width = if c == '\\' {
                    character_escape(tail)?
                } else {
                    if c.is_whitespace() {
                        return None;
                    }
                    c.len_utf8()
                };
                let after = &tail[width..];
                let boundary = if self.operand() {
                    !after.starts_with(|c: char| c == '_' || c.is_alphanumeric())
                } else {
                    after.is_empty()
                        || after.starts_with(char::is_whitespace)
                        || after.starts_with([',', ')', ']', '}'])
                };
                boundary.then_some((1 + width, StringLit))
            }
            [b'/', ..]
                if self.operand()
                    || self.command_argument()
                        && !text.starts_with("/=")
                        && !text[1..].starts_with(char::is_whitespace)
                        && text.len() > 1 =>
            {
                Some((slash_end(text, true), StringLit))
            }
            _ => None,
        }
    }
}

impl LangSpec {
    pub(super) fn apostrophe(
        &self,
        text: &str,
        type_variables: bool,
    ) -> Option<(usize, SyntaxToken)> {
        let body = &text[1..];
        let first = body.chars().next()?;
        let width = if first == '\\' {
            let escape = body[1..].chars().next()?;
            if escape.is_ascii_alphanumeric() {
                1 + body[1..]
                    .bytes()
                    .take_while(u8::is_ascii_alphanumeric)
                    .count()
            } else {
                1 + escape.len_utf8()
            }
        } else {
            first.len_utf8()
        };
        if body[width..].starts_with('\'') {
            Some((width + 2, StringLit))
        } else if type_variables
            && let word = self.identifier(body)
            && !word.is_empty()
        {
            Some((1 + word.len(), Type))
        } else {
            None
        }
    }
}

fn cpp_raw_string(text: &str) -> Option<usize> {
    let start = ["R\"", "u8R\"", "uR\"", "UR\"", "LR\""]
        .iter()
        .find(|p| text.starts_with(**p))?
        .len();
    let delimiter = &text[start..];
    let width = delimiter
        .bytes()
        .take(17)
        .take_while(|b| b.is_ascii_graphic() && *b != b'(' && !matches!(b, b'\\' | b')'))
        .count();
    if width > 16 || !delimiter[width..].starts_with('(') {
        return None;
    }
    let end = delimited_end(
        text,
        &delimiter[width + 1..],
        &format!("){}\"", &delimiter[..width]),
    );
    Some(end)
}

fn character_escape(text: &str) -> Option<usize> {
    let mut tail = text;
    while let Some(rest) = tail
        .strip_prefix(r"\C-")
        .or_else(|| tail.strip_prefix(r"\M-"))
        .or_else(|| tail.strip_prefix(r"\c"))
    {
        if !rest.starts_with('\\') {
            return Some(text.len() - rest.len() + rest.chars().next()?.len_utf8());
        }
        tail = rest;
    }
    Some(text.len() - tail.len() + escape_len("ruby", b'"', tail, false)?)
}

fn marker(text: &str, name: &str) -> bool {
    text.strip_prefix(name)
        .is_some_and(|s| s.is_empty() || s.starts_with(char::is_whitespace))
}

fn delimited_end(text: &str, body: &str, close: &str) -> usize {
    body.find(close)
        .map_or(text.len(), |i| text.len() - body.len() + i + close.len())
}

fn regex_end(text: &str, end: usize) -> usize {
    end + text[end..]
        .bytes()
        .take_while(|b| b"imxonesu".contains(b))
        .count()
}

fn slash_end(text: &str, ruby: bool) -> usize {
    let body = &text[1..];
    let mut chars = body.char_indices().peekable();
    let mut class = false;
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' if ruby => {
                chars.next();
            }
            '\\' => {
                chars.next_if(|&(_, c)| c == '/');
            }
            '#' if ruby => skip_interpolation(body, i, &mut chars),
            '[' if ruby => class = true,
            ']' if ruby => class = false,
            '/' if !class => return if ruby { regex_end(text, i + 2) } else { i + 2 },
            _ => {}
        }
    }
    text.len()
}

fn percent_end(text: &str) -> Option<usize> {
    let kind = text.as_bytes().get(1)?;
    let typed = b"qQwWiIrsx".contains(kind);
    let opener = 1 + usize::from(typed);
    let open = text[opener..].chars().next()?;
    if !open.is_ascii_punctuation() {
        return None;
    }
    let close = paired_close(open);
    let interpolates = !typed || b"QWIrx".contains(kind);
    let body = &text[opener + 1..];
    let mut chars = body.char_indices().peekable();
    let mut depth = 1usize;
    while let Some((i, c)) = chars.next() {
        if c == close {
            depth -= 1;
            if depth == 0 {
                let end = opener + 2 + i;
                return Some(if *kind == b'r' {
                    regex_end(text, end)
                } else {
                    end
                });
            }
        } else if c == '\\' {
            chars.next();
        } else if interpolates && c == '#' {
            skip_interpolation(body, i, &mut chars);
        } else if c == open {
            depth += 1;
        }
    }
    Some(text.len())
}

fn paired_close(open: char) -> char {
    match open {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        '<' => '>',
        _ => open,
    }
}

fn skip_interpolation(body: &str, i: usize, chars: &mut Peekable<CharIndices<'_>>) {
    let tail = &body[i + 1..];
    if tail.starts_with('{') {
        let end = i + 1 + interpolated_end(tail, "ruby", b'}');
        while chars.next_if(|&(i, _)| i < end).is_some() {}
    }
}

fn interpolated_end(text: &str, lang: &str, mut delimiter: u8) -> usize {
    let bytes = text.as_bytes();
    let mut frames = Vec::new();
    let mut i = 1;
    while i < bytes.len() {
        let c = bytes[i];
        let tail = &bytes[i..];
        if delimiter != b'}' && c == b'\\' {
            i += 2;
            continue;
        }
        if c == delimiter {
            let Some(parent) = frames.pop() else {
                return i + 1;
            };
            delimiter = parent;
        } else if delimiter == b'}' {
            if matches!(c, b'{' | b'\'' | b'"' | b'`') {
                frames.push(delimiter);
                delimiter = if c == b'{' { b'}' } else { c };
            } else if c == b'#' && matches!(lang, "ruby" | "php" | "hcl")
                || lang == "php" && tail.starts_with(b"//")
            {
                i += tail
                    .iter()
                    .position(|c| matches!(c, b'\r' | b'\n'))
                    .unwrap_or(tail.len());
                continue;
            } else if lang == "php" && tail.starts_with(b"/*") {
                let body = &text[i + 2..];
                i += body.find("*/").map_or(tail.len(), |n| n + 4);
                continue;
            }
        } else if delimiter != b'\'' || matches!(lang, "dart" | "scss") {
            let opener = match lang {
                "ruby" | "scss" => 2 * usize::from(tail.starts_with(b"#{")),
                "php" => 2 * usize::from(tail.starts_with(b"{$") || tail.starts_with(b"${")),
                "csharp" if tail.starts_with(b"{{") => {
                    i += 1;
                    0
                }
                "csharp" => usize::from(c == b'{'),
                _ => 2 * usize::from(tail.starts_with(b"${")),
            };
            if opener > 0 {
                frames.push(delimiter);
                delimiter = b'}';
                i += opener - 1;
            }
        }
        i += 1;
    }
    bytes.len()
}
