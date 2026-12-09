use std::path::Path;

use serde::Serialize;
use serde_json::json;

use super::arguments::WorkspacePruneArgs;
use crate::cli::dispatch::describe_error;
use crate::cli::mcp::protocol::ToolCallOutput;
use crate::cli::workspace::STALE_WORKSPACE;
use crate::repo::{Repo, WorkspacePrune};
use crate::{JayError, JayResult};

pub(super) fn prune_workspaces(args: WorkspacePruneArgs) -> JayResult<ToolCallOutput> {
    let repo = Repo::open(Path::new(&args.repo))?;
    let names = match (args.all, args.names.is_empty()) {
        (true, true) => repo.workspace_prune_candidates()?,
        (false, false) => args.names,
        _ => {
            return Err(JayError::internal("pass either `names` or `all: true`"));
        }
    };
    let mut is_error = false;
    let results: Vec<PruneResult> = names
        .into_iter()
        .map(|name| {
            let outcome = match repo.workspace_prune(&name) {
                Ok(WorkspacePrune::Removed { path, warning }) => PruneOutcome::Removed {
                    path,
                    message: warning,
                },
                Ok(WorkspacePrune::Pending { changes }) => PruneOutcome::KeptPending {
                    pending_changes: changes,
                },
                Ok(WorkspacePrune::Stale) => PruneOutcome::KeptStale {
                    message: STALE_WORKSPACE,
                },
                Err(error) => {
                    is_error = true;
                    PruneOutcome::Error {
                        message: describe_error(&error),
                    }
                }
            };
            PruneResult { name, outcome }
        })
        .collect();
    Ok(ToolCallOutput {
        is_error,
        ..ToolCallOutput::ok_json(&json!({ "results": results }))
    })
}

#[derive(Serialize)]
struct PruneResult {
    name: String,
    #[serde(flatten)]
    outcome: PruneOutcome,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum PruneOutcome {
    Removed {
        path: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
    KeptPending {
        pending_changes: usize,
    },
    KeptStale {
        message: &'static str,
    },
    Error {
        message: String,
    },
}
