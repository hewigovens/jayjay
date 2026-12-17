use std::error::Error;
use std::fmt::Display;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use futures::StreamExt as _;
use jj_lib::hex_util::encode_reverse_hex;
use jj_lib::object_id::ObjectId;
use jj_lib::op_store::OperationId;
use jj_lib::op_walk;
use jj_lib::repo::{ReadonlyRepo, Repo as JjRepo};
use jj_lib::store_factories::StoreLoadError;
use jj_lib::workspace::{
    DefaultWorkspaceLoaderFactory, Workspace, WorkspaceLoadError, WorkspaceLoaderFactory as _,
};

use super::config::ConfigEnv;
use super::workspace_path::is_server_repo;
use crate::types::*;

/// Shell worker threads (Swift's cooperative pool, GCD) give Rust 512 KiB of stack, which jj-lib's merge and rebase futures overflow; work entered with less than the red zone left moves to a grown stack, while the CLI's main thread pays nothing. Growing maps a fresh 32 MiB stack each time, so wrap a loop of `block_on` calls in one `on_worker_stack` rather than paying that per item.
const WORKER_STACK_RED_ZONE: usize = 4 << 20;
const GROWN_STACK_SIZE: usize = 32 << 20;

pub(crate) const GIT_IMPORT_EXPORT_LOCK: &str = "git_import_export.lock";

/// The locks jj takes inside the repository directory.
const REPO_LOCK_FILES: [&str; 4] = [
    GIT_IMPORT_EXPORT_LOCK,
    "op_heads/heads/lock",
    "store/extra/lock",
    "workspace_store/index.lock",
];

pub(crate) fn on_worker_stack<R>(work: impl FnOnce() -> R) -> R {
    stacker::maybe_grow(WORKER_STACK_RED_ZONE, GROWN_STACK_SIZE, work)
}

pub(crate) fn block_on<F: Future>(future: F) -> F::Output {
    on_worker_stack(|| pollster::block_on(future))
}

pub(crate) fn block_on_result<T, E, F>(context: &str, future: F) -> JayResult<T>
where
    E: Display,
    F: Future<Output = Result<T, E>>,
{
    block_on(future).map_err(|e| JayError::Internal {
        message: format!("{context}: {e}"),
    })
}

pub(crate) fn canonicalize(path: &Path) -> PathBuf {
    dunce::canonicalize(path).unwrap_or_else(|_| path.to_owned())
}

pub(crate) fn load_workspace_internal(path: &Path, context: &str) -> JayResult<Workspace> {
    load_workspace(path).map_err(|error| JayError::Internal {
        message: format!("{context}: {error}"),
    })
}

pub(crate) fn load_workspace(path: &Path) -> Result<Workspace, String> {
    let loader = DefaultWorkspaceLoaderFactory
        .create(path)
        .map_err(error_chain)?;
    if is_server_repo(loader.repo_path()) {
        return Err(if cfg!(feature = "jj-server") {
            jayjay_i18n::repo::server_action_unavailable()
        } else {
            jayjay_i18n::repo::server_build_unavailable()
        });
    }
    let wc_lock = loader
        .workspace_root()
        .join(".jj/working_copy/working_copy.lock");
    let repo_locks = REPO_LOCK_FILES.map(|lock| loader.repo_path().join(lock));
    for lock in repo_locks.iter().chain([&wc_lock]) {
        refuse_symlinked_lock(lock)?;
    }
    let settings = ConfigEnv::from_environment()
        .settings_for_workspace(loader.as_ref())
        .map_err(|error| error.to_string())?;
    let store_factories = jj_lib::default_backend_factories::default_backend_factories();
    let wc_factories = jj_lib::default_backend_factories::default_working_copy_factories();
    loader
        .load(&settings, &store_factories, &wc_factories)
        .map_err(error_chain)
}

/// A commit checked out with Git can plant a symlink under `.jj`, and taking a lock through it would reach outside the repository.
pub(crate) fn refuse_symlinked_lock(path: &Path) -> Result<(), String> {
    if path.is_symlink() {
        return Err(format!("{} is a symlink; remove it", path.display()));
    }
    Ok(())
}

fn error_chain(error: WorkspaceLoadError) -> String {
    if let WorkspaceLoadError::StoreLoadError(StoreLoadError::UnsupportedType {
        store,
        store_type,
    }) = &error
    {
        return jayjay_i18n::repo::unsupported_backend(store_type, store);
    }
    let mut message = error.to_string();
    let mut source = error.source();
    while let Some(err) = source {
        message.push_str(": ");
        message.push_str(&err.to_string());
        source = err.source();
    }
    message
}

pub(crate) fn load_repo_at_head(
    workspace: &Workspace,
    context: &str,
) -> JayResult<Arc<ReadonlyRepo>> {
    block_on_result(context, workspace.load_at_head())
}

/// True when `ancestor` is `descendant`'s operation or one of its ancestors.
/// Lets `set_repo` reject a stale candidate that would roll the view backwards.
pub(crate) fn op_is_ancestor_of(
    descendant: &Arc<ReadonlyRepo>,
    ancestor: &OperationId,
) -> JayResult<bool> {
    if descendant.op_id() == ancestor {
        return Ok(true);
    }
    let head = descendant.operation().clone();
    let ancestors = op_walk::walk_ancestors(std::slice::from_ref(&head));
    futures::pin_mut!(ancestors);
    block_on(async {
        while let Some(op) = ancestors.next().await {
            let op = op.map_err(|e| JayError::Internal {
                message: format!("walk operation ancestors: {e}"),
            })?;
            if op.id() == ancestor {
                return Ok(true);
            }
        }
        Ok(false)
    })
}

pub(crate) fn short_change_id(repo: &dyn JjRepo, commit: &jj_lib::commit::Commit) -> ShortId {
    let change_id = encode_reverse_hex(commit.change_id().as_bytes());
    let short_len = block_on(repo.shortest_unique_change_id_prefix_len(commit.change_id()))
        .unwrap_or(change_id.len()) as u32;
    ShortId::new(change_id, short_len)
}

pub(crate) fn short_commit_id(repo: &dyn JjRepo, commit: &jj_lib::commit::Commit) -> ShortId {
    let commit_id = commit.id().hex();
    let short_len = block_on(
        repo.index()
            .shortest_unique_commit_id_prefix_len(commit.id()),
    )
    .unwrap_or(commit_id.len()) as u32;
    ShortId::new(commit_id, short_len)
}

/// Deterministic for a given state, so a preview and the action that follows pick the same name.
pub(crate) fn unique_name(base: &str, mut is_taken: impl FnMut(&str) -> bool) -> String {
    if !is_taken(base) {
        return base.to_owned();
    }
    (2..)
        .map(|i| format!("{base}-{i}"))
        .find(|candidate| !is_taken(candidate))
        .expect("an unbounded range always yields a free name")
}

#[cfg(test)]
mod tests {
    use super::unique_name;

    #[test]
    fn unique_name_skips_taken_suffixes() {
        assert_eq!(unique_name("topic", |_| false), "topic");
        assert_eq!(
            unique_name("topic", |name| ["topic", "topic-2"].contains(&name)),
            "topic-3"
        );
    }
}
