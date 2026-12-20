use std::sync::Arc;

use async_trait::async_trait;
use jj_frontend::runner::{
    RunnerEvent, RunnerEventHandler, RunnerOptions, WorkspaceOperationRunner,
};
use jj_frontend::workspace_env::{WorkspaceEnvironment, WorkspaceEnvironmentDiagnostics};
use jj_lib::revset::RevsetExtensions;
use jj_lib::working_copy::SnapshotProgress;
use jj_test::{init_jj_repo, run_jj_in};

use super::Repo;
use super::support::{block_on_result, load_workspace_internal};
use crate::types::{JayError, JayResult};

struct Events;

#[async_trait(?Send)]
impl RunnerEventHandler for Events {
    async fn event(
        &mut self,
        _event: RunnerEvent,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        Ok(())
    }

    fn snapshot_progress(&self) -> Option<Box<SnapshotProgress<'_>>> {
        None
    }
}

#[test]
fn jayjay_can_undo_a_description_published_by_the_runner() -> JayResult<()> {
    let temp = init_jj_repo();
    let path = temp.path().join("repo");
    run_jj_in(
        &path,
        &["config", "set", "--repo", "revsets.log", "builtin_log()"],
    );
    let repo = Repo::open(&path)?;
    repo.describe("@", "before")?;
    let workspace = load_workspace_internal(repo.path(), "open")?;
    let settings = workspace.settings();
    let env = WorkspaceEnvironment::new(
        &mut WorkspaceEnvironmentDiagnostics::new(),
        &workspace,
        repo.path(),
        Arc::new(RevsetExtensions::default()),
        repo.fileset_aliases_map(settings)?,
        Repo::revset_aliases_map(settings)?,
    )
    .map_err(JayError::internal)?;
    let options = RunnerOptions {
        ignore_working_copy: false,
        integrate_operation: true,
        ignore_immutable: false,
        transaction_attributes: vec![],
    };
    let mut runner =
        WorkspaceOperationRunner::new(workspace, repo.get_repo(), Arc::new(env), options, true);
    let commit = repo.working_copy_commit(runner.repo())?;
    let mut tx = runner.start_transaction();
    block_on_result("rewrite description", async {
        tx.repo_mut()
            .rewrite_commit(&commit)
            .await
            .set_description("after")
            .write()
            .await
    })?;
    block_on_result(
        "describe",
        runner.finish_transaction(&mut Events, tx, "describe"),
    )?;

    let reopened = Repo::open(&path)?;
    assert_eq!(reopened.log("@")?[0].description.trim(), "after");
    let state = reopened.undo_state();
    assert_eq!(
        reopened.undo(&state.operation_id)?.as_deref(),
        Some("describe")
    );
    assert_eq!(reopened.log("@")?[0].description.trim(), "before");
    Ok(())
}
