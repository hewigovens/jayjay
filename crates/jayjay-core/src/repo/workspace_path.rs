use std::path::{Path, PathBuf};

use jj_lib::workspace::{DefaultWorkspaceLoaderFactory, WorkspaceLoaderFactory as _};

pub(crate) fn is_server_repo(repo: &Path) -> bool {
    jj_lib::store_factories::read_store_type("commit", repo.join("store/type"))
        .is_ok_and(|kind| kind.trim() == "jj_server")
}

pub(crate) fn server_store(root: &Path) -> Option<PathBuf> {
    let loader = DefaultWorkspaceLoaderFactory.create(root).ok()?;
    is_server_repo(loader.repo_path()).then(|| loader.repo_path().join("store"))
}

/// Like `workspace_root` without the load check, so a broken workspace still reports its error.
pub fn enclosing_workspace_root(path: &Path) -> Option<PathBuf> {
    let path = dunce::canonicalize(path).ok()?;
    jayjay_primitives::enclosing_workspace_dir(&path).map(Path::to_path_buf)
}

/// Discover and validate the containing workspace without loading the repository at its operation head.
pub fn workspace_root(path: &Path) -> Option<PathBuf> {
    let root = enclosing_workspace_root(path)?;
    if server_store(&root).is_some() {
        return Some(root);
    }
    super::support::load_workspace(&root)
        .ok()
        .map(|workspace| workspace.workspace_root().to_owned())
}

pub fn workspace_primary_root(path: &str) -> Option<String> {
    let loader = DefaultWorkspaceLoaderFactory.create(Path::new(path)).ok()?;
    let repo_dir = loader.repo_path();
    if !repo_dir.is_dir() {
        return None;
    }
    let root = dunce::canonicalize(repo_dir.parent()?.parent()?).ok()?;
    Some(root.to_string_lossy().into_owned())
}

impl super::Repo {
    pub(crate) fn primary_root(&self) -> PathBuf {
        workspace_primary_root(&self.path().to_string_lossy())
            .map_or_else(|| self.path().to_owned(), PathBuf::from)
    }
}

/// True when `name` is safe both as a jj workspace name and as the sibling directory both shells create for it: no path separators or traversal, no option shape, no characters that are invalid in directory names on any supported platform.
pub fn is_valid_workspace_name(name: &str) -> bool {
    if name.is_empty() || name.len() > 255 {
        return false;
    }
    // A trailing dot also rules out `.` and `..`.
    if name.starts_with('-') || name.ends_with('.') {
        return false;
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
        .is_some_and(|port| {
            matches!(
                port,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    {
        return false;
    }
    !name.chars().any(|ch| {
        ch.is_control()
            || ch.is_whitespace()
            || matches!(
                ch,
                '/' | '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*' | '@'
            )
    })
}

#[cfg(test)]
mod tests {
    use super::is_valid_workspace_name;

    #[test]
    fn workspace_names_accept_simple_directory_safe_names() {
        for ok in [
            "feature",
            "feature-2",
            "a_b",
            "ws.1",
            "Über",
            &"w".repeat(255),
        ] {
            assert!(is_valid_workspace_name(ok), "{ok} should be valid");
        }
    }

    #[test]
    fn workspace_names_reject_path_option_and_revset_shapes() {
        let bad = [
            "",
            ".",
            "..",
            "-x",
            "--name",
            "a/b",
            "a\\b",
            "../up",
            "a b",
            "a\tb",
            "a\nb",
            "a@b",
            "@",
            "a:b",
            "a*b",
            "a?b",
            "trailing.",
            "cOm1",
            "lpt².log",
            &"w".repeat(256),
        ];
        for name in bad {
            assert!(!is_valid_workspace_name(name), "{name:?} should be invalid");
        }
    }
}
