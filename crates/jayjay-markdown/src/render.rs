use pulldown_cmark::{Options, Parser};

use crate::{MarkdownImages, html, trailers};

pub(crate) const DOCUMENT_PREFIX: &str = r#"<!DOCTYPE html>
<html>
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<style>
:root {
    color-scheme: light dark;
    font: 14px -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
    line-height: 1.48;
}
html, body {
    margin: 0;
    min-height: 100%;
    background: transparent;
    color: CanvasText;
}
main {
    box-sizing: border-box;
    max-width: 980px;
    padding: 18px 22px 28px;
}
h1, h2, h3, h4, h5, h6 {
    margin: 1.3em 0 0.55em;
    line-height: 1.2;
    font-weight: 650;
}
h1:first-child, h2:first-child, h3:first-child {
    margin-top: 0;
}
h1 { font-size: 1.7em; border-bottom: 1px solid rgba(128, 128, 128, 0.28); padding-bottom: 0.25em; }
h2 { font-size: 1.35em; border-bottom: 1px solid rgba(128, 128, 128, 0.2); padding-bottom: 0.2em; }
h3 { font-size: 1.14em; }
p, ul, ol, blockquote, pre, table { margin: 0 0 1em; }
ul, ol { padding-left: 1.55em; }
li + li { margin-top: 0.25em; }
a { color: LinkText; text-decoration-thickness: 0.08em; text-underline-offset: 0.12em; }
del { color: color-mix(in srgb, CanvasText 62%, transparent); }
ul.contains-task-list { padding-left: 0; }
li.task-list-item { list-style: none; }
li.task-list-item input {
    margin: 0 0.45em 0 0;
    vertical-align: -0.08em;
}
img {
    display: block;
    box-sizing: border-box;
    max-width: 100%;
    height: auto;
    margin: 0.65em 0;
    border-radius: 4px;
}
.image-align-center {
    text-align: center;
}
.image-align-center img {
    margin-left: auto;
    margin-right: auto;
}
code, pre {
    font-family: ui-monospace, "SF Mono", Menlo, Monaco, Consolas, monospace;
    font-size: 0.92em;
}
code {
    padding: 0.12em 0.32em;
    border-radius: 4px;
    background: rgba(128, 128, 128, 0.14);
    overflow-wrap: anywhere;
}
pre {
    overflow-x: auto;
    padding: 12px;
    border-radius: 6px;
    background: rgba(128, 128, 128, 0.12);
}
pre code {
    padding: 0;
    border-radius: 0;
    background: transparent;
    font-size: 1em;
    overflow-wrap: normal;
}
.mermaid-diagram { position: relative; margin: 0 0 1em; overflow-x: auto; }
.mermaid-diagram svg { display: block; max-width: 100%; height: auto; }
.mermaid-diagram::after {
    content: "Pinch to zoom";
    position: absolute;
    top: 6px;
    right: 6px;
    padding: 2px 8px;
    border: 1px solid rgba(128, 128, 128, 0.35);
    border-radius: 999px;
    background: Canvas;
    color: GrayText;
    font: 11px -apple-system, BlinkMacSystemFont, sans-serif;
    opacity: 0;
    pointer-events: none;
    transition: opacity 0.15s;
}
.mermaid-diagram:hover::after { opacity: 1; }
blockquote {
    padding-left: 1em;
    border-left: 3px solid rgba(128, 128, 128, 0.35);
    color: color-mix(in srgb, CanvasText 72%, transparent);
}
table {
    display: block;
    width: 100%;
    overflow-x: auto;
    border-collapse: collapse;
    border-spacing: 0;
}
th, td {
    padding: 6px 9px;
    border: 1px solid rgba(128, 128, 128, 0.28);
    vertical-align: top;
}
th {
    font-weight: 650;
    background: rgba(128, 128, 128, 0.1);
}
hr {
    border: 0;
    border-top: 1px solid rgba(128, 128, 128, 0.28);
    margin: 1.4em 0;
}
.md-diff-block {
    padding: 4px 10px 4px 12px;
    border-radius: 4px;
    margin: 0 0 0.85em;
}
.md-diff-block > :first-child { margin-top: 0; }
.md-diff-block > :last-child { margin-bottom: 0; }
.md-diff-added {
    border-left: 3px solid rgba(46, 160, 67, 0.72);
    background: rgba(46, 160, 67, 0.08);
}
.md-diff-removed {
    border-left: 3px solid rgba(229, 83, 75, 0.72);
    background: rgba(229, 83, 75, 0.08);
}
tr.md-diff-added td, tr.md-diff-added th {
    background: rgba(46, 160, 67, 0.12);
}
tr.md-diff-removed td, tr.md-diff-removed th {
    background: rgba(229, 83, 75, 0.12);
}
details.md-diff-collapsed, .md-diff-collapsed-static {
    margin: 0.55em 0 0.9em;
    border: 1px solid rgba(128, 128, 128, 0.22);
    border-radius: 6px;
    background: rgba(128, 128, 128, 0.05);
}
.md-diff-collapsed-static, details.md-diff-collapsed > summary {
    padding: 6px 10px;
    font-size: 12px;
    color: GrayText;
    user-select: none;
}
details.md-diff-collapsed > summary { cursor: pointer; }
.md-diff-collapsed-body {
    padding: 10px 12px 2px;
    border-top: 1px solid rgba(128, 128, 128, 0.16);
}
tr.md-diff-collapsed-row > td {
    padding: 0;
}
tr.md-diff-collapsed-row details.md-diff-collapsed,
tr.md-diff-collapsed-row .md-diff-collapsed-static {
    margin: 0;
    border: 0;
    border-radius: 0;
}
table.md-diff-nested-table {
    margin: 0;
    border-top: 1px solid rgba(128, 128, 128, 0.16);
}
</style>
</head>
<body>
<main>
"#;

pub(crate) const DOCUMENT_SUFFIX: &str = r#"
</main>
</body>
</html>
"#;

pub fn render_markdown_html(markdown: &str) -> String {
    let mut document = String::from(DOCUMENT_PREFIX);
    document.push_str(&render_markdown_fragment(markdown, MarkdownImages::Local));
    document.push_str(DOCUMENT_SUFFIX);
    document
}

/// The rendered body alone, for a host page that styles it itself.
pub fn render_markdown_fragment(markdown: &str, images: MarkdownImages) -> String {
    html::render_markdown_events_html(Parser::new_ext(markdown, markdown_options()), images)
}

/// Like `render_markdown_fragment` for a change description, whose wrapped prose joins while each trailer keeps its own line.
pub fn render_description_fragment(description: &str, images: MarkdownImages) -> String {
    let events = Parser::new_ext(description, markdown_options()).into_offset_iter();
    html::render_markdown_events_html(trailers::keep_trailer_lines(description, events), images)
}

pub(crate) fn markdown_options() -> Options {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options
}
