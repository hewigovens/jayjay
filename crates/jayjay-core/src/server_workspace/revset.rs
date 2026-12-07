use std::collections::BTreeMap;
use std::sync::LazyLock;

use jj_lib::dsl_util::expand_aliases;
use jj_lib::revset::{ExpressionKind, ExpressionNode, RevsetAliasesMap, parse_program};

use super::ServerWorkspace;
use crate::repo::{ConfigEnv, Repo};
use crate::{JayError, JayResult, RevsetVocabulary};

impl ServerWorkspace {
    fn aliases(&self) -> JayResult<RevsetAliasesMap> {
        let settings =
            ConfigEnv::from_environment().workspace_settings(&self.store_path, &self.path, true)?;
        static DEFAULTS: LazyLock<Vec<(String, String)>> = LazyLock::new(|| {
            let table: BTreeMap<String, String> =
                toml::from_str(include_str!("default_revset_aliases.toml"))
                    .expect("bundled jj alias definitions");
            table.into_iter().collect()
        });
        Repo::revset_aliases_map(&settings, &DEFAULTS)
    }

    pub(crate) fn vocabulary(&self) -> JayResult<RevsetVocabulary> {
        Ok(RevsetVocabulary {
            aliases: Repo::alias_names(&self.aliases()?),
            ..Default::default()
        })
    }

    pub(crate) fn expanded_revset(&self, input: &str) -> JayResult<String> {
        wire_revset(input, &self.aliases()?)
    }
}

fn wire_revset(input: &str, aliases: &RevsetAliasesMap) -> JayResult<String> {
    let parsed = parse_program(input).map_err(JayError::internal)?;
    let expanded = expand_aliases(parsed, aliases).map_err(JayError::internal)?;
    let mut output = String::new();
    write_node(&expanded, &mut output);
    Ok(output)
}

// Alias expansion retains source spans. Copy the original syntax between children and group substituted expressions.
fn write_node(node: &ExpressionNode<'_>, output: &mut String) {
    if let ExpressionKind::AliasExpanded(_, replacement) = &node.kind {
        output.push('(');
        write_node(replacement, output);
        output.push(')');
        return;
    }
    let source = node.span.get_input();
    let mut cursor = node.span.start();
    let mut child = |item: &ExpressionNode<'_>| {
        output.push_str(&source[cursor..item.span.start()]);
        write_node(item, output);
        cursor = item.span.end();
    };
    match &node.kind {
        ExpressionKind::FunctionCall(call) => {
            for arg in &call.args {
                child(arg)
            }
            for arg in &call.keyword_args {
                child(&arg.value)
            }
        }
        ExpressionKind::Unary(_, arg) => child(arg),
        ExpressionKind::Binary(_, left, right) => {
            child(left);
            child(right);
        }
        ExpressionKind::UnionAll(args) => {
            for arg in args {
                child(arg);
            }
        }
        ExpressionKind::Pattern(pattern) => child(&pattern.value),
        _ => {}
    }
    output.push_str(&source[cursor..node.span.end()]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_jj_aliases_with_scoped_arguments_and_literal_text() {
        let mut aliases = RevsetAliasesMap::new();
        for (name, body) in [
            ("picked", "main | stable"),
            ("family(x)", "ancestors(x)"),
            ("wrap(x)", "family(x) | description(\"picked\")"),
        ] {
            aliases.insert(name, body.to_owned(), None).unwrap();
        }
        let text = wire_revset("wrap(picked)..@", &aliases).unwrap();
        assert_eq!(
            text,
            "((ancestors((((main | stable))))) | description(\"picked\"))..@"
        );
        assert!(wire_revset("wrap()", &aliases).is_err());
        aliases.insert("cycle", "cycle".to_owned(), None).unwrap();
        assert!(wire_revset("cycle", &aliases).is_err());
    }
}
