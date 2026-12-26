use jayjay_primitives::SymbolKind;
use tree_sitter::Node;

pub(super) fn is_supported(language: &str) -> bool {
    matches!(
        language,
        "rust"
            | "swift"
            | "typescript"
            | "tsx"
            | "javascript"
            | "python"
            | "go"
            | "c"
            | "cpp"
            | "java"
    )
}

/// The field of a `node_kind` node that holds the name it declares, and what it declares.
pub(super) fn declaration(language: &str, node_kind: &str) -> Option<(&'static str, SymbolKind)> {
    use SymbolKind::{Function, Macro, Module, Type, Value};
    let kind = match (language, node_kind) {
        ("rust", "function_item" | "function_signature_item") => Function,
        ("rust", "struct_item" | "enum_item" | "union_item" | "type_item" | "trait_item") => Type,
        ("rust", "associated_type") => Type,
        ("rust", "const_item" | "static_item" | "enum_variant" | "field_declaration") => Value,
        ("rust", "mod_item") => Module,
        ("rust", "macro_definition") => Macro,

        ("swift", "function_declaration" | "protocol_function_declaration") => Function,
        ("swift", "class_declaration" | "protocol_declaration") => Type,
        ("swift", "typealias_declaration" | "associatedtype_declaration") => Type,
        ("swift", "property_declaration" | "protocol_property_declaration" | "enum_entry") => Value,

        ("typescript" | "tsx" | "javascript", kind) => match kind {
            "function_declaration"
            | "generator_function_declaration"
            | "function_signature"
            | "method_definition"
            | "method_signature"
            | "abstract_method_signature" => Function,
            "class_declaration"
            | "abstract_class_declaration"
            | "interface_declaration"
            | "type_alias_declaration"
            | "enum_declaration" => Type,
            "variable_declarator"
            | "public_field_definition"
            | "property_signature"
            | "enum_body"
            | "enum_assignment" => Value,
            "internal_module" => Module,
            _ => return None,
        },

        ("python", "function_definition") => Function,
        ("python", "class_definition") => Type,
        ("python", "assignment") => return Some(("left", Value)),

        ("go", "function_declaration" | "method_declaration" | "method_elem") => Function,
        ("go", "type_spec" | "type_alias") => Type,
        ("go", "const_spec" | "var_spec" | "field_declaration") => Value,

        ("c" | "cpp", kind) => match kind {
            "struct_specifier" | "union_specifier" | "enum_specifier" | "class_specifier"
            | "alias_declaration" => Type,
            "enumerator" => Value,
            "namespace_definition" => Module,
            "preproc_def" | "preproc_function_def" => Macro,
            "function_definition" => return Some(("declarator", Function)),
            "type_definition" => return Some(("declarator", Type)),
            "declaration" | "field_declaration" => return Some(("declarator", Value)),
            _ => return None,
        },

        ("java", "method_declaration" | "constructor_declaration") => Function,
        ("java", "annotation_type_element_declaration") => Function,
        ("java", "class_declaration" | "interface_declaration" | "enum_declaration") => Type,
        ("java", "record_declaration" | "annotation_type_declaration") => Type,
        ("java", "enum_constant") => Value,
        ("java", "field_declaration" | "constant_declaration") => {
            return Some(("declarator", Value));
        }
        _ => return None,
    };
    Some(("name", kind))
}

/// Binds a name only the code around it can see, in every grammar.
pub(super) fn is_local_binding(node_kind: &str) -> bool {
    matches!(
        node_kind,
        "let_declaration"
            | "parameter"
            | "parameters"
            | "closure_parameters"
            | "lambda_parameter"
            | "lambda_parameters"
            | "required_parameter"
            | "optional_parameter"
            | "formal_parameters"
            | "formal_parameter"
            | "parameter_declaration"
            | "short_var_declaration"
            | "local_variable_declaration"
    )
}

pub(super) fn is_function_body(node_kind: &str) -> bool {
    matches!(
        node_kind,
        "function_item"
            | "function_declaration"
            | "function_definition"
            | "function_expression"
            | "generator_function"
            | "generator_function_declaration"
            | "arrow_function"
            | "method_definition"
            | "method_declaration"
            | "constructor_declaration"
            | "init_declaration"
            | "deinit_declaration"
            | "computed_property"
            | "closure_expression"
            | "lambda_literal"
            | "lambda_expression"
            | "func_literal"
    )
}

/// The field naming the type whose members a `node_kind` node holds.
pub(super) fn container_field(node_kind: &str) -> Option<&'static str> {
    Some(match node_kind {
        "impl_item" => "type",
        "method_declaration" => "receiver",
        "trait_item"
        | "struct_item"
        | "enum_item"
        | "class_declaration"
        | "abstract_class_declaration"
        | "protocol_declaration"
        | "interface_declaration"
        | "enum_declaration"
        | "record_declaration"
        | "class_definition"
        | "class_specifier"
        | "struct_specifier"
        | "type_spec" => "name",
        _ => return None,
    })
}

/// Whether `node` stands between a declaration and `child`, the name it declares.
pub(super) fn wraps_name(node: Node, child: Node) -> bool {
    match node.kind() {
        "pattern"
        | "expression_list"
        | "object_pattern"
        | "array_pattern"
        | "rest_pattern"
        | "pattern_list"
        | "tuple_pattern"
        | "list_pattern"
        | "list_splat_pattern"
        | "structured_binding_declarator"
        | "parenthesized_declarator"
        | "reference_declarator" => true,
        "pair_pattern" => holds(node, "value", child),
        "assignment_pattern" | "object_assignment_pattern" => holds(node, "left", child),
        kind if kind == "qualified_identifier" || kind.ends_with("_declarator") => {
            holds(node, "declarator", child) || holds(node, "name", child)
        }
        _ => false,
    }
}

pub(super) fn holds(parent: Node, field: &str, child: Node) -> bool {
    parent
        .children_by_field_name(field, &mut parent.walk())
        .any(|node| node == child)
}
