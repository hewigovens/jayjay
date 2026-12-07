use pulldown_cmark::{Event, Tag, TagEnd};

use super::html::{
    DiffRenderState, MAX_EXPANDABLE_COLLAPSED_BYTES, TopBlock, render_changed_block,
};
use super::hunks::{DiffSegment, TABLE_ROW_CONTEXT, diff_segments};
use crate::MarkdownImages;
use crate::text::escape_html;

struct ParsedTable<'a> {
    head: Vec<Event<'a>>,
    head_key: String,
    col_count: usize,
    rows: Vec<TableRowEvents<'a>>,
}

struct TableRowEvents<'a> {
    events: Vec<Event<'a>>,
    key: String,
    byte_len: usize,
}

pub(super) fn render_table_diff(
    old_block: &TopBlock<'_>,
    new_block: &TopBlock<'_>,
    images: MarkdownImages,
    state: &mut DiffRenderState,
    output: &mut String,
) {
    let old_table = split_table_events(&old_block.events);
    let new_table = split_table_events(&new_block.events);
    let old_keys: Vec<&str> = old_table.rows.iter().map(|row| row.key.as_str()).collect();
    let new_keys: Vec<&str> = new_table.rows.iter().map(|row| row.key.as_str()).collect();

    let segments = diff_segments(&old_keys, &new_keys, TABLE_ROW_CONTEXT);
    let head_changed = old_table.head_key != new_table.head_key;
    let body_unchanged = segments
        .iter()
        .all(|segment| matches!(segment, DiffSegment::Collapsed(_)));
    if !head_changed && body_unchanged {
        render_changed_block(old_block, "md-diff-removed", images, state, output);
        render_changed_block(new_block, "md-diff-added", images, state, output);
        return;
    }

    let col_count = new_table.col_count.max(old_table.col_count);
    output.push_str("<table>");
    if !new_table.head.is_empty() {
        let head_html = render_table_head(&new_table.head, images, state);
        output.push_str("<thead>");
        if head_changed && !old_table.head.is_empty() {
            let old_head_html = render_table_head(&old_table.head, images, state);
            output.push_str(&with_tr_class(&old_head_html, "md-diff-removed"));
            output.push_str(&with_tr_class(&head_html, "md-diff-added"));
        } else {
            output.push_str(&head_html);
        }
        output.push_str("</thead><tbody>");
    } else {
        output.push_str("<tbody>");
    }

    for segment in segments {
        match segment {
            DiffSegment::Context(range) => {
                push_rows(&new_table.rows[range], None, images, state, output);
            }
            DiffSegment::Collapsed(range) => {
                render_collapsed_rows(&new_table.rows[range], col_count, images, state, output);
            }
            DiffSegment::Removed(range) => {
                push_rows(
                    &old_table.rows[range],
                    Some("md-diff-removed"),
                    images,
                    state,
                    output,
                );
            }
            DiffSegment::Added(range) => {
                push_rows(
                    &new_table.rows[range],
                    Some("md-diff-added"),
                    images,
                    state,
                    output,
                );
            }
            DiffSegment::Replace(old_range, new_range) => {
                push_rows(
                    &old_table.rows[old_range],
                    Some("md-diff-removed"),
                    images,
                    state,
                    output,
                );
                push_rows(
                    &new_table.rows[new_range],
                    Some("md-diff-added"),
                    images,
                    state,
                    output,
                );
            }
        }
    }

    output.push_str("</tbody></table>");
}

fn split_table_events<'a>(events: &[Event<'a>]) -> ParsedTable<'a> {
    let mut head = Vec::new();
    let mut rows = Vec::new();
    let mut col_count = 0usize;
    let mut idx = 0usize;

    while idx < events.len() {
        match &events[idx] {
            Event::Start(Tag::TableHead) => {
                let start = idx;
                idx += 1;
                while idx < events.len() {
                    if matches!(events[idx], Event::Start(Tag::TableCell)) {
                        col_count += 1;
                    }
                    let done = matches!(events[idx], Event::End(TagEnd::TableHead));
                    idx += 1;
                    if done {
                        break;
                    }
                }
                head = events[start..idx].to_vec();
            }
            Event::Start(Tag::TableRow) => {
                let start = idx;
                idx += 1;
                while idx < events.len() {
                    let done = matches!(events[idx], Event::End(TagEnd::TableRow));
                    idx += 1;
                    if done {
                        break;
                    }
                }
                let row_events = events[start..idx].to_vec();
                let key = events_key(&row_events);
                let byte_len = key.len();
                rows.push(TableRowEvents {
                    events: row_events,
                    key,
                    byte_len,
                });
            }
            _ => idx += 1,
        }
    }

    let head_key = events_key(&head);
    ParsedTable {
        head,
        head_key,
        col_count: col_count.max(1),
        rows,
    }
}

fn events_key(events: &[Event<'_>]) -> String {
    let mut key = String::new();
    for event in events {
        match event {
            Event::Start(Tag::TableCell) => key.push('\x1f'),
            Event::Start(Tag::Strong) => key.push_str("\x01b"),
            Event::End(TagEnd::Strong) => key.push_str("\x02b"),
            Event::Start(Tag::Emphasis) => key.push_str("\x01i"),
            Event::End(TagEnd::Emphasis) => key.push_str("\x02i"),
            Event::Start(Tag::Strikethrough) => key.push_str("\x01s"),
            Event::End(TagEnd::Strikethrough) => key.push_str("\x02s"),
            Event::Start(Tag::Superscript) => key.push_str("\x01^"),
            Event::End(TagEnd::Superscript) => key.push_str("\x02^"),
            Event::Start(Tag::Subscript) => key.push_str("\x01_"),
            Event::End(TagEnd::Subscript) => key.push_str("\x02_"),
            Event::Code(text) => {
                key.push_str("\x01c");
                key.push_str(text.as_ref());
                key.push_str("\x02c");
            }
            Event::Text(text) | Event::Html(text) | Event::InlineHtml(text) => {
                key.push_str(text.as_ref());
            }
            Event::Start(Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. }) => {
                key.push('\0');
                key.push_str(dest_url.as_ref());
            }
            Event::SoftBreak | Event::HardBreak => key.push('\n'),
            _ => {}
        }
    }
    key
}

fn render_table_head(
    head_events: &[Event<'_>],
    images: MarkdownImages,
    state: &mut DiffRenderState,
) -> String {
    let rendered = state.render_events(head_events.iter().cloned(), head_events.len(), images);
    rendered
        .strip_prefix("<thead>")
        .unwrap_or(&rendered)
        .strip_suffix("</thead><tbody>")
        .unwrap_or(&rendered)
        .to_owned()
}

fn push_rows(
    rows: &[TableRowEvents<'_>],
    class: Option<&str>,
    images: MarkdownImages,
    state: &mut DiffRenderState,
    output: &mut String,
) {
    for row in rows {
        let rendered = state.render_events(row.events.iter().cloned(), row.events.len(), images);
        match class {
            Some(class) => output.push_str(&with_tr_class(&rendered, class)),
            None => output.push_str(&rendered),
        }
    }
}

fn with_tr_class(row_html: &str, class: &str) -> String {
    match row_html.strip_prefix("<tr>") {
        Some(rest) => format!("<tr class=\"{class}\">{rest}"),
        None => row_html.to_owned(),
    }
}

fn render_collapsed_rows(
    rows: &[TableRowEvents<'_>],
    col_count: usize,
    images: MarkdownImages,
    state: &mut DiffRenderState,
    output: &mut String,
) {
    if rows.is_empty() {
        return;
    }
    let summary = jayjay_i18n::diff::unchanged_rows(rows.len() as i64);
    let total_bytes: usize = rows.iter().map(|row| row.byte_len).sum();
    output.push_str(&format!(
        "<tr class=\"md-diff-collapsed-row\"><td colspan=\"{col_count}\">"
    ));
    if total_bytes > MAX_EXPANDABLE_COLLAPSED_BYTES {
        output.push_str("<div class=\"md-diff-collapsed md-diff-collapsed-static\">");
        output.push_str(&escape_html(&summary));
        output.push_str("</div>");
    } else {
        output.push_str("<details class=\"md-diff-collapsed\"><summary>");
        output.push_str(&escape_html(&summary));
        output.push_str("</summary><table class=\"md-diff-nested-table\"><tbody>");
        push_rows(rows, None, images, state, output);
        output.push_str("</tbody></table></details>");
    }
    output.push_str("</td></tr>");
}
