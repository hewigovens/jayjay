use std::path::Path;

use gpui::SharedString;

/// What names a repository view on its tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TabIdentity {
    pub(crate) name: SharedString,
    pub(crate) root: SharedString,
    pub(crate) path: SharedString,
    pub(crate) workspace: Option<SharedString>,
}

impl TabIdentity {
    /// Tells apart tabs that share a name: by workspace within one repository, else by the folder holding the repository.
    pub(crate) fn detail(&self, others: &[Self]) -> Option<SharedString> {
        let mut namesakes = others
            .iter()
            .filter(|other| other.path != self.path && other.name == self.name)
            .peekable();
        namesakes.peek()?;
        if namesakes.any(|other| other.root == self.root)
            && let Some(workspace) = &self.workspace
        {
            return Some(workspace.clone());
        }
        let folder = Path::new(self.path.as_ref()).parent()?.file_name()?;
        Some(folder.to_string_lossy().into_owned().into())
    }
}

#[cfg(test)]
mod tests {
    use super::TabIdentity;

    fn tab(name: &str, root: &str, path: &str, workspace: Option<&str>) -> TabIdentity {
        TabIdentity {
            name: name.to_owned().into(),
            root: root.to_owned().into(),
            path: path.to_owned().into(),
            workspace: workspace.map(|workspace| workspace.to_owned().into()),
        }
    }

    #[test]
    fn detail_tells_namesakes_apart() {
        let tabs = [
            tab("jayjay", "/src/jayjay", "/src/jayjay", Some("default")),
            tab("app", "/work/app", "/work/app", Some("default")),
            tab("app", "/work/app", "/work/app-fix", Some("fix")),
            tab("app", "/oss/app", "/oss/app", Some("default")),
            tab("app", "/tmp/app", "/tmp/app", None),
        ];
        let details: Vec<_> = tabs
            .iter()
            .map(|tab| tab.detail(&tabs).map(|detail| detail.to_string()))
            .collect();
        assert_eq!(
            details,
            [
                None,
                Some("default".to_owned()),
                Some("fix".to_owned()),
                Some("oss".to_owned()),
                Some("tmp".to_owned()),
            ]
        );
    }
}
