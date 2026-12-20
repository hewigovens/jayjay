use base64::{Engine, engine::general_purpose::STANDARD};

use super::super::unix::shell_line;

// Tern re-quotes argv for the login shell. Fish interprets backslashes inside single quotes differently from bash.
pub(super) fn command_args(cwd: &str, line: &str) -> [String; 3] {
    let encoded = STANDARD.encode(shell_line(cwd, Some(line)));
    [
        "/bin/bash".into(),
        "-c".into(),
        format!(r#"exec /bin/bash -c "$(echo {encoded} | /usr/bin/base64 -d)""#),
    ]
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::process::Command;

    use super::*;
    use crate::repo::find_existing_binary;

    #[test]
    fn terminal_command_preserves_login_path_and_quoted_arguments() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("Tern's repo");
        fs::create_dir(&dir).unwrap();
        let file = r"a\b' $(false).rs";
        fs::write(dir.join(file), "contents").unwrap();
        let line = shell_words::join(["cat", file]);
        let args = command_args(
            dir.to_str().unwrap(),
            &format!(r#"printf '%s ' "$PATH"; {line}"#),
        );
        let invocation = shell_words::join(args);
        let mut shells = vec![Command::new("/bin/bash")];
        if let Some(fish) = find_existing_binary("fish") {
            let mut fish = Command::new(fish);
            fish.arg("--no-config");
            shells.push(fish);
        }
        for mut shell in shells {
            let output = shell
                .current_dir("/")
                .env("HOME", root.path())
                .env("PATH", "/custom/bin:/usr/bin:/bin")
                .args(["-c", &invocation])
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            assert_eq!(output.stdout, b"/custom/bin:/usr/bin:/bin contents");
        }
    }
}
