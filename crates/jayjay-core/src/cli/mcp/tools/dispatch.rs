use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use serde::Deserialize;
use serde_json::{Value, json};

#[cfg(target_os = "macos")]
use super::arguments::AppShowOverviewArgs;
use super::arguments::{
    AppOpenRepoArgs, AppSelectChangeArgs, AppShowFileArgs, OptionalRepoArg, RepoArg,
    ReviewAddNoteArgs, ReviewMarkArgs, ReviewNotesArgs, ReviewResolveNoteArgs, ReviewStatusArgs,
    ReviewUnmarkArgs, WorkspaceAddArgs,
};
use super::overview::overview_lanes;
use super::prune::prune_workspaces;
use crate::cli::dispatch::describe_error;
use crate::cli::import::ImportCommand;
#[cfg(not(target_os = "macos"))]
use crate::cli::mcp::control::{navigate, selection};
use crate::cli::mcp::protocol::ToolCallOutput;
#[cfg(target_os = "macos")]
use crate::cli::mcp::scripting::{navigate, selection, show_overview};
use crate::repo::Repo;
use crate::{
    JayResult, ReviewOutputFormat, SyncToken, add_review_note, mark_review_file,
    resolve_review_note, review_notes_output, review_status_output, unmark_review_files,
};

/// None when no tool has that name.
pub(crate) fn call_tool(name: &str, arguments: Value, sync: &SyncToken) -> Option<ToolCallOutput> {
    catch_unwind(AssertUnwindSafe(|| call_tool_inner(name, arguments, sync))).unwrap_or_else(
        |payload| {
            let message = payload
                .downcast_ref::<&str>()
                .copied()
                .map(str::to_owned)
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "internal panic".to_owned());
            Some(ToolCallOutput::error(format!("internal error: {message}")))
        },
    )
}

fn call_tool_inner(name: &str, arguments: Value, sync: &SyncToken) -> Option<ToolCallOutput> {
    let arguments = if arguments.is_null() {
        json!({})
    } else {
        arguments
    };
    Some(match name {
        "review_status" => run_typed(arguments, |args: ReviewStatusArgs| {
            review_status_output(
                Path::new(&args.repo),
                &args.revision,
                ReviewOutputFormat::Json,
            )
            .map(ToolCallOutput::ok_text)
        }),
        "review_notes" => run_typed(arguments, |args: ReviewNotesArgs| {
            review_notes_output(
                Path::new(&args.repo),
                &args.revision,
                ReviewOutputFormat::Json,
                args.include_resolved,
            )
            .map(ToolCallOutput::ok_text)
        }),
        "review_add_note" => run_typed(arguments, |args: ReviewAddNoteArgs| {
            add_review_note(
                Path::new(&args.repo),
                &args.revision,
                &args.file,
                args.line,
                args.side.into(),
                &args.message,
            )
            .map(ToolCallOutput::ok_text)
        }),
        "review_resolve_note" => run_typed(arguments, |args: ReviewResolveNoteArgs| {
            resolve_review_note(Path::new(&args.repo), &args.revision, &args.id)
                .map(ToolCallOutput::ok_text)
        }),
        "review_mark" => run_typed(arguments, |args: ReviewMarkArgs| {
            mark_review_file(
                Path::new(&args.repo),
                &args.revision,
                &args.file,
                args.line,
                args.side.into(),
                &args.expected_commit,
            )
            .map(ToolCallOutput::ok_text)
        }),
        "review_unmark" => run_typed(arguments, |args: ReviewUnmarkArgs| {
            unmark_review_files(Path::new(&args.repo), &args.revision, args.file.as_deref())
                .map(ToolCallOutput::ok_text)
        }),
        "workspace_list" => run_typed(arguments, |args: RepoArg| {
            let repo = Repo::open(Path::new(&args.repo))?;
            let workspaces = repo.workspace_list()?;
            Ok(ToolCallOutput::ok_json(
                &json!({ "workspaces": workspaces }),
            ))
        }),
        "overview" => run_typed(arguments, overview_lanes),
        "workspace_add" => run_typed(arguments, |args: WorkspaceAddArgs| {
            let path = Repo::open(Path::new(&args.repo))?
                .workspace_add_sibling(&args.name, &args.revision)?;
            Ok(ToolCallOutput::ok_json(&json!({
                "name": args.name,
                "path": path,
                "revision": args.revision,
            })))
        }),
        "workspace_prune" => run_typed(arguments, prune_workspaces),
        "import_pull_request" => run_typed(arguments, |command: ImportCommand| {
            command
                .import(sync)
                .map(|outcome| ToolCallOutput::ok_json(&outcome))
        }),
        "app_open_repo" => run_typed(arguments, |args: AppOpenRepoArgs| {
            navigate(
                Some(&args.path),
                args.revset.as_deref(),
                args.change.as_deref(),
                args.file.as_deref(),
            )
            .map(ToolCallOutput::ok_text)
        }),
        "app_select_change" => run_typed(arguments, |args: AppSelectChangeArgs| {
            navigate(
                args.repo.as_deref(),
                args.revset.as_deref(),
                Some(&args.change),
                None,
            )
            .map(ToolCallOutput::ok_text)
        }),
        "app_show_file" => run_typed(arguments, |args: AppShowFileArgs| {
            navigate(args.repo.as_deref(), None, None, Some(&args.file))
                .map(ToolCallOutput::ok_text)
        }),
        "app_get_selection" => run_typed(arguments, |args: OptionalRepoArg| {
            selection(args.repo.as_deref()).map(ToolCallOutput::ok_text)
        }),
        #[cfg(target_os = "macos")]
        "app_show_overview" => run_typed(arguments, |args: AppShowOverviewArgs| {
            show_overview(&args.repo, &args.filter, args.change.as_deref())
                .map(ToolCallOutput::ok_text)
        }),
        _ => return None,
    })
}

fn run_typed<A, F>(arguments: Value, execute: F) -> ToolCallOutput
where
    A: for<'de> Deserialize<'de>,
    F: FnOnce(A) -> JayResult<ToolCallOutput>,
{
    let args: A = match serde_json::from_value(arguments) {
        Ok(args) => args,
        Err(error) => return ToolCallOutput::error(format!("invalid arguments: {error}")),
    };
    match execute(args) {
        Ok(output) => output,
        Err(error) => ToolCallOutput::error(describe_error(&error)),
    }
}
