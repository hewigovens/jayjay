use jayjay_primitives::SymbolKind;
use tree_sitter::{Node, Parser};

use super::declarations::{
    container_field, declaration, holds, is_function_body, is_local_binding, is_supported,
    wraps_name,
};
use crate::syntax::grammar;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolRole {
    Definition(SymbolKind),
    /// A parameter or a variable inside a function, which no other code can mean.
    Local,
    Reference,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolOccurrence {
    /// 1-based.
    pub line: u32,
    /// Where the name starts in the line, in bytes.
    pub column: usize,
    pub role: SymbolRole,
    /// The type a definition is a member of.
    pub container: Option<String>,
}

/// Every place `source` uses `name` as an identifier, leaving out comments and strings. `None` when the language has no declaration rules.
pub fn symbol_occurrences(
    source: &str,
    language: &str,
    name: &str,
) -> Option<Vec<SymbolOccurrence>> {
    if name.is_empty() || !is_supported(language) {
        return None;
    }
    let mut parser = Parser::new();
    parser.set_language(&grammar(language)?).ok()?;
    let tree = parser.parse(source, None)?;
    let root = tree.root_node();
    let occurrences = source.match_indices(name).filter_map(|(start, _)| {
        let node = root.descendant_for_byte_range(start, start + name.len())?;
        let written = &source[node.byte_range()];
        let is_whole = written == name || without_marks(written) == name;
        (is_whole && node.kind().contains("identifier")).then(|| {
            let role = role(node, language);
            SymbolOccurrence {
                line: node.start_position().row as u32 + 1,
                column: node.start_position().column,
                role,
                container: matches!(role, SymbolRole::Definition(_))
                    .then(|| container(node, source))
                    .flatten(),
            }
        })
    });
    Some(occurrences.collect())
}

/// The name in Rust's `r#type`, Swift's backticks and JavaScript's `#load`.
fn without_marks(identifier: &str) -> &str {
    identifier
        .strip_prefix("r#")
        .or_else(|| identifier.strip_prefix('#'))
        .unwrap_or(identifier)
        .trim_matches('`')
}

fn role(identifier: Node, language: &str) -> SymbolRole {
    let mut node = identifier;
    let mut is_function = false;
    while let Some(parent) = node.parent() {
        if let Some((field, kind)) = declaration(language, parent.kind())
            && holds(parent, field, node)
        {
            // `struct Foo *next;` names a type declared elsewhere.
            if parent.kind().ends_with("_specifier") && parent.child_by_field_name("body").is_none()
            {
                return SymbolRole::Reference;
            }
            if kind == SymbolKind::Value && !is_function && is_inside_function(parent) {
                return SymbolRole::Local;
            }
            return SymbolRole::Definition(if is_function && kind == SymbolKind::Value {
                SymbolKind::Function
            } else {
                kind
            });
        }
        if is_local_binding(parent.kind()) {
            return if ["type", "value", "right"]
                .iter()
                .any(|field| holds(parent, field, node))
            {
                SymbolRole::Reference
            } else {
                SymbolRole::Local
            };
        }
        if !wraps_name(parent, node) {
            break;
        }
        is_function |= parent.kind() == "function_declarator";
        node = parent;
    }
    SymbolRole::Reference
}

fn ancestors(node: Node) -> impl Iterator<Item = Node> {
    std::iter::successors(node.parent(), Node::parent)
}

fn is_inside_function(node: Node) -> bool {
    ancestors(node).any(|ancestor| is_function_body(ancestor.kind()))
}

fn container(identifier: Node, source: &str) -> Option<String> {
    let named = ancestors(identifier).find_map(|ancestor| {
        let scope = if ancestor.kind() == "qualified_identifier" {
            "scope"
        } else {
            container_field(ancestor.kind())?
        };
        ancestor
            .child_by_field_name(scope)
            .filter(|name| !name.byte_range().contains(&identifier.start_byte()))
    })?;
    // `Foo<T>`, `ns::Foo`, and Go's `(f *Foo[T])` are all members of `Foo`.
    source[named.byte_range()]
        .trim_start_matches('(')
        .split(['<', '[', ')'])
        .next()?
        .rsplit([' ', '*', ':', '.'])
        .next()
        .map(without_marks)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
}
