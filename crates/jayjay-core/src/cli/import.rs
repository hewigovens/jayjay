use std::path::Path;

use clap::Parser;
use serde::{Deserialize, Serialize};

use crate::{JayResult, Repo, SyncToken};

/// Import a GitHub or Tangled pull request or GitLab merge request into a new jj workspace
#[derive(Debug, PartialEq, Parser, Deserialize)]
#[command(disable_version_flag = true)]
#[serde(deny_unknown_fields)]
pub(super) struct ImportCommand {
    /// Pull request or merge request URL
    url: String,

    /// Path to the jj repository (default: current directory)
    #[arg(long, default_value = ".", allow_hyphen_values = true)]
    repo: String,

    /// Workspace name (defaults to pr-<id> for forks or the head bookmark for same-repository requests)
    #[arg(long, allow_hyphen_values = true)]
    name: Option<String>,

    /// Workspace directory, relative to the repository's parent (default: ../<name>)
    #[arg(long, allow_hyphen_values = true)]
    dest: Option<String>,
}

#[derive(Serialize)]
pub(super) struct ImportOutcome {
    pull_request: String,
    workspace_name: String,
    path: String,
    already_existed: bool,
}

impl ImportCommand {
    pub(super) fn import(&self, sync: &SyncToken) -> JayResult<ImportOutcome> {
        let repo = Repo::open(Path::new(&self.repo))?;
        let preview = repo.pull_request_import_preview(&self.url, sync)?;
        let source = &preview.pull_request;
        let pull_request = format!(
            "{}#{}",
            source.base_repo,
            crate::pull_request_identifier(source.number, &source.url)
        );
        if let Some(existing) = preview.existing_workspace {
            return Ok(ImportOutcome {
                pull_request,
                workspace_name: existing.name,
                path: existing.dest,
                already_existed: true,
            });
        }
        let name = self.name.as_deref().unwrap_or(&preview.workspace.name);
        let dest = self
            .dest
            .as_deref()
            .or(self.name.as_deref())
            .unwrap_or(&preview.workspace.dest);
        let path =
            repo.pull_request_import(&self.url, &preview.head_commit_id, name, dest, sync)?;
        Ok(ImportOutcome {
            pull_request,
            workspace_name: name.to_owned(),
            path,
            already_existed: false,
        })
    }

    pub(super) fn run(&self) -> JayResult<String> {
        let ImportOutcome {
            pull_request,
            workspace_name,
            path,
            already_existed,
        } = self.import(&SyncToken::standalone())?;
        Ok(if already_existed {
            format!("{pull_request} is already in workspace {workspace_name}: {path}\n")
        } else {
            format!("Imported {pull_request} into workspace {workspace_name}: {path}\n")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::args;
    use crate::cli::parser::{ParseOutcome, parse};

    fn parse_import(arguments: &[&str]) -> Result<ImportCommand, String> {
        parse("jayjay import", &args(arguments)).map(|outcome| match outcome {
            ParseOutcome::Run(command) => command,
            ParseOutcome::Print(text) => panic!("unexpected print: {text}"),
        })
    }

    #[test]
    fn takes_a_url_with_optional_repo_name_and_destination() {
        assert_eq!(
            parse_import(&["https://github.com/o/r/pull/1"]),
            Ok(ImportCommand {
                url: "https://github.com/o/r/pull/1".to_owned(),
                repo: ".".to_owned(),
                name: None,
                dest: None,
            })
        );
        assert_eq!(
            parse_import(&["u", "--repo", "/tmp/r", "--name", "pr", "--dest", "../pr"]),
            Ok(ImportCommand {
                url: "u".to_owned(),
                repo: "/tmp/r".to_owned(),
                name: Some("pr".to_owned()),
                dest: Some("../pr".to_owned()),
            })
        );
        assert!(
            parse_import(&[])
                .expect_err("missing URL")
                .contains("<URL>")
        );
    }
}
