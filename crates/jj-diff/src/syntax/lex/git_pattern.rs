use super::spans::Spans;
use crate::syntax::{HighlightSpan, SyntaxToken::*};

pub(super) fn highlight(source: &str, attributes: bool) -> Vec<HighlightSpan> {
    let mut spans = Spans::default();
    let mut offset = 0;
    for line in source.split_inclusive(['\n', '\r']) {
        let text = line.trim_end_matches(['\r', '\n']);
        if text.starts_with('#') {
            spans.push(offset, offset + text.len(), Comment);
        } else {
            let start = if attributes {
                text.len() - text.trim_start_matches([' ', '\t']).len()
            } else {
                0
            };
            let mut i = start;
            let mut quoted = false;
            while i < text.len() {
                let byte = text.as_bytes()[i];
                if attributes && !quoted && matches!(byte, b' ' | b'\t') {
                    break;
                }
                let begin = i;
                let c = text[i..].chars().next().unwrap();
                i += c.len_utf8();
                let kind = match byte {
                    b'\\' => {
                        i += text[i..].chars().next().map_or(0, char::len_utf8);
                        Escape
                    }
                    b'"' if attributes => {
                        quoted = !quoted;
                        StringLit
                    }
                    b'!' if begin == start => Operator,
                    b'*' | b'?' | b'[' | b']' => Operator,
                    _ => StringLit,
                };
                spans.push(offset + begin, offset + i, kind);
            }
            while i < text.len() {
                let tail = text[i..].trim_start_matches([' ', '\t']);
                i = text.len() - tail.len();
                if tail.is_empty() {
                    break;
                }
                let end = i + tail.find([' ', '\t']).unwrap_or(tail.len());
                let field = &text[i..end];
                if field.starts_with(['-', '!']) {
                    spans.push(offset + i, offset + i + 1, Operator);
                    i += 1;
                }
                let name_end = i + text[i..end].find('=').unwrap_or(end - i);
                spans.push(offset + i, offset + name_end, Attribute);
                if name_end < end {
                    spans.push(offset + name_end, offset + name_end + 1, Operator);
                    spans.push(offset + name_end + 1, offset + end, StringLit);
                }
                i = end;
            }
        }
        offset += line.len();
    }
    spans.finish(source.len())
}
