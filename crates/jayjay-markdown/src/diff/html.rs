use std::collections::HashMap;

use pulldown_cmark::{Event, Parser, Tag};

use super::html_table::render_table_diff;
use super::hunks::{BLOCK_CONTEXT, DiffSegment, diff_segments};
use crate::MarkdownImages;
use crate::html::render_markdown_events_html_with_state;
use crate::render::{DOCUMENT_PREFIX, DOCUMENT_SUFFIX, markdown_options};
use crate::text::escape_html;

/// Skip embedding expandable bodies once collapsed source exceeds this byte budget so huge files stay responsive.
pub(super) const MAX_EXPANDABLE_COLLAPSED_BYTES: usize = 64 * 1024;

#[derive(Default)]
pub(super) struct DiffRenderState {
    diagram_offset: usize,
    heading_ids: HashMap<String, usize>,
}

impl DiffRenderState {
    pub(super) fn render_events<'a>(
        &mut self,
        events: impl IntoIterator<Item = Event<'a>>,
        event_count: usize,
        images: MarkdownImages,
    ) -> String {
        let offset = self.diagram_offset;
        self.diagram_offset += event_count.max(1);
        render_markdown_events_html_with_state(events, images, offset, &mut self.heading_ids)
    }
}

pub(super) struct TopBlock<'a> {
    pub(super) events: Vec<Event<'a>>,
    key: String,
    source_len: usize,
    is_table: bool,
}

pub fn render_markdown_diff_html(old: &str, new: &str) -> String {
    let body = render_markdown_diff_fragment(old, new, MarkdownImages::Local);
    if body.is_empty() {
        return String::new();
    }
    let mut document = String::from(DOCUMENT_PREFIX);
    document.push_str(&body);
    document.push_str(DOCUMENT_SUFFIX);
    document
}

/// The diff-scoped rendered body alone, for a host page that styles it itself.
pub fn render_markdown_diff_fragment(old: &str, new: &str, images: MarkdownImages) -> String {
    if old.trim().is_empty() && new.trim().is_empty() {
        return String::new();
    }
    let old_blocks = parse_top_blocks(old);
    let new_blocks = parse_top_blocks(new);
    let old_keys: Vec<&str> = old_blocks.iter().map(|block| block.key.as_str()).collect();
    let new_keys: Vec<&str> = new_blocks.iter().map(|block| block.key.as_str()).collect();

    let mut output = String::new();
    let mut state = DiffRenderState::default();

    for segment in diff_segments(&old_keys, &new_keys, BLOCK_CONTEXT) {
        match segment {
            DiffSegment::Context(range) => {
                for block in &new_blocks[range] {
                    output.push_str(&render_block(block, images, &mut state));
                }
            }
            DiffSegment::Collapsed(range) => {
                render_collapsed_blocks(&new_blocks[range], images, &mut state, &mut output);
            }
            DiffSegment::Removed(range) => {
                render_changed_blocks(
                    &old_blocks[range],
                    "md-diff-removed",
                    images,
                    &mut state,
                    &mut output,
                );
            }
            DiffSegment::Added(range) => {
                render_changed_blocks(
                    &new_blocks[range],
                    "md-diff-added",
                    images,
                    &mut state,
                    &mut output,
                );
            }
            DiffSegment::Replace(old_range, new_range) => {
                if old_range.len() == 1
                    && new_range.len() == 1
                    && old_blocks[old_range.start].is_table
                    && new_blocks[new_range.start].is_table
                {
                    render_table_diff(
                        &old_blocks[old_range.start],
                        &new_blocks[new_range.start],
                        images,
                        &mut state,
                        &mut output,
                    );
                } else {
                    render_changed_blocks(
                        &old_blocks[old_range],
                        "md-diff-removed",
                        images,
                        &mut state,
                        &mut output,
                    );
                    render_changed_blocks(
                        &new_blocks[new_range],
                        "md-diff-added",
                        images,
                        &mut state,
                        &mut output,
                    );
                }
            }
        }
    }

    output
}

fn parse_top_blocks(markdown: &str) -> Vec<TopBlock<'_>> {
    let mut raw_blocks: Vec<(Vec<Event<'_>>, usize, usize)> = Vec::new();
    let mut current: Vec<Event<'_>> = Vec::new();
    let mut depth = 0usize;
    let mut start_byte = 0usize;
    let mut end_byte = 0usize;

    for (event, range) in Parser::new_ext(markdown, markdown_options()).into_offset_iter() {
        if depth == 0 && current.is_empty() {
            start_byte = range.start;
        }
        end_byte = range.end;
        match &event {
            Event::Start(_) => depth += 1,
            Event::End(_) => depth = depth.saturating_sub(1),
            _ => {}
        }
        current.push(event);
        if depth == 0 {
            raw_blocks.push((std::mem::take(&mut current), start_byte, end_byte));
        }
    }
    if !current.is_empty() {
        raw_blocks.push((current, start_byte, end_byte));
    }

    // Merge raw HTML blocks that leave a container tag (`<div>`, `<details>`) open across blank lines so they diff as one balanced unit.
    let mut blocks = Vec::with_capacity(raw_blocks.len());
    let mut open_html_depth = 0isize;
    let mut merged: Option<(Vec<Event<'_>>, usize, usize)> = None;

    for (events, start, end) in raw_blocks {
        let delta = raw_html_container_delta(&events);
        if let Some((merged_events, _, merged_end)) = &mut merged {
            merged_events.extend(events);
            *merged_end = end;
            open_html_depth = (open_html_depth + delta).max(0);
            if open_html_depth == 0 {
                let (events, start, end) = merged.take().unwrap();
                blocks.push(finish_block(events, markdown.get(start..end).unwrap_or("")));
            }
        } else if delta > 0 {
            merged = Some((events, start, end));
            open_html_depth = delta;
        } else {
            blocks.push(finish_block(events, markdown.get(start..end).unwrap_or("")));
        }
    }
    if let Some((events, start, end)) = merged {
        blocks.push(finish_block(events, markdown.get(start..end).unwrap_or("")));
    }
    blocks
}

fn finish_block<'a>(events: Vec<Event<'a>>, source: &str) -> TopBlock<'a> {
    let is_table = matches!(events.first(), Some(Event::Start(Tag::Table(_))));
    let key = block_diff_key(source, &events);
    TopBlock {
        events,
        key,
        source_len: source.len(),
        is_table,
    }
}

/// Include resolved link/image URLs so edits to reference definitions at the bottom of a file mark referencing blocks changed.
fn block_diff_key(source: &str, events: &[Event<'_>]) -> String {
    let mut key = source.trim().to_owned();
    for event in events {
        if let Event::Start(
            Tag::Link {
                dest_url, title, ..
            }
            | Tag::Image {
                dest_url, title, ..
            },
        ) = event
        {
            key.push('\0');
            key.push_str(dest_url.as_ref());
            if !title.is_empty() {
                key.push('\0');
                key.push_str(title.as_ref());
            }
        }
    }
    key
}

fn render_block(
    block: &TopBlock<'_>,
    images: MarkdownImages,
    state: &mut DiffRenderState,
) -> String {
    state.render_events(block.events.iter().cloned(), block.events.len(), images)
}

fn render_changed_blocks(
    blocks: &[TopBlock<'_>],
    class: &str,
    images: MarkdownImages,
    state: &mut DiffRenderState,
    output: &mut String,
) {
    for block in blocks {
        render_changed_block(block, class, images, state, output);
    }
}

pub(super) fn render_changed_block(
    block: &TopBlock<'_>,
    class: &str,
    images: MarkdownImages,
    state: &mut DiffRenderState,
    output: &mut String,
) {
    let html = render_block(block, images, state);
    if html.trim().is_empty() {
        return;
    }
    let unclosed_divs = html_div_depth(&html);
    output.push_str("<div class=\"md-diff-block ");
    output.push_str(class);
    output.push_str("\">");
    output.push_str(&html);
    for _ in 0..unclosed_divs {
        output.push_str("</div>");
    }
    output.push_str("</div>");
}

fn render_collapsed_blocks(
    blocks: &[TopBlock<'_>],
    images: MarkdownImages,
    state: &mut DiffRenderState,
    output: &mut String,
) {
    if blocks.is_empty() {
        return;
    }
    let summary = jayjay_i18n::diff::unchanged_sections(blocks.len() as i64);
    let total_bytes: usize = blocks.iter().map(|block| block.source_len).sum();
    if total_bytes > MAX_EXPANDABLE_COLLAPSED_BYTES {
        output.push_str("<div class=\"md-diff-collapsed md-diff-collapsed-static\">");
        output.push_str(&escape_html(&summary));
        output.push_str("</div>");
        return;
    }
    output.push_str("<details class=\"md-diff-collapsed\"><summary>");
    output.push_str(&escape_html(&summary));
    output.push_str("</summary><div class=\"md-diff-collapsed-body\">");
    for block in blocks {
        output.push_str(&render_block(block, images, state));
    }
    output.push_str("</div></details>");
}

fn raw_html_container_delta(events: &[Event<'_>]) -> isize {
    let mut delta = 0isize;
    for event in events {
        if let Event::Html(html) | Event::InlineHtml(html) = event {
            for_each_html_tag(html.as_ref(), |name, closing| {
                if name.eq_ignore_ascii_case("div") || name.eq_ignore_ascii_case("details") {
                    delta += if closing { -1 } else { 1 };
                }
            });
        }
    }
    delta
}

fn html_div_depth(html: &str) -> usize {
    let mut depth = 0usize;
    for_each_html_tag(html, |name, closing| {
        if name.eq_ignore_ascii_case("div") {
            if closing {
                depth = depth.saturating_sub(1);
            } else {
                depth += 1;
            }
        }
    });
    depth
}

fn for_each_html_tag(html: &str, mut visit: impl FnMut(&str, bool)) {
    let bytes = html.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        let Some(rel_end) = html[i + 1..].find('>') else {
            break;
        };
        let tag = html[i + 1..i + 1 + rel_end].trim();
        i += rel_end + 2;
        if tag.starts_with('!') || tag.starts_with('?') || tag.ends_with('/') {
            continue;
        }
        let (closing, rest) = match tag.strip_prefix('/') {
            Some(rest) => (true, rest.trim_start()),
            None => (false, tag),
        };
        let name_end = rest
            .find(|ch: char| ch.is_ascii_whitespace() || ch == '/')
            .unwrap_or(rest.len());
        visit(&rest[..name_end], closing);
    }
}
