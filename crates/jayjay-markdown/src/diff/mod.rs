mod document;
mod html;
mod html_table;
mod hunks;

pub use document::{MarkdownDiffDocument, MarkdownDiffSection, MarkdownDiffTableRow};
pub use html::{render_markdown_diff_fragment, render_markdown_diff_html};
pub use hunks::MarkdownChangeKind;

#[cfg(test)]
mod tests;
