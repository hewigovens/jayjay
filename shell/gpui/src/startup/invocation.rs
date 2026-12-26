use std::path::PathBuf;

use jayjay_core::app_control::RepositoryLink;
use jayjay_core::external_tools::{ExternalToolInvocation, parse_external_tool_invocation};
use jayjay_core::{
    JAYJAY_CONFIG_COMMAND, JAYJAY_IMPORT_COMMAND, JAYJAY_MCP_COMMAND, JAYJAY_REVIEW_COMMAND,
    JAYJAY_SYMBOL_COMMAND, JAYJAY_TOOL_COMMAND, JAYJAY_WORKSPACE_COMMAND, JayResult,
};
use url::Url;

use super::arguments::{Arguments, Command};

#[derive(Debug, PartialEq)]
pub(crate) enum GuiLaunch {
    Repository {
        path: Option<PathBuf>,
        foreground: bool,
    },
    ExternalTool(ExternalToolInvocation),
}

#[derive(Debug, PartialEq)]
pub(super) enum Invocation {
    Command(Vec<String>),
    Link(RepositoryLink),
    Gui(GuiLaunch),
}

impl TryFrom<Arguments> for Invocation {
    type Error = jayjay_core::JayError;

    fn try_from(arguments: Arguments) -> JayResult<Self> {
        let forwarded = if let Some(command) = arguments.command {
            let (name, mut forwarded) = match command {
                Command::Config(args) => (JAYJAY_CONFIG_COMMAND, args.arguments),
                Command::Review(args) => (JAYJAY_REVIEW_COMMAND, args.arguments),
                Command::Import(args) => (JAYJAY_IMPORT_COMMAND, args.arguments),
                Command::Mcp(args) => (JAYJAY_MCP_COMMAND, args.arguments),
                Command::Symbol(args) => (JAYJAY_SYMBOL_COMMAND, args.arguments),
                Command::Workspace(args) => (JAYJAY_WORKSPACE_COMMAND, args.arguments),
                Command::Tool(args) => (JAYJAY_TOOL_COMMAND, args.arguments),
            };
            forwarded.insert(0, name.to_owned());
            if name != JAYJAY_TOOL_COMMAND {
                return Ok(Self::Command(forwarded));
            }
            forwarded
        } else if arguments.paths.len() == 2 {
            arguments.paths.into_iter().map(local_path).collect()
        } else {
            let argument = arguments.paths.into_iter().next();
            if let Some(link) = argument.as_deref().and_then(RepositoryLink::parse) {
                return Ok(Self::Link(link));
            }
            return Ok(Self::Gui(GuiLaunch::Repository {
                path: arguments
                    .repo
                    .or_else(|| argument.map(local_path).map(PathBuf::from)),
                foreground: arguments.foreground,
            }));
        };
        parse_external_tool_invocation(&forwarded).map(|invocation| {
            Self::Gui(GuiLaunch::ExternalTool(
                invocation.expect("tool or two paths select an external session"),
            ))
        })
    }
}

/// A desktop launcher hands over what is dropped on it as `file://` URLs.
fn local_path(argument: String) -> String {
    let path = argument.starts_with("file://").then(|| {
        let path = Url::parse(&argument).ok()?.to_file_path().ok()?;
        path.into_os_string().into_string().ok()
    });
    path.flatten().unwrap_or(argument)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn parse(args: &[&str]) -> Invocation {
        let arguments =
            Arguments::try_parse_from(std::iter::once("jayjay").chain(args.iter().copied()))
                .unwrap();
        Invocation::try_from(arguments).unwrap()
    }

    #[test]
    fn repository_options_produce_a_path_and_launch_policy() {
        for args in [&[][..], &["."], &["--repo", "."]] {
            let Invocation::Gui(request) = parse(args) else {
                panic!("expected GUI")
            };
            assert_eq!(
                request,
                GuiLaunch::Repository {
                    path: (!args.is_empty()).then(|| PathBuf::from(".")),
                    foreground: false
                }
            );
        }
        let Invocation::Gui(request) = parse(&["--foreground", "--", "--help"]) else {
            panic!("expected GUI")
        };
        assert_eq!(
            request,
            GuiLaunch::Repository {
                path: Some(PathBuf::from("--help")),
                foreground: true
            }
        );
    }

    #[test]
    fn an_open_link_is_followed_and_file_urls_open_their_paths() {
        assert_eq!(
            parse(&["--", "jayjay://open?path=%2Fwork%2Frepo&change=%40-"]),
            Invocation::Link(RepositoryLink {
                path: "/work/repo".to_owned(),
                revset: None,
                change: Some("@-".to_owned()),
                file: None,
            })
        );
        let folder = std::env::temp_dir().join("my repo");
        let other = std::env::temp_dir().join("other repo");
        let [url, other_url] = [&folder, &other].map(|path| Url::from_file_path(path).unwrap());
        assert_eq!(
            parse(&[url.as_str(), other_url.as_str()]),
            parse(&[folder.to_str().unwrap(), other.to_str().unwrap()])
        );
        assert_eq!(
            parse(&[url.as_str()]),
            Invocation::Gui(GuiLaunch::Repository {
                path: Some(folder),
                foreground: false
            })
        );
    }

    #[test]
    fn explicit_and_two_path_external_tools_stay_in_the_foreground() {
        for args in [
            &["tool", "merge", "left", "base", "right", "output"][..],
            &["--foreground", "left", "right"],
        ] {
            let Invocation::Gui(request) = parse(args) else {
                panic!("expected GUI")
            };
            assert!(matches!(request, GuiLaunch::ExternalTool(_)));
        }
    }

    #[test]
    fn shared_commands_keep_their_arguments() {
        for args in [
            &["review", "notes", "--repo", ".", "--format", "json"][..],
            &["import", "https://github.com/o/r/pull/1", "--name", "pr-1"],
            &["mcp"],
            &["mcp", "extra"],
            &["config", "extra"],
        ] {
            assert_eq!(
                parse(args),
                Invocation::Command(args.iter().map(|arg| (*arg).to_owned()).collect())
            );
        }
    }
}
