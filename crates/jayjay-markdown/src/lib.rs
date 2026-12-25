mod blocks;
mod diff;
mod html;
mod images;
mod mermaid;
mod raw_html;
mod render;
mod text;
mod trailers;

pub use blocks::{
    MarkdownBlock, MarkdownDocument, MarkdownImageAlign, MarkdownListItem, MarkdownTableRow,
};
pub use diff::{
    MarkdownChangeKind, MarkdownDiffDocument, MarkdownDiffSection, MarkdownDiffTableRow,
    render_markdown_diff_fragment, render_markdown_diff_html,
};
pub use images::{MarkdownImageSource, MarkdownImages};
pub use mermaid::MermaidDiagram;
pub use render::{render_description_fragment, render_markdown_fragment, render_markdown_html};

#[cfg(test)]
mod tests;
