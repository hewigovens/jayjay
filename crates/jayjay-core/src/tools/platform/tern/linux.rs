use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use crate::repo::{find_existing_binary, home_dir, is_executable_file, wait_for_stdout};
use crate::tools::launcher::detach_stdio;

pub(super) fn executable() -> Option<PathBuf> {
    home_dir()
        .map(|home| home.join(".local/share/tern/build/tern"))
        .filter(|path| is_executable_file(path))
        .or_else(|| path_executable(find_existing_binary("tern")?.into()))
}

fn path_executable(path: PathBuf) -> Option<PathBuf> {
    // Distro packages can move the bundle resources away from the binary.
    let child = Command::new(&path)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let version = wait_for_stdout(child, Duration::from_secs(1))?;
    version
        .strip_prefix("tern ")?
        .starts_with(|c: char| c.is_ascii_digit())
        .then_some(path)
}

// Linux forwards launches to the active window.
pub(super) fn launch(tern: &Path, cwd: &str, args: Option<&[String]>) -> bool {
    let mut window = Command::new(tern);
    super::configure_window(&mut window, cwd, args);
    let Ok(mut child) = detach_stdio(&mut window).spawn() else {
        return false;
    };
    thread::spawn(move || {
        let _ = child.wait();
    });
    true
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    #[cfg(target_os = "linux")]
    use std::time::Instant;

    use super::*;

    #[test]
    fn path_discovery_distinguishes_the_terminal_without_bundle_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tern");
        for (version, accepted) in [("0.24.3", false), ("tern 1.0.0 (02e75c1)", true)] {
            fs::write(
                &path,
                format!("#!/bin/sh\n[ \"$1\" = --version ] && echo '{version}'\n"),
            )
            .unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            assert_eq!(path_executable(path.clone()).is_some(), accepted);
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn reaps_the_forwarding_process() {
        let dir = tempfile::tempdir().unwrap();
        let pid = dir.path().join("pid");
        let script = dir.path().join("forward.sh");
        fs::write(&script, r#"echo $$ > "$(dirname "$0")/pid""#).unwrap();
        assert!(launch(Path::new("/bin/sh"), script.to_str().unwrap(), None));

        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            if let Ok(text) = fs::read_to_string(&pid)
                && let Ok(id) = text.trim().parse::<u32>()
                && !Path::new("/proc").join(id.to_string()).exists()
            {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("Tern forwarding process did not exit and get reaped");
    }
}
