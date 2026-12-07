use super::hunks::{
    BLOCK_CONTEXT, DiffSegment, MarkdownChangeKind, TABLE_ROW_CONTEXT, diff_segments,
};
use crate::blocks::{MarkdownBlock, MarkdownTableRow, parse_markdown_blocks};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkdownDiffDocument {
    source_bytes: usize,
    visible_block_count: usize,
    sections: Vec<MarkdownDiffSection>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarkdownDiffSection {
    Block {
        kind: MarkdownChangeKind,
        block: MarkdownBlock,
    },
    Table {
        rows: Vec<MarkdownDiffTableRow>,
    },
    Collapsed {
        blocks: Vec<MarkdownBlock>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarkdownDiffTableRow {
    Row {
        kind: MarkdownChangeKind,
        row: MarkdownTableRow,
    },
    Collapsed {
        rows: Vec<MarkdownTableRow>,
    },
}

impl MarkdownDiffDocument {
    pub fn diff(old: &str, new: &str) -> Self {
        if old.trim().is_empty() && new.trim().is_empty() {
            return Self {
                source_bytes: 0,
                visible_block_count: 0,
                sections: Vec::new(),
            };
        }

        let old_blocks = parse_markdown_blocks(old);
        let new_blocks = parse_markdown_blocks(new);
        let old_keys: Vec<String> = old_blocks.iter().map(block_key).collect();
        let new_keys: Vec<String> = new_blocks.iter().map(block_key).collect();

        let segments = diff_segments(&old_keys, &new_keys, BLOCK_CONTEXT);
        let mut sections = Vec::with_capacity(segments.len());

        for segment in segments {
            match segment {
                DiffSegment::Context(range) => {
                    push_blocks(&mut sections, MarkdownChangeKind::Context, &new_blocks[range]);
                }
                DiffSegment::Collapsed(range) => {
                    sections.push(MarkdownDiffSection::Collapsed {
                        blocks: new_blocks[range].to_vec(),
                    });
                }
                DiffSegment::Removed(range) => {
                    push_blocks(&mut sections, MarkdownChangeKind::Removed, &old_blocks[range]);
                }
                DiffSegment::Added(range) => {
                    push_blocks(&mut sections, MarkdownChangeKind::Added, &new_blocks[range]);
                }
                DiffSegment::Replace(old_range, new_range) => {
                    if old_range.len() == 1
                        && new_range.len() == 1
                        && let (
                            MarkdownBlock::Table { rows: old_rows },
                            MarkdownBlock::Table { rows: new_rows },
                        ) = (&old_blocks[old_range.start], &new_blocks[new_range.start])
                    {
                        sections.push(MarkdownDiffSection::Table {
                            rows: diff_table_rows(old_rows, new_rows),
                        });
                    } else {
                        push_blocks(
                            &mut sections,
                            MarkdownChangeKind::Removed,
                            &old_blocks[old_range],
                        );
                        push_blocks(
                            &mut sections,
                            MarkdownChangeKind::Added,
                            &new_blocks[new_range],
                        );
                    }
                }
            }
        }

        let visible_block_count = sections
            .iter()
            .map(|section| match section {
                MarkdownDiffSection::Block { .. } | MarkdownDiffSection::Table { .. } => 1,
                MarkdownDiffSection::Collapsed { blocks } => blocks.len(),
            })
            .sum();

        Self {
            source_bytes: new.len().max(old.len()),
            visible_block_count,
            sections,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.sections.is_empty()
    }

    pub fn source_bytes(&self) -> usize {
        self.source_bytes
    }

    pub fn block_count(&self) -> usize {
        self.visible_block_count
    }

    pub fn sections(&self) -> &[MarkdownDiffSection] {
        &self.sections
    }
}

fn push_blocks(
    sections: &mut Vec<MarkdownDiffSection>,
    kind: MarkdownChangeKind,
    blocks: &[MarkdownBlock],
) {
    sections.extend(blocks.iter().cloned().map(|block| MarkdownDiffSection::Block {
        kind,
        block,
    }));
}

fn push_rows(
    out: &mut Vec<MarkdownDiffTableRow>,
    kind: MarkdownChangeKind,
    rows: &[MarkdownTableRow],
) {
    out.extend(
        rows.iter()
            .cloned()
            .map(|row| MarkdownDiffTableRow::Row { kind, row }),
    );
}

fn diff_table_rows(
    old_rows: &[MarkdownTableRow],
    new_rows: &[MarkdownTableRow],
) -> Vec<MarkdownDiffTableRow> {
    let (old_head, old_body) = split_header(old_rows);
    let (new_head, new_body) = split_header(new_rows);
    let mut rows = Vec::new();

    match (old_head, new_head) {
        (Some(old_h), Some(new_h)) if old_h != new_h => {
            push_rows(&mut rows, MarkdownChangeKind::Removed, std::slice::from_ref(old_h));
            push_rows(&mut rows, MarkdownChangeKind::Added, std::slice::from_ref(new_h));
        }
        (_, Some(new_h)) => {
            push_rows(&mut rows, MarkdownChangeKind::Context, std::slice::from_ref(new_h));
        }
        (Some(old_h), None) => {
            push_rows(&mut rows, MarkdownChangeKind::Removed, std::slice::from_ref(old_h));
        }
        (None, None) => {}
    }

    let old_keys: Vec<String> = old_body.iter().map(table_row_key).collect();
    let new_keys: Vec<String> = new_body.iter().map(table_row_key).collect();

    for segment in diff_segments(&old_keys, &new_keys, TABLE_ROW_CONTEXT) {
        match segment {
            DiffSegment::Context(range) => {
                push_rows(&mut rows, MarkdownChangeKind::Context, &new_body[range]);
            }
            DiffSegment::Collapsed(range) => {
                rows.push(MarkdownDiffTableRow::Collapsed {
                    rows: new_body[range].to_vec(),
                });
            }
            DiffSegment::Removed(range) => {
                push_rows(&mut rows, MarkdownChangeKind::Removed, &old_body[range]);
            }
            DiffSegment::Added(range) => {
                push_rows(&mut rows, MarkdownChangeKind::Added, &new_body[range]);
            }
            DiffSegment::Replace(old_range, new_range) => {
                push_rows(&mut rows, MarkdownChangeKind::Removed, &old_body[old_range]);
                push_rows(&mut rows, MarkdownChangeKind::Added, &new_body[new_range]);
            }
        }
    }

    rows
}

fn split_header(rows: &[MarkdownTableRow]) -> (Option<&MarkdownTableRow>, &[MarkdownTableRow]) {
    if let Some((first, rest)) = rows.split_first()
        && first.header
    {
        (Some(first), rest)
    } else {
        (None, rows)
    }
}

fn table_row_key(row: &MarkdownTableRow) -> String {
    let mut key = String::new();
    key.push(if row.header { 'H' } else { 'B' });
    for cell in &row.cells {
        key.push('\x1f');
        key.push_str(cell);
    }
    key
}

fn block_key(block: &MarkdownBlock) -> String {
    match block {
        MarkdownBlock::Heading { level, text } => format!("H{level}:{text}"),
        MarkdownBlock::Paragraph(text) => format!("P:{text}"),
        MarkdownBlock::Mermaid(diagram) => format!("M:{}", diagram.source()),
        MarkdownBlock::CodeBlock { language, text } => {
            format!("C:{}:{text}", language.as_deref().unwrap_or(""))
        }
        MarkdownBlock::Image {
            source,
            alt,
            title,
            align,
        } => format!(
            "I:{source}\0{alt}\0{}\0{align:?}",
            title.as_deref().unwrap_or("")
        ),
        MarkdownBlock::BlockQuote(text) => format!("Q:{text}"),
        MarkdownBlock::List { start, items } => {
            let mut key = format!("L:{start:?}");
            for item in items {
                key.push('\x1f');
                key.push_str(&format!("{:?}:{}", item.checked, item.text));
            }
            key
        }
        MarkdownBlock::Table { rows } => {
            let mut key = String::from("T");
            for row in rows {
                key.push('\x1e');
                key.push_str(&table_row_key(row));
            }
            key
        }
        MarkdownBlock::Rule => String::from("R"),
    }
}
