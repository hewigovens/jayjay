use std::fs;
use std::path::PathBuf;

use crate::repo::{find_existing_binary, home_dir, is_executable_file};

pub(super) fn executable() -> Option<PathBuf> {
    const BINARY: &str = "Tern.app/Contents/MacOS/tern";
    [
        Some("/Applications".into()),
        home_dir().map(|home| home.join("Applications")),
    ]
    .into_iter()
    .flatten()
    .map(|dir| dir.join(BINARY))
    .find(|path| is_executable_file(path))
    .or_else(|| {
        // Other tools also install a CLI named tern.
        let path = fs::canonicalize(find_existing_binary("tern")?).ok()?;
        path.ends_with(BINARY).then_some(path)
    })
}
