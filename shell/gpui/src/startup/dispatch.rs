use std::path::Path;

use clap::Parser;
use jayjay_core::JayResult;
use jayjay_core::app_control::AppControl;

use super::arguments::Arguments;
use super::invocation::Invocation;
use crate::app::config::AppConfig;

pub fn run(arguments: &[String]) -> i32 {
    if let Some(exit_code) = jayjay_core::tools::run_terminal_tool(arguments) {
        return exit_code;
    }
    let arguments = match Arguments::try_parse_from(
        std::iter::once("jayjay").chain(arguments.iter().map(String::as_str)),
    ) {
        Ok(arguments) => arguments,
        Err(error) => {
            let _ = error.print();
            return error.exit_code();
        }
    };
    let invocation = match Invocation::try_from(arguments) {
        Ok(invocation) => invocation,
        Err(error) => {
            eprintln!("error: {error}");
            return 1;
        }
    };
    match invocation {
        Invocation::Command(arguments) => {
            let outcome = jayjay_core::run_app_cli_command(&arguments, env!("CARGO_PKG_VERSION"))
                .expect("startup forwards only shared CLI commands");
            if outcome.is_error() {
                eprint!("{}", outcome.message);
            } else {
                print!("{}", outcome.message);
            }
            outcome.exit_code
        }
        Invocation::Link(link) => {
            match AppControl::new().and_then(|control| control.follow(&link)) {
                Ok(()) => 0,
                Err(error) => {
                    eprintln!("error: {error}");
                    1
                }
            }
        }
        Invocation::Gui(launch) => {
            if let super::GuiLaunch::Repository {
                path,
                foreground: false,
            } = &launch
            {
                if let Some(path) = path
                    && let Ok(control) = AppControl::new()
                {
                    match joins_running_app(path, AppConfig::saved_repo_tabs(), &control) {
                        Ok(true) => return 0,
                        Ok(false) => {}
                        Err(error) => {
                            eprintln!("error: {error}");
                            return 1;
                        }
                    }
                }
                #[cfg(target_os = "linux")]
                {
                    if let Err(error) = super::linux::detach(path.as_deref()) {
                        eprintln!("error: failed to launch JayJay: {error}");
                        return 1;
                    }
                    return 0;
                }
            }
            #[cfg(target_os = "linux")]
            super::linux_graphics::avoid_virgl();
            crate::app::runtime::run(launch);
            0
        }
    }
}

/// With tabs on, a workspace named on the command line joins a running app; any other folder needs a window of its own to offer setting one up.
fn joins_running_app(path: &Path, tabs: bool, control: &AppControl<'_>) -> JayResult<bool> {
    match jayjay_core::enclosing_workspace_root(path) {
        Some(root) if tabs => control.open_in_running(&root.to_string_lossy()),
        _ => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io;
    use std::sync::{Arc, Mutex};

    use jayjay_core::app_control::{ControlServer, Reply, Request, WindowState};

    use super::*;

    fn never_launch(_: &str) -> io::Result<()> {
        panic!("a launch joins a running app or starts this one")
    }

    #[test]
    fn a_named_workspace_joins_a_running_app_only_with_tabs_on() {
        let dir = tempfile::tempdir().unwrap();
        let (workspace, endpoints) = (dir.path().join("work"), dir.path().join("endpoints"));
        fs::create_dir_all(workspace.join(".jj")).unwrap();
        fs::create_dir_all(workspace.join("src")).unwrap();
        fs::create_dir_all(&endpoints).unwrap();
        let followed = Arc::new(Mutex::new(Vec::new()));
        let seen = followed.clone();
        let _app = ControlServer::start_in(&endpoints, move |request| {
            if matches!(request, Request::Selection { repo: Some(_) }) {
                return Reply::Closed;
            }
            if let Request::Follow(link) = request {
                seen.lock().unwrap().push(link.path);
            }
            Reply::Window(WindowState {
                path: String::new(),
                revset: String::new(),
                selected_change_ids: Vec::new(),
                error_message: None,
                notice: None,
                activated_at: 1,
                tabs: true,
            })
        })
        .unwrap();
        let control = AppControl::with_launcher(&endpoints, &never_launch);
        let joins = |path: &Path, tabs| joins_running_app(path, tabs, &control).unwrap();

        assert!(!joins(&workspace.join("src"), false));
        assert!(!joins(&endpoints, true));
        assert!(followed.lock().unwrap().is_empty());

        assert!(joins(&workspace.join("src"), true));
        let root = dunce::canonicalize(&workspace).unwrap();
        assert_eq!(*followed.lock().unwrap(), [root.to_string_lossy()]);
    }
}
