use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SymbolKind {
    Function,
    Type,
    Value,
    Module,
    Macro,
}

impl SymbolKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Function => "function",
            Self::Type => "type",
            Self::Value => "value",
            Self::Module => "module",
            Self::Macro => "macro",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolLocation {
    pub path: String,
    /// 1-based.
    pub line: u32,
    pub text: String,
    /// `None` for a use.
    pub kind: Option<SymbolKind>,
    pub container: Option<String>,
    /// The revision's own diff adds this line.
    pub is_added: bool,
    /// The working copy has the same version of the file, so `line` is right on disk too.
    pub is_in_working_copy: bool,
}

/// Where one revision declares and uses a name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolSearch {
    pub definitions: Vec<SymbolLocation>,
    pub references: Vec<SymbolLocation>,
}

impl SymbolSearch {
    /// The definition a click at `line` of `path` can go straight to: the only one, in a file on show, and not the clicked line itself.
    pub fn jump_target(
        &self,
        path: &str,
        line: Option<u32>,
        shown_paths: &[String],
    ) -> Option<&SymbolLocation> {
        let [definition] = self.definitions.as_slice() else {
            return None;
        };
        let is_clicked = definition.path == path && Some(definition.line) == line;
        (!is_clicked && shown_paths.contains(&definition.path)).then_some(definition)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_single_definition_elsewhere_in_the_diff_is_jumped_to() {
        let definition = |path: &str, line| SymbolLocation {
            path: path.to_owned(),
            line,
            text: String::new(),
            kind: Some(SymbolKind::Function),
            container: None,
            is_added: false,
            is_in_working_copy: false,
        };
        let search = |definitions| SymbolSearch {
            definitions,
            references: vec![],
        };
        let shown = ["a.rs".to_owned(), "b.rs".to_owned()];
        let one = search(vec![definition("a.rs", 3)]);

        assert_eq!(
            one.jump_target("b.rs", Some(3), &shown),
            one.definitions.first()
        );
        assert_eq!(
            one.jump_target("a.rs", None, &shown),
            one.definitions.first()
        );
        assert_eq!(one.jump_target("a.rs", Some(3), &shown), None);
        assert_eq!(one.jump_target("b.rs", Some(3), &shown[1..]), None);
        let two = search(vec![definition("a.rs", 3), definition("b.rs", 9)]);
        assert_eq!(two.jump_target("b.rs", Some(1), &shown), None);
    }
}
