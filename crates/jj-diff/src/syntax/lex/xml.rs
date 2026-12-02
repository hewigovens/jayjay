use super::spans::Spans;
use crate::syntax::{HighlightSpan, SyntaxToken::*};

pub(super) fn highlight(source: &str, highlight_strings: bool) -> Vec<HighlightSpan> {
    let mut spans = Spans::default();
    let mut in_tag = false;
    let mut next_name = None;
    let mut pos = 0;
    while pos < source.len() {
        let s = &source[pos..];
        let (len, token) = if let Some(body) = s.strip_prefix("<!--") {
            (body.find("-->").map_or(s.len(), |n| 4 + n + 3), Comment)
        } else if let Some(body) = s.strip_prefix("<![CDATA[") {
            (body.find("]]>").map_or(s.len(), |n| 9 + n + 3), StringLit)
        } else if let Some(rest) = s.strip_prefix('<') {
            in_tag = true;
            next_name = Some(if rest.starts_with(['?', '!']) {
                Keyword
            } else {
                Tag
            });
            (
                1 + usize::from(rest.starts_with(['?', '/', '!'])),
                Punctuation,
            )
        } else if in_tag && s.starts_with(['"', '\'']) {
            (
                s[1..]
                    .find(char::from(s.as_bytes()[0]))
                    .map_or(s.len(), |n| n + 2),
                StringLit,
            )
        } else if in_tag && (s.starts_with("/>") || s.starts_with("?>") || s.starts_with('>')) {
            in_tag = false;
            (if s.starts_with('>') { 1 } else { 2 }, Punctuation)
        } else if in_tag && s.starts_with('=') {
            (1, Operator)
        } else if let Some(len) = entity_len(s) {
            (len, Constant)
        } else if s.starts_with('&') {
            (1, Plain)
        } else if in_tag && s.starts_with(name_char) {
            let len = s.find(|c| !name_char(c)).unwrap_or(s.len());
            let token = next_name.take().unwrap_or(Property);
            if token == Keyword {
                next_name = match &s[..len] {
                    "ELEMENT" | "ATTLIST" => Some(Tag),
                    "ENTITY" | "NOTATION" => Some(Constant),
                    "DOCTYPE" => Some(Type),
                    _ => None,
                };
            }
            (len, token)
        } else if !in_tag {
            (s.find(['<', '&']).unwrap_or(s.len()), Plain)
        } else {
            (s.chars().next().unwrap().len_utf8(), Plain)
        };
        if highlight_strings && token == StringLit && s.starts_with(['"', '\'']) {
            let value = &s[..len];
            let mut cursor = 0;
            for (i, _) in value.match_indices('&') {
                if let Some(width) = entity_len(&value[i..]) {
                    spans.push(pos + cursor, pos + i, StringLit);
                    spans.push(pos + i, pos + i + width, Constant);
                    cursor = i + width;
                }
            }
            spans.push(pos + cursor, pos + len, StringLit);
        } else {
            spans.push(pos, pos + len, token);
        }
        pos += len;
    }
    spans.finish(source.len())
}

fn name_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | ':' | '-' | '.')
}

fn entity_len(text: &str) -> Option<usize> {
    let tail = text.strip_prefix('&')?;
    let len = tail.find(|c| c != '#' && !name_char(c))?;
    (len > 0 && tail[len..].starts_with(';')).then_some(len + 2)
}
