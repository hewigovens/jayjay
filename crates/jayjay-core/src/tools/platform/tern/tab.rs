use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::thread;

#[cfg(windows)]
use crate::repo::subprocess_command;
use crate::tools::launcher::detach_stdio;

fn run(command: &mut Command, action: &str) {
    match detach_stdio(command).status() {
        Ok(status) if status.success() => {}
        Ok(status) => log::warn!("Could not {action}: {status}"),
        Err(err) => log::warn!("Could not {action}: {err}"),
    }
}

pub(super) fn launch(tern: &Path, cwd: &str, args: Option<&[String]>) -> bool {
    #[cfg(target_os = "macos")]
    let (mut window, cli) = (Command::new(tern), || Command::new(tern));
    #[cfg(windows)]
    let (mut window, cli) = (subprocess_command(tern), || {
        subprocess_command(tern.with_extension("com"))
    });
    super::configure_window(&mut window, cwd, args);
    let mut tab = cli();
    let mut focus = cli();
    tab.args(["new", "tab", "--cwd", cwd]);
    focus.arg("focus");
    #[cfg(target_os = "macos")]
    let mut activate = {
        let mut open = Command::new("/usr/bin/open");
        open.args(["-b", "so.stencil.tern"]);
        open
    };
    #[cfg(windows)]
    let mut activate = {
        // An omitted key reopens every kept window. The empty key selects only the default window.
        let key = std::env::var("TERN_WINDOW_KEY").unwrap_or_default();
        let target = format!("--window={key}");
        tab.arg(&target);
        focus.arg(&target);
        let mut reopen = cli();
        reopen.args(["reopen", &target]);
        reopen
    };
    if let Some(args) = args {
        tab.arg("--").args(args);
    }
    let child = match tab
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(err) => {
            log::warn!("Could not start the Tern CLI: {err}");
            return false;
        }
    };
    thread::spawn(move || {
        let output = match child.wait_with_output() {
            Ok(output) => output,
            Err(err) => {
                log::warn!("Could not read the Tern tab result: {err}");
                return;
            }
        };
        match follow_up(&output) {
            Some(FollowUp::Window) => run(&mut window, "start Tern"),
            Some(FollowUp::ShowTab(id)) => {
                if let Some(id) = id {
                    run(focus.arg(id.to_string()), "focus the Tern tab");
                }
                run(&mut activate, "activate Tern");
            }
            None => {}
        }
    });
    true
}

#[derive(Debug, PartialEq)]
enum FollowUp {
    Window,
    ShowTab(Option<u64>),
}

fn follow_up(output: &Output) -> Option<FollowUp> {
    if output.status.success() {
        // new tab prints its block ID but leaves the previous tab selected.
        let id = match serde_json::from_slice(&output.stdout) {
            Ok(id) => Some(id),
            Err(err) => {
                log::warn!("Could not read the Tern block ID: {err}");
                None
            }
        };
        return Some(FollowUp::ShowTab(id));
    }
    // Retrying an arbitrary tab failure could run the editor twice.
    let error = String::from_utf8_lossy(&output.stderr);
    if error.starts_with("tern new: no Tern is running")
        || error.trim() == "tern new: there is no session"
    {
        Some(FollowUp::Window)
    } else {
        log::warn!(
            "Could not create a Tern tab ({}): {}",
            output.status,
            error.trim()
        );
        None
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::os::unix::process::ExitStatusExt;
    #[cfg(windows)]
    use std::os::windows::process::ExitStatusExt;
    use std::process::ExitStatus;

    use super::*;

    #[test]
    fn only_retry_when_tern_reports_no_running_session() {
        let mut output = Output {
            status: ExitStatus::default(),
            stdout: b"42\r\n".to_vec(),
            stderr: Vec::new(),
        };
        assert_eq!(follow_up(&output), Some(FollowUp::ShowTab(Some(42))));
        output.stdout = b"missing ID".to_vec();
        assert_eq!(follow_up(&output), Some(FollowUp::ShowTab(None)));

        output.status = ExitStatus::from_raw(256);
        for error in [
            "tern new: no Tern is running (socket unavailable)",
            "tern new: there is no session\r\n",
        ] {
            output.stderr = error.into();
            assert_eq!(follow_up(&output), Some(FollowUp::Window));
        }
        output.stderr = b"tern new: timed out".to_vec();
        assert_eq!(follow_up(&output), None);
    }
}
