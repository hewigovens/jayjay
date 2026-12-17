use std::path::Path;

use crate::types::*;

/// Where jj keeps its state inside the repository directory. Named rather than walked, because jj links `config.toml` there itself and `op_store` can hold tens of thousands of files.
const REPO_STATE: [&str; 20] = [
    "git_import_export.lock",
    "index",
    "index/changed_paths",
    "index/op_links",
    "index/operations",
    "index/segments",
    "op_heads",
    "op_heads/heads",
    "op_heads/heads/lock",
    "op_store",
    "op_store/operations",
    "op_store/views",
    "store",
    "store/extra",
    "store/extra/heads",
    "store/extra/lock",
    "submodule_store",
    "workspace_store",
    "workspace_store/index.lock",
    "workspace_store/type",
];

const WORKING_COPY_STATE: [&str; 2] = [".jj/working_copy", ".jj/working_copy/working_copy.lock"];

/// A commit checked out with Git can plant symlinks under `.jj`, which would put jj's state outside the repository.
pub(crate) fn refuse_symlinked_state(workspace_root: &Path, repo_path: &Path) -> JayResult<()> {
    let repo_state = REPO_STATE.iter().map(|name| repo_path.join(name));
    let working_copy_state = WORKING_COPY_STATE
        .iter()
        .map(|name| workspace_root.join(name));
    match repo_state
        .chain(working_copy_state)
        .find(|path| path.is_symlink())
    {
        Some(path) => Err(JayError::internal(format!(
            "{} is a symlink; remove it",
            path.display()
        ))),
        None => Ok(()),
    }
}
