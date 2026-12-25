use std::ops::Range;

use pulldown_cmark::{Event, Tag, TagEnd};

/// Breaks the lines of trailer paragraphs, which Markdown would otherwise run together as wrapped prose.
pub(crate) fn keep_trailer_lines<'a>(
    source: &'a str,
    events: impl Iterator<Item = (Event<'a>, Range<usize>)>,
) -> impl Iterator<Item = Event<'a>> {
    let mut in_trailers = false;
    events.map(move |(event, range)| {
        match event {
            Event::Start(Tag::Paragraph) => in_trailers = is_trailer_block(&source[range]),
            Event::End(TagEnd::Paragraph) => in_trailers = false,
            Event::SoftBreak if in_trailers && !is_continuation(&source[range.end..]) => {
                return Event::HardBreak;
            }
            _ => {}
        }
        event
    })
}

fn is_trailer_block(paragraph: &str) -> bool {
    paragraph
        .lines()
        .all(|line| is_trailer(line) || is_continuation(line))
}

/// `Key: value` as git writes trailers, or the line `git cherry-pick -x` adds among them.
fn is_trailer(line: &str) -> bool {
    line.starts_with("(cherry picked from commit ")
        || line.split_once(": ").is_some_and(|(key, _)| {
            !key.is_empty()
                && key
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}

fn is_continuation(line: &str) -> bool {
    line.starts_with([' ', '\t'])
}
