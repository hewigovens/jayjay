use std::path::Path;
use std::process::Command;

use crate::{JayError, JayResult};

const SCRIPT: &str = include_str!("scripting.js");

pub(super) fn app_open_repo(
    path: &str,
    revset: Option<&str>,
    change: Option<&str>,
    file: Option<&str>,
) -> JayResult<String> {
    run(
        "open",
        &[
            path,
            revset.unwrap_or_default(),
            change.unwrap_or_default(),
            file.unwrap_or_default(),
        ],
    )
}

pub(super) fn app_select_change(
    change: &str,
    repo: Option<&str>,
    revset: Option<&str>,
) -> JayResult<String> {
    run(
        "select",
        &[change, repo.unwrap_or_default(), revset.unwrap_or_default()],
    )
}

pub(super) fn app_show_file(file: &str, repo: Option<&str>) -> JayResult<String> {
    run("show", &[file, repo.unwrap_or_default()])
}

pub(super) fn app_get_selection(repo: Option<&str>) -> JayResult<String> {
    run("selection", &[repo.unwrap_or_default()])
}

pub(super) fn app_show_overview(
    repo: &str,
    filter: &str,
    change: Option<&str>,
) -> JayResult<String> {
    run("overview", &[repo, filter, change.unwrap_or_default()])
}

fn run(command: &str, args: &[&str]) -> JayResult<String> {
    let exe = std::env::current_exe().ok();
    let output = Command::new("/usr/bin/osascript")
        .args(["-l", "JavaScript", "-e", SCRIPT, "--", command])
        .arg(app_target(exe.as_deref()))
        .args(args)
        .output()
        .map_err(|error| JayError::internal(format!("failed to run osascript: {error}")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(JayError::internal(if stderr.is_empty() {
            format!("osascript exited with {}", output.status)
        } else {
            stderr
        }));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_end()
        .to_owned())
}

// Scripts the bundle serving this process, since the name alone reaches whichever copy LaunchServices picks.
fn app_target(exe: Option<&Path>) -> &Path {
    exe.and_then(|exe| exe.ancestors().nth(3))
        .filter(|bundle| {
            bundle
                .extension()
                .is_some_and(|extension| extension == "app")
        })
        .unwrap_or(Path::new("JayJay"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_the_serving_bundle_and_falls_back_to_the_app_name() {
        let bundle = Path::new("/Apps/JayJay.app");
        assert_eq!(
            app_target(Some(&bundle.join("Contents/MacOS/JayJay"))),
            bundle
        );
        assert_eq!(
            app_target(Some(Path::new("/repo/target/debug/jayjay"))),
            Path::new("JayJay")
        );
    }
}
