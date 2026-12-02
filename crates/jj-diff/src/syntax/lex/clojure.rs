use super::spec::LangSpec;
use crate::syntax::SyntaxToken::{self, *};

pub(super) fn reader_token(spec: &LangSpec, text: &str) -> Option<(usize, SyntaxToken)> {
    if let Some(body) = text.strip_prefix('\\') {
        return Some((1 + character_len(body), StringLit));
    }
    if text.starts_with("#\"") {
        return spec
            .string_end(&text.as_bytes()[1..], "clojure", &[])
            .map(|len| (len + 1, StringLit));
    }
    text.strip_prefix("#_")
        .map(|body| (2 + discard_len(spec, body), Comment))
}

fn character_len(body: &str) -> usize {
    body.bytes()
        .take_while(u8::is_ascii_alphanumeric)
        .count()
        .max(body.chars().next().map_or(0, char::len_utf8))
}

fn discard_len(spec: &LangSpec, body: &str) -> usize {
    let mut pending = 1usize;
    let mut depth = 0usize;
    let mut i = 0;
    while i < body.len() && pending > 0 {
        let rest = &body[i..];
        let c = rest.chars().next().unwrap();
        match c {
            ',' => {
                i += 1;
                continue;
            }
            c if c.is_whitespace() => {
                i += c.len_utf8();
                continue;
            }
            ';' => {
                i += rest.find(['\n', '\r']).unwrap_or(rest.len());
                continue;
            }
            '#' if rest.starts_with("#_") => {
                pending += usize::from(depth == 0);
                i += 2;
                continue;
            }
            '^' => {
                pending += usize::from(depth == 0);
                i += 1;
                continue;
            }
            '\'' | '@' | '~' | '`' => {
                i += 1;
                continue;
            }
            '#' if !rest.starts_with("#\"") => {
                i += 1;
                if rest.starts_with("#'") {
                    i += 1;
                } else {
                    i += rest[1..].find(reader_boundary).unwrap_or(rest.len() - 1);
                    if rest.starts_with("##") && depth == 0 {
                        pending -= 1;
                    }
                }
                continue;
            }
            '(' | '[' | '{' => {
                depth += 1;
                i += 1;
                continue;
            }
            ')' | ']' | '}' => {
                depth = depth.saturating_sub(1);
                i += 1;
            }
            '\\' => i += 1 + character_len(&rest[1..]),
            '"' | '#' => {
                let prefix = usize::from(c == '#');
                i += prefix
                    + spec
                        .string_end(&rest.as_bytes()[prefix..], "clojure", &[])
                        .unwrap();
            }
            _ => {
                i += rest
                    .find(reader_boundary)
                    .unwrap_or(rest.len())
                    .max(c.len_utf8())
            }
        }
        if depth == 0 {
            pending -= 1;
        }
    }
    i
}

fn reader_boundary(c: char) -> bool {
    c.is_whitespace() || ",;()[]{}\"\\@^~`".contains(c)
}
