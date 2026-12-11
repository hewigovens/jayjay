use std::fmt::Write as _;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use clap::{Parser, Subcommand};

use super::dispatch::describe_error;
use crate::repo::{Repo, WorkspacePrune};
use crate::{JayError, JayResult};

pub(super) const STALE_WORKSPACE: &str =
    "working copy is stale; run `jj workspace update-stale` there first";

#[derive(Parser)]
#[command(disable_version_flag = true)]
pub(super) struct WorkspaceCli {
    #[command(subcommand)]
    pub(super) command: Option<WorkspaceCommand>,
}

#[derive(Subcommand)]
pub(super) enum WorkspaceCommand {
    /// Add a workspace named NAME at ../NAME
    Add {
        name: String,

        /// Revision the new working copy starts on
        #[arg(short, long, default_value = "trunk()", allow_hyphen_values = true)]
        revision: String,

        /// Path to the jj repository (default: current directory)
        #[arg(long, default_value = ".", allow_hyphen_values = true)]
        repo: String,
    },
    /// Forget and delete workspaces whose changes are all in trunk(); keep any with pending work
    Prune {
        /// Workspaces to prune
        #[arg(required_unless_present = "all", conflicts_with = "all")]
        names: Vec<String>,

        /// Prune every workspace except the current one
        #[arg(long)]
        all: bool,

        /// Path to the jj repository (default: current directory)
        #[arg(long, default_value = ".", allow_hyphen_values = true)]
        repo: String,
    },
    /// Print the root of each workspace with a working-copy file written at or after --since
    Changed {
        /// Unix time in milliseconds
        #[arg(long, value_parser = unix_millis)]
        since: SystemTime,

        /// Path to the jj repository (default: current directory)
        #[arg(long, default_value = ".", allow_hyphen_values = true)]
        repo: String,
    },
}

impl WorkspaceCommand {
    pub(super) fn run(&self) -> JayResult<String> {
        match self {
            Self::Add {
                name,
                revision,
                repo,
            } => {
                let dest = Repo::open(Path::new(repo))?.workspace_add_sibling(name, revision)?;
                Ok(format!("Added workspace {name}: {dest}\n"))
            }
            Self::Prune { names, all, repo } => {
                let repo = Repo::open(Path::new(repo))?;
                let names = if *all {
                    repo.workspace_prune_candidates()?
                } else {
                    names.clone()
                };
                let mut output = String::new();
                let mut failed = false;
                for name in &names {
                    let line = match repo.workspace_prune(name) {
                        Ok(WorkspacePrune::Removed {
                            path,
                            warning: None,
                        }) => {
                            format!("Removed {name}: {path}")
                        }
                        Ok(WorkspacePrune::Removed {
                            warning: Some(warning),
                            ..
                        }) => warning,
                        Ok(WorkspacePrune::Pending { changes }) => {
                            format!("Kept {name}: {changes} change(s) not in trunk()")
                        }
                        Ok(WorkspacePrune::Stale) => format!("Kept {name}: {STALE_WORKSPACE}"),
                        Err(error) => {
                            failed = true;
                            format!("Skipped {name}: {}", describe_error(&error))
                        }
                    };
                    let _ = writeln!(output, "{line}");
                }
                if failed {
                    return Err(JayError::internal(output.trim_end()));
                }
                Ok(output)
            }
            Self::Changed { since, repo } => {
                // jj resolves recorded roots against the store path it was opened through; open canonically to print jj's spelling.
                let repo = dunce::canonicalize(repo).unwrap_or_else(|_| repo.into());
                let repo = Repo::open_at_single_op_head(&repo)?.ok_or_else(|| {
                    JayError::internal(
                        "concurrent operations are not reconciled yet; run any jj command, then retry",
                    )
                })?;
                let roots = repo.workspaces_written_since(*since);
                Ok(roots.iter().map(|root| format!("{root}\n")).collect())
            }
        }
    }
}

fn unix_millis(value: &str) -> Result<SystemTime, String> {
    let millis = value.parse().map_err(|error| format!("{error}"))?;
    UNIX_EPOCH
        .checked_add(Duration::from_millis(millis))
        .ok_or_else(|| "out of range".to_owned())
}
