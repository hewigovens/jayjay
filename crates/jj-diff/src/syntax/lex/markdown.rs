use std::collections::{BTreeSet, HashSet};
use std::ops::Range;

use super::spans::Spans;
use crate::syntax::{self, HighlightSpan, SyntaxToken::*};

// Bound re-scanning when successively longer fences contain Markdown examples.
const MAX_MARKDOWN_DEPTH: usize = 8;

struct Fence<'a> {
    marker: Range<usize>,
    info: Range<usize>,
    language: &'a str,
    body: Range<usize>,
    closing: Range<usize>,
}

impl<'a> Fence<'a> {
    fn read(
        line: &'a str,
        start: usize,
        lines: &mut impl Iterator<Item = &'a str>,
    ) -> Option<Self> {
        let trimmed = line.trim_start_matches(' ');
        let indent = line.len() - trimmed.len();
        let marker = *trimmed.as_bytes().first()?;
        if indent > 3 || !matches!(marker, b'`' | b'~') {
            return None;
        }
        let width = trimmed.bytes().take_while(|&b| b == marker).count();
        let info = trimmed[width..].trim();
        if width < 3 || marker == b'`' && info.contains('`') {
            return None;
        }
        let mut end = start + line.len();
        let mut closing = end..end;
        for next in lines {
            let tail = next.trim_start_matches(' ');
            let offset = next.len() - tail.len();
            let run = tail.bytes().take_while(|&b| b == marker).count();
            if offset <= 3 && run >= width && tail[run..].trim().is_empty() {
                closing = end + offset..end + offset + run;
                break;
            }
            end += next.len();
            closing = end..end;
        }
        let info_start = start + indent + trimmed.len() - trimmed[width..].trim_start().len();
        let label = info.split_whitespace().next().unwrap_or("");
        let extension = syntax::language_for_path(&format!("file.{label}"));
        let language = if extension == "plaintext" {
            label
        } else {
            extension
        };
        Some(Self {
            marker: start + indent..start + indent + width,
            info: info_start..info_start + info.len(),
            language,
            body: start + line.len()..end,
            closing,
        })
    }
}

pub fn markdown_fence_languages(source: &str) -> Vec<String> {
    let mut languages = BTreeSet::new();
    let mut pending = vec![(source, 0)];
    while let Some((source, depth)) = pending.pop() {
        let mut lines = source.split_inclusive('\n');
        while let Some(line) = lines.next() {
            let start = source.substr_range(line).unwrap().start;
            if let Some(fence) = Fence::read(line, start, &mut lines) {
                if fence.language == "markdown" && depth < MAX_MARKDOWN_DEPTH {
                    pending.push((&source[fence.body], depth + 1));
                } else if !fence.language.is_empty() {
                    languages.insert(fence.language.to_owned());
                }
            }
        }
    }
    languages.into_iter().collect()
}

pub(crate) fn document_spans(source: &str) -> Vec<HighlightSpan> {
    let mut spans = Vec::new();
    let mut lines = source.split_inclusive('\n');
    while let Some(line) = lines.next() {
        let text = line.trim();
        if text.is_empty() {
            continue;
        }
        let start = source.substr_range(line).unwrap().start;
        if let Some(fence) = Fence::read(line, start, &mut lines) {
            spans.push(HighlightSpan {
                start: fence.marker.start,
                end: fence.closing.end,
                token: StringLit,
            });
        } else {
            let range = source.substr_range(text).unwrap();
            let title = text.trim_start_matches('#');
            let heading = (1..=6).contains(&(text.len() - title.len()))
                && title.starts_with(char::is_whitespace);
            spans.push(HighlightSpan {
                start: range.start,
                end: range.end,
                token: if heading { Section } else { Plain },
            });
        }
    }
    spans
}

pub(super) fn highlight(source: &str) -> Vec<HighlightSpan> {
    document(source, 0)
}

fn document(source: &str, depth: usize) -> Vec<HighlightSpan> {
    let mut lines = source.split_inclusive('\n').peekable();
    let mut spans = Spans::default();
    while let Some(line) = lines.next() {
        let start = source.substr_range(line).unwrap().start;
        if let Some(fence) = Fence::read(line, start, &mut lines) {
            spans.push(fence.marker.start, fence.marker.end, Punctuation);
            spans.push(fence.info.start, fence.info.end, StringLit);
            let body = &source[fence.body.clone()];
            let embedded = match fence.language {
                "markdown" if depth < MAX_MARKDOWN_DEPTH => document(body, depth + 1),
                "" | "markdown" => Vec::new(),
                language => syntax::highlight(body, language),
            };
            for span in embedded {
                spans.push(
                    fence.body.start + span.start,
                    fence.body.start + span.end,
                    span.token,
                );
            }
            spans.push(fence.closing.start, fence.closing.end, Punctuation);
            continue;
        }
        let text = line.trim();
        let pos = start + line.len() - line.trim_start().len();
        if text.is_empty() {
            continue;
        }
        let hashes = text.bytes().take_while(|&b| b == b'#').count();
        if (1..=6).contains(&hashes) && text[hashes..].starts_with(char::is_whitespace) {
            let title = text[hashes..].trim_start();
            spans.push(pos, pos + hashes, Punctuation);
            spans.push(pos + text.len() - title.len(), pos + text.len(), Section);
        } else if lines.peek().is_some_and(|next| {
            let underline = next.trim();
            !underline.is_empty()
                && (underline.bytes().all(|b| b == b'=') || underline.bytes().all(|b| b == b'-'))
        }) {
            spans.push(pos, pos + text.len(), Section);
            let underline = lines.next().unwrap();
            let marker = start + line.len() + underline.len() - underline.trim_start().len();
            spans.push(marker, marker + underline.trim().len(), Punctuation);
        } else {
            inline(text, pos, &mut spans);
        }
    }
    spans.finish(source.len())
}

fn inline(line: &str, mut pos: usize, spans: &mut Spans) {
    let mut missing = HashSet::new();
    let mut last_backticks = None;
    let mut text = line;
    while let Some(next) = text.find(['*', '_', '`', '[', '\\']) {
        pos += next;
        text = &text[next..];
        let mut consumed = 1;
        if let Some(rest) = text.strip_prefix('\\') {
            if rest
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_punctuation)
            {
                consumed += 1;
                spans.push(pos, pos + consumed, Escape);
            }
        } else if let Some(rest) = text.strip_prefix('[') {
            if let Some(end) = rest.find([']', '['])
                && rest[end..].starts_with("](")
                && let Some(url_end) = rest[end + 2..].find([')', '['])
                && rest[end + 2 + url_end..].starts_with(')')
            {
                spans.push(pos + 1, pos + 1 + end, Attribute);
                spans.push(pos + end + 3, pos + end + 3 + url_end, StringLit);
                consumed = end + 4 + url_end;
            }
        } else {
            let byte = text.as_bytes()[0];
            let width = text.bytes().take_while(|&b| b == byte).count();
            consumed = width;
            let delimiter = &text[..width];
            let body = &text[width..];
            let before = &line[..line.len() - text.len()];
            let intraword = |left: &str, right: &str| {
                byte == b'_'
                    && left.ends_with(char::is_alphanumeric)
                    && right.starts_with(char::is_alphanumeric)
            };
            let can_open = if byte == b'`' {
                let ends = last_backticks.get_or_insert_with(|| {
                    let mut ends = Vec::new();
                    for run in line.rsplit(|c| c != '`') {
                        if run.len() > ends.len() {
                            ends.resize(run.len(), line.substr_range(run).unwrap().end);
                        }
                    }
                    ends
                });
                ends[width - 1] > before.len() + width
            } else {
                width <= 2
                    && !body.starts_with(char::is_whitespace)
                    && !intraword(before, body)
                    && !missing.contains(delimiter)
            };
            if can_open {
                let close = body.match_indices(delimiter).find(|&(end, _)| {
                    let inner = &body[..end];
                    byte == b'`'
                        || !inner.ends_with(char::is_whitespace)
                            && !intraword(inner, &body[end + width..])
                });
                if let Some((end, _)) = close {
                    let token = if byte == b'`' {
                        StringLit
                    } else if width == 2 {
                        Keyword
                    } else {
                        Attribute
                    };
                    spans.push(pos + width, pos + width + end, token);
                    consumed = 2 * width + end;
                } else {
                    missing.insert(delimiter);
                }
            }
        }
        pos += consumed;
        text = &text[consumed..];
    }
}
