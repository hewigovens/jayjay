#![forbid(unsafe_code)]

mod lexical;

use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::{ControlFlow, Range};

use tree_sitter::{Language, Node, ParseOptions, Parser};

const MAX_ATOMS: usize = 16_000;
const ROOT: u16 = u16::MAX;

pub(super) struct SyntaxTree {
    pub(super) atoms: Vec<Atom>,
    pub(super) subtrees: Vec<Subtree>,
}

pub(super) struct Atom {
    pub(super) kind: u16,
    pub(super) range: Range<usize>,
    /// Hash of the expressions that end and start between the atom before and this one.
    pub(super) joint: u64,
}

pub(super) struct Subtree {
    pub(super) hash: u64,
    pub(super) atoms: Range<usize>,
}

struct Frame {
    kind: u16,
    /// Whether a space between two children shows up in the output.
    keeps_spaces: bool,
    first_atom: usize,
    hasher: DefaultHasher,
}

impl SyntaxTree {
    pub(super) fn parse_lexical(
        text: &str,
        language: &str,
        check: &dyn Fn() -> Option<()>,
    ) -> Option<Self> {
        check()?;
        let atoms = lexical::tokenize(text, language, check)?;
        let subtrees = lexical::subtrees(text, language, &atoms, check)?;
        let atoms = atoms
            .into_iter()
            .map(|a| Atom {
                kind: a.key.0,
                range: a.range,
                joint: 0,
            })
            .collect();
        Some(Self { atoms, subtrees })
    }

    pub(super) fn parse(
        text: &str,
        language: &Language,
        check: &dyn Fn() -> Option<()>,
    ) -> Option<Self> {
        let tree = {
            let mut parser = Parser::new();
            parser.set_language(language).ok()?;
            let mut progress = |_: &tree_sitter::ParseState| {
                check().map_or(ControlFlow::Break(()), ControlFlow::Continue)
            };
            parser.parse_with_options(
                &mut |offset, _| &text.as_bytes()[offset..],
                None,
                Some(ParseOptions::new().progress_callback(&mut progress)),
            )
        };
        check()?;
        let tree = tree.filter(|tree| !tree.root_node().has_error())?;
        let mut syntax = Self {
            atoms: Vec::new(),
            subtrees: Vec::new(),
        };
        let mut frames: Vec<Frame> = Vec::new();
        // Kinds of the nodes entered (`true`) and left since the last atom.
        let mut crossed: Vec<(bool, u16)> = Vec::new();
        let mut cursor = tree.walk();
        loop {
            check()?;
            let node = cursor.node();
            if !atomic(node) && cursor.goto_first_child() {
                crossed.push((true, node.kind_id()));
                frames.push(Frame {
                    kind: node.kind_id(),
                    keeps_spaces: matches!(node.kind(), "jsx_element" | "jsx_fragment"),
                    first_atom: syntax.atoms.len(),
                    hasher: kind_hasher(node.kind_id()),
                });
                continue;
            }
            let next = syntax.atoms.len();
            let (parent_kind, mut parent_hasher) = match frames.last_mut() {
                Some(frame) => (frame.kind, Some(&mut frame.hasher)),
                None => (ROOT, None),
            };
            syntax.push_gap(
                text,
                node.start_byte(),
                parent_kind,
                parent_hasher.as_deref_mut(),
            )?;
            syntax.push(text, node.byte_range(), node.kind_id(), parent_hasher)?;
            if next > 0 && next < syntax.atoms.len() {
                let entered = crossed.iter().rev().take_while(|(entered, _)| *entered);
                let shared = frames.iter().rev().nth(entered.count());
                let gap = &text[syntax.atoms[next - 1].range.end..syntax.atoms[next].range.start];
                // JSX drops a space that holds a line break.
                let space = shared.is_some_and(|frame| frame.keeps_spaces)
                    && !gap.is_empty()
                    && !gap.contains('\n');
                let mut hasher = DefaultHasher::new();
                (&crossed, space).hash(&mut hasher);
                syntax.atoms[next].joint = hasher.finish();
            }
            if next < syntax.atoms.len() {
                crossed.clear();
            }
            while !cursor.goto_next_sibling() {
                if !cursor.goto_parent() {
                    syntax.push_gap(text, text.len(), ROOT, None)?;
                    return Some(syntax);
                }
                let frame = frames.pop().expect("a frame per entered node");
                let atoms = frame.first_atom..syntax.atoms.len();
                if atoms.is_empty() {
                    crossed.pop();
                    continue;
                }
                crossed.push((false, frame.kind));
                let hash = frame.hasher.finish();
                if let Some(parent) = frames.last_mut() {
                    hash.hash(&mut parent.hasher);
                }
                if atoms.len() >= 2 {
                    syntax.subtrees.push(Subtree { hash, atoms });
                }
            }
        }
    }

    pub(super) fn span(&self, atoms: &Range<usize>) -> Range<usize> {
        self.atoms[atoms.start].range.start..self.atoms[atoms.end - 1].range.end
    }

    /// Text a grammar leaves outside every leaf, such as the `1` in a CSS `1px`, becomes an atom of the enclosing kind.
    fn push_gap(
        &mut self,
        text: &str,
        end: usize,
        parent_kind: u16,
        parent: Option<&mut DefaultHasher>,
    ) -> Option<()> {
        let start = self.atoms.last().map_or(0, |atom| atom.range.end);
        if start < end {
            self.push(text, start..end, parent_kind, parent)?;
        }
        Some(())
    }

    fn push(
        &mut self,
        text: &str,
        range: Range<usize>,
        kind: u16,
        parent: Option<&mut DefaultHasher>,
    ) -> Option<()> {
        let source = &text[range.clone()];
        let trimmed = source.trim_start();
        let start = range.start + source.len() - trimmed.len();
        let source = trimmed.trim_end();
        if source.is_empty() {
            return Some(());
        }
        if self.atoms.len() == MAX_ATOMS {
            return None;
        }
        let mut hasher = kind_hasher(kind);
        source.hash(&mut hasher);
        if let Some(parent) = parent {
            hasher.finish().hash(parent);
        }
        self.atoms.push(Atom {
            kind,
            range: start..start + source.len(),
            joint: 0,
        });
        Some(())
    }
}

fn kind_hasher(kind: u16) -> DefaultHasher {
    let mut hasher = DefaultHasher::new();
    kind.hash(&mut hasher);
    hasher
}

pub(super) fn is_string_or_comment(kind: &str) -> bool {
    kind.contains("string") || kind.contains("comment")
}

fn atomic(node: Node<'_>) -> bool {
    let kind = node.kind();
    node.child_count() == 0
        || is_string_or_comment(kind)
        || kind == "char_literal"
        || kind == "regex"
}

impl crate::source_cache::RetainedSize for SyntaxTree {
    fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.atoms.capacity() * size_of::<Atom>()
            + self.subtrees.capacity() * size_of::<Subtree>()
    }
}
