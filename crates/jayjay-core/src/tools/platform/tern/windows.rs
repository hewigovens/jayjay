use std::env;
use std::fs;
use std::path::PathBuf;

use super::super::powershell;
use crate::repo::platform::system32;
use crate::repo::{find_existing_binary, is_executable_file};

pub(super) fn executable() -> Option<PathBuf> {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(r"Programs\Tern\tern.exe"))
        .filter(|path| is_executable_file(path))
        .or_else(|| {
            let path = fs::canonicalize(find_existing_binary("tern.exe")?).ok()?;
            path.with_extension("com").is_file().then_some(path)
        })
}

// Tern quotes backslashes, turning the executable into a string literal in PowerShell.
pub(super) fn command_args(cwd: &str, line: &str) -> [String; 5] {
    [
        system32()
            .join("WindowsPowerShell/v1.0/powershell.exe")
            .to_string_lossy()
            .replace('\\', "/"),
        "-NoLogo".into(),
        "-NoProfile".into(),
        "-EncodedCommand".into(),
        powershell::terminal_payload(cwd, Some(line)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repo::subprocess_command;

    #[test]
    fn powershell_runs_tern_quoted_editor_command_in_repo() {
        let root = tempfile::tempdir().unwrap();
        let repo = root.path().join("Tern's repo");
        fs::create_dir(&repo).unwrap();
        let args = command_args(
            repo.to_str().unwrap(),
            "Set-Content -LiteralPath marker -Value ok",
        );
        let output = subprocess_command(system32().join(r"WindowsPowerShell\v1.0\powershell.exe"))
            .args(["-NoProfile", "-Command", &shell_words::join(args)])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(repo.join("marker").exists());
    }
}
