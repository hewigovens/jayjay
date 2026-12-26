use crate::external_tools::EXTERNAL_TOOL_USAGE;
use crate::{
    CliCommandOutcome, JAYJAY_CONFIG_COMMAND, JAYJAY_IMPORT_COMMAND, JAYJAY_MCP_COMMAND,
    JAYJAY_REVIEW_COMMAND, JAYJAY_SYMBOL_COMMAND, JAYJAY_TOOL_COMMAND, JAYJAY_WORKSPACE_COMMAND,
    JJ_TOOL_CONFIG, JayError, JayResult,
};

use super::import::ImportCommand;
use super::mcp;
use super::parser::{ParseOutcome, parse, parse_review};
use super::symbol::SymbolCommand;
use super::workspace::WorkspaceCli;

/// Runs app-owned headless commands before either desktop shell initializes its UI. `None` lets the caller continue normal app startup.
pub fn run_app_cli_command(arguments: &[String], version: &str) -> Option<CliCommandOutcome> {
    let first = arguments.first()?;
    if first == "--version" || first == "-v" {
        return Some(CliCommandOutcome::ok(format!("jayjay {version}\n")));
    }
    if first == JAYJAY_CONFIG_COMMAND {
        return Some(if arguments.len() == 1 {
            CliCommandOutcome::ok(JJ_TOOL_CONFIG)
        } else {
            CliCommandOutcome::err("error: usage: jayjay config\n")
        });
    }
    if first == JAYJAY_TOOL_COMMAND {
        return matches!(arguments.get(1).map(String::as_str), Some("-h" | "--help"))
            .then(|| CliCommandOutcome::ok(EXTERNAL_TOOL_USAGE));
    }
    let rest = &arguments[1..];
    match first.as_str() {
        JAYJAY_REVIEW_COMMAND => Some(run(parse_review(rest), |command| command.run())),
        JAYJAY_IMPORT_COMMAND => Some(run(
            parse("jayjay import", rest),
            |command: ImportCommand| command.run(),
        )),
        JAYJAY_MCP_COMMAND => Some(mcp::run_cli(rest, version)),
        JAYJAY_SYMBOL_COMMAND => Some(run(
            parse("jayjay symbol", rest),
            |command: SymbolCommand| command.run(),
        )),
        JAYJAY_WORKSPACE_COMMAND => {
            Some(run(parse("jayjay workspace", rest), |cli: WorkspaceCli| {
                cli.command
                    .ok_or_else(|| JayError::internal("missing workspace subcommand"))?
                    .run()
            }))
        }
        _ => None,
    }
}

fn run<T>(
    parsed: Result<ParseOutcome<T>, String>,
    execute: impl FnOnce(T) -> JayResult<String>,
) -> CliCommandOutcome {
    match parsed {
        Ok(ParseOutcome::Run(command)) => match execute(command) {
            Ok(output) => CliCommandOutcome::ok(output),
            Err(error) => CliCommandOutcome::err(format!("error: {}\n", describe_error(&error))),
        },
        Ok(ParseOutcome::Print(text)) => CliCommandOutcome::ok(text),
        Err(message) => CliCommandOutcome::err(format!("error: {message}\n")),
    }
}

// Stable CLI output, deliberately diverging from JayError's Display in places (no "diff error:" prefix, capitalized "Canceled"); pinned by errors_use_shell_independent_text.
pub(super) fn describe_error(error: &JayError) -> String {
    match error {
        JayError::RepoNotFound { path } => format!("repository not found: {path}"),
        JayError::RevNotFound { rev } => format!("revision not found: {rev}"),
        JayError::DiffSelectionStale { path } => {
            format!("{path}: file changed since the diff was rendered — refresh and retry")
        }
        JayError::ConflictEditorStale { path } => {
            format!("{path}: conflict changed since the editor opened — refresh and retry")
        }
        JayError::FileEditorStale { path } => {
            format!("{path}: file changed since the editor opened — refresh and retry")
        }
        JayError::WorkingCopyStale => "working copy is stale: its change was rewritten outside this workspace — run `jj workspace update-stale` and retry".to_owned(),
        JayError::Review { message }
        | JayError::Diff { message }
        | JayError::Refused { message }
        | JayError::Internal { message } => message.clone(),
        JayError::ConvergePlanStale { .. }
        | JayError::ConvergeBlocked { .. }
        | JayError::ConvergeNotDivergent { .. } => error.to_string(),
        JayError::Canceled => "Canceled".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::args;

    #[test]
    fn non_cli_arguments_fall_through_to_app_startup() {
        assert!(run_app_cli_command(&[], "1.2.3").is_none());
        assert!(run_app_cli_command(&args(&["/some/repo"]), "1.2.3").is_none());
    }

    #[test]
    fn version_flags_print_the_supplied_app_version() {
        for flag in ["--version", "-v"] {
            assert_eq!(
                run_app_cli_command(&args(&[flag]), "1.2.3"),
                Some(CliCommandOutcome::ok("jayjay 1.2.3\n"))
            );
        }
    }

    #[test]
    fn config_prints_paste_ready_jj_configuration() {
        assert_eq!(
            run_app_cli_command(&args(&["config"]), "1.2.3"),
            Some(CliCommandOutcome::ok(JJ_TOOL_CONFIG))
        );
    }

    #[test]
    fn config_rejects_extra_arguments() {
        let outcome = run_app_cli_command(&args(&["config", "extra"]), "1.2.3").expect("handled");
        assert!(outcome.is_error());
        assert_eq!(
            outcome,
            CliCommandOutcome::err("error: usage: jayjay config\n")
        );
    }

    #[test]
    fn tool_help_prints_usage_and_other_tool_arguments_fall_through() {
        for flag in ["-h", "--help"] {
            assert_eq!(
                run_app_cli_command(&args(&["tool", flag]), "1.2.3"),
                Some(CliCommandOutcome::ok(EXTERNAL_TOOL_USAGE))
            );
        }
        for arguments in [&["tool", "diff", "a", "b"][..], &["tool", "diff", "--help"]] {
            assert!(run_app_cli_command(&args(arguments), "1.2.3").is_none());
        }
    }

    #[test]
    fn review_usage_errors_have_stable_output_and_exit_code() {
        assert_eq!(
            run_app_cli_command(&args(&["review"]), "1.2.3"),
            Some(CliCommandOutcome::err("error: missing review subcommand\n"))
        );
        assert_eq!(
            run_app_cli_command(&args(&["review", "bogus"]), "1.2.3"),
            Some(CliCommandOutcome::err(
                "error: unrecognized subcommand 'bogus'\n"
            ))
        );
    }

    #[test]
    fn errors_use_shell_independent_text() {
        assert_eq!(
            describe_error(&JayError::RepoNotFound {
                path: "/tmp/x".to_string()
            }),
            "repository not found: /tmp/x"
        );
        assert_eq!(
            describe_error(&JayError::RevNotFound {
                rev: "abc".to_string()
            }),
            "revision not found: abc"
        );
        assert_eq!(
            describe_error(&JayError::Review {
                message: "not a changed line".to_string()
            }),
            "not a changed line"
        );
        assert_eq!(
            describe_error(&JayError::Diff {
                message: "left side vanished".to_string()
            }),
            "left side vanished"
        );
        assert_eq!(describe_error(&JayError::Canceled), "Canceled");
    }
}
