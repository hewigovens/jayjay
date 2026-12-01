use pulldown_cmark::{Event, Parser};

use super::model::{
    MarkdownBlock, MarkdownImageAlign, MarkdownListItem, MarkdownTableRow, block_text,
};
use crate::images::{MarkdownImages, RawHtml, RawImageParagraphs, keeps_raw_image_wrapper};
use crate::render::markdown_options;

pub fn parse_markdown_blocks(markdown: &str) -> Vec<MarkdownBlock> {
    let mut parser = BlockParser::default();
    for event in Parser::new_ext(markdown, markdown_options()) {
        parser.handle(event);
    }
    parser.finish()
}

#[derive(Default)]
pub(super) struct BlockParser {
    pub(super) blocks: Vec<MarkdownBlock>,
    text: Option<TextBuilder>,
    pub(super) code: Option<CodeBuilder>,
    pub(super) list_stack: Vec<ListBuilder>,
    pub(super) item: Option<MarkdownListItem>,
    pub(super) quote_depth: usize,
    pub(super) table: Option<TableBuilder>,
    pub(super) row: Option<TableRowBuilder>,
    pub(super) cell: Option<String>,
    pub(super) image: Option<ImageBuilder>,
    pending_images: Vec<ImageBuilder>,
    raw_images: RawImageParagraphs,
}

pub(super) struct ImageBuilder {
    pub(super) source: String,
    pub(super) title: Option<String>,
    pub(super) alt: String,
}

pub(super) struct TextBuilder {
    kind: TextKind,
    text: String,
}

#[derive(Clone, Copy)]
pub(super) enum TextKind {
    Paragraph,
    Heading(u8),
    BlockQuote,
}

pub(super) struct CodeBuilder {
    pub(super) language: Option<String>,
    pub(super) text: String,
}

pub(super) struct ListBuilder {
    pub(super) start: Option<u64>,
    pub(super) items: Vec<MarkdownListItem>,
}

#[derive(Default)]
pub(super) struct TableBuilder {
    pub(super) rows: Vec<MarkdownTableRow>,
    pub(super) in_head: bool,
}

pub(super) struct TableRowBuilder {
    pub(super) header: bool,
    pub(super) cells: Vec<String>,
}

impl BlockParser {
    fn handle(&mut self, event: Event<'_>) {
        if !keeps_raw_image_wrapper(&event)
            && let Some(opening) = self.raw_images.take_unmatched()
        {
            self.append_text(&opening);
        }
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => self.append_text(text.as_ref()),
            Event::Code(code) => {
                self.append_text("`");
                self.append_text(code.as_ref());
                self.append_text("`");
            }
            Event::InlineMath(math) => {
                self.append_text("$");
                self.append_text(math.as_ref());
                self.append_text("$");
            }
            Event::DisplayMath(math) => {
                self.flush_text();
                self.push_block(MarkdownBlock::CodeBlock {
                    language: Some("math".to_owned()),
                    text: math.to_string(),
                });
            }
            Event::Html(html) | Event::InlineHtml(html) => {
                match self.raw_images.classify(&html, MarkdownImages::Local) {
                    RawHtml::Image { image, align, rest } => {
                        self.flush_text();
                        self.push_block(MarkdownBlock::Image {
                            source: image.source,
                            alt: image.alt,
                            title: image.title,
                            align,
                        });
                        if let Some(rest) = rest {
                            self.append_text(rest);
                        }
                    }
                    RawHtml::Skip => {}
                    RawHtml::Text(text) => self.append_text(&text),
                }
            }
            Event::FootnoteReference(label) => {
                self.append_text("[^");
                self.append_text(label.as_ref());
                self.append_text("]");
            }
            Event::SoftBreak => self.append_text(" "),
            Event::HardBreak => self.append_text("\n"),
            Event::Rule => {
                self.flush_text();
                self.push_block(MarkdownBlock::Rule);
            }
            Event::TaskListMarker(checked) => {
                if let Some(item) = self.item.as_mut() {
                    item.checked = Some(checked);
                }
            }
        }
    }

    pub(super) fn start_text(&mut self, kind: TextKind) {
        if self.cell.is_some() || self.item.is_some() || self.code.is_some() {
            return;
        }
        self.text = Some(TextBuilder {
            kind,
            text: String::new(),
        });
    }

    pub(super) fn append_text(&mut self, text: &str) {
        if let Some(image) = self.image.as_mut() {
            image.alt.push_str(text);
        } else if let Some(cell) = self.cell.as_mut() {
            cell.push_str(text);
        } else if let Some(code) = self.code.as_mut() {
            code.text.push_str(text);
        } else if let Some(item) = self.item.as_mut() {
            item.text.push_str(text);
        } else {
            if self.text.is_none() {
                self.start_text(if self.quote_depth > 0 {
                    TextKind::BlockQuote
                } else {
                    TextKind::Paragraph
                });
            }
            if !text.trim().is_empty() {
                self.demote_pending_images();
            }
            if let Some(current) = self.text.as_mut() {
                current.text.push_str(text);
            }
        }
    }

    pub(super) fn finish_image(&mut self, image: ImageBuilder) {
        let standalone = self.text.as_ref().is_some_and(|text| {
            matches!(text.kind, TextKind::Paragraph) && text.text.trim().is_empty()
        });
        match (
            standalone,
            MarkdownImages::Local.sanitized_source(&image.source),
        ) {
            (true, Some(source)) => self.pending_images.push(ImageBuilder {
                source,
                title: image.title,
                alt: image.alt.trim().to_owned(),
            }),
            _ => {
                self.demote_pending_images();
                self.append_image_text(&image.alt, &image.source);
            }
        }
    }

    fn append_image_text(&mut self, alt: &str, source: &str) {
        self.append_text("Image: ");
        self.append_text(alt);
        if !source.is_empty() {
            self.append_text(" (");
            self.append_text(source);
            self.append_text(")");
        }
    }

    fn demote_pending_images(&mut self) {
        for image in std::mem::take(&mut self.pending_images) {
            self.append_image_text(&image.alt, &image.source);
        }
    }

    fn flush_pending_images(&mut self) {
        for image in std::mem::take(&mut self.pending_images) {
            self.push_block(MarkdownBlock::Image {
                source: image.source,
                alt: image.alt,
                title: image.title,
                align: MarkdownImageAlign::None,
            });
        }
    }

    pub(super) fn flush_text(&mut self) {
        self.flush_pending_images();
        let Some(text) = self.text.take() else {
            return;
        };
        let value = text.text.trim();
        if value.is_empty() {
            return;
        }
        let block = match text.kind {
            TextKind::Paragraph => MarkdownBlock::Paragraph(value.to_owned()),
            TextKind::Heading(level) => MarkdownBlock::Heading {
                level,
                text: value.to_owned(),
            },
            TextKind::BlockQuote => MarkdownBlock::BlockQuote(value.to_owned()),
        };
        self.push_block(block);
    }

    pub(super) fn push_block(&mut self, block: MarkdownBlock) {
        if let Some(item) = self.item.as_mut() {
            append_nested_block(&mut item.text, &block);
        } else {
            self.blocks.push(block);
        }
    }

    pub(super) fn flush_table_row(&mut self) {
        if let Some(row) = self.row.take()
            && let Some(table) = self.table.as_mut()
        {
            table.rows.push(MarkdownTableRow {
                header: row.header,
                cells: row.cells,
            });
        }
    }

    fn finish(mut self) -> Vec<MarkdownBlock> {
        self.flush_text();
        self.blocks
    }
}

fn append_nested_block(target: &mut String, block: &MarkdownBlock) {
    let text = block_text(block);
    if text.is_empty() {
        return;
    }
    if !target.trim().is_empty() {
        target.push('\n');
    }
    target.push_str(&text);
}
