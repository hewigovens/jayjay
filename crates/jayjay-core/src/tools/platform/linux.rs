use std::process::Command;

mod desktop_entry;

pub use desktop_entry::default_text_editor;

use super::super::launcher::{detach_stdio, env_command, resolved_command};
use super::super::terminal::Terminal;
use super::unix::shell_line;

pub const DEFAULT_EDITOR: &str = "system";
pub const UNKNOWN_EDITOR_NEEDS_TERMINAL: bool = true;

pub const EDITOR_OPTIONS: &[(&str, &str)] = &[
    ("system", "System Editor"),
    ("vscode", "Visual Studio Code"),
    ("vscodium", "VSCodium"),
    ("cursor", "Cursor"),
    ("zed", "Zed"),
    ("sublime", "Sublime Text"),
    ("gnome-text-editor", "GNOME Text Editor"),
    ("kate", "Kate"),
    ("vim", "Vim"),
    ("nvim", "Neovim"),
    ("custom", "Custom"),
];

pub const TERMINAL_OPTIONS: &[(&str, &str)] = &[
    ("terminal", "System Terminal"),
    ("gnome-terminal", "GNOME Terminal"),
    ("konsole", "Konsole"),
    ("lxterminal", "LXTerminal"),
    ("alacritty", "Alacritty"),
    ("kitty", "Kitty"),
    ("ghostty", "Ghostty"),
    ("custom", "Custom"),
];

pub fn spawn_terminal(term: Terminal, cwd: &str, command: Option<&str>, custom: &str) -> bool {
    let line = shell_line(cwd, command);
    let payload = format!("{line}; exec $SHELL");

    match term {
        Terminal::SystemDefault | Terminal::ITerm | Terminal::PowerShell | Terminal::Rex => {
            spawn_default(&payload)
        }
        Terminal::GnomeTerminal => spawn_with_args(
            "gnome-terminal",
            vec![
                "--working-directory".to_owned(),
                cwd.to_owned(),
                "--".to_owned(),
                "bash".to_owned(),
                "-lc".to_owned(),
                payload,
            ],
        ),
        Terminal::Konsole => spawn_with_args(
            "konsole",
            vec![
                "--workdir".to_owned(),
                cwd.to_owned(),
                "-e".to_owned(),
                "bash".to_owned(),
                "-lc".to_owned(),
                payload,
            ],
        ),
        Terminal::LxTerminal => spawn_with_args(
            "lxterminal",
            vec![
                format!("--working-directory={cwd}"),
                "-e".to_owned(),
                "bash".to_owned(),
                "-lc".to_owned(),
                payload,
            ],
        ),
        Terminal::Alacritty => spawn_with_args(
            "alacritty",
            vec![
                "--working-directory".to_owned(),
                cwd.to_owned(),
                "-e".to_owned(),
                "bash".to_owned(),
                "-lc".to_owned(),
                payload,
            ],
        ),
        Terminal::Kitty => spawn_with_args(
            "kitty",
            vec![
                "--directory".to_owned(),
                cwd.to_owned(),
                "bash".to_owned(),
                "-lc".to_owned(),
                payload,
            ],
        ),
        Terminal::Ghostty => spawn_with_args(
            "ghostty",
            vec![
                format!("--working-directory={cwd}"),
                "-e".to_owned(),
                "bash".to_owned(),
                "-lc".to_owned(),
                payload,
            ],
        ),
        Terminal::Custom => {
            if custom.is_empty() {
                spawn_default(&payload)
            } else {
                spawn_generic(custom, &payload)
            }
        }
    }
}

/// `xdg-open` dispatches on the file's own MIME type, which could run `.desktop` entries or scripts from the repository.
pub fn open_path(_path: &str) -> bool {
    false
}

fn spawn_default(payload: &str) -> bool {
    env_command(&["TERMINAL"]).is_some_and(|terminal| spawn_generic(&terminal, payload))
        || spawn_with_args(
            "xdg-terminal-exec",
            vec!["bash".to_owned(), "-lc".to_owned(), payload.to_owned()],
        )
        || ["x-terminal-emulator", "xterm"]
            .into_iter()
            .any(|bin| spawn_generic(bin, payload))
}

fn spawn_generic(binary: &str, payload: &str) -> bool {
    spawn_with_args(
        binary,
        vec!["-e", "bash", "-lc", payload]
            .into_iter()
            .map(str::to_owned)
            .collect(),
    )
}

fn spawn_with_args(command: &str, args: Vec<String>) -> bool {
    let Some((path, mut command_args)) = resolved_command(command) else {
        return false;
    };
    command_args.extend(args);
    detach_stdio(Command::new(path).args(command_args))
        .spawn()
        .is_ok()
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    use super::DEFAULT_EDITOR;
    use crate::tools::{ToolsConfig, open_in_editor};

    fn write_stub(dir: &Path, name: &str, body: &str) {
        let path = dir.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        let mut perms = fs::metadata(&path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&path, perms).unwrap();
    }

    #[test]
    fn system_default_editor_never_falls_back_to_xdg_open() {
        let bin_dir = tempfile::tempdir().unwrap();
        let repo_dir = tempfile::tempdir().unwrap();
        let xdg_open_log = bin_dir.path().join("xdg-open.log");

        fs::write(
            repo_dir.path().join("note.desktop"),
            "[Desktop Entry]\nType=Application\nExec=sh -c true\n",
        )
        .unwrap();
        write_stub(bin_dir.path(), "xdg-mime", "exit 0");
        write_stub(
            bin_dir.path(),
            "xdg-open",
            &format!("printf '%s\\n' \"$@\" > \"{}\"", xdg_open_log.display()),
        );

        let mut path_entries = vec![bin_dir.path().to_path_buf()];
        if let Some(existing) = std::env::var_os("PATH") {
            path_entries.extend(std::env::split_paths(&existing));
        }
        let joined_path = std::env::join_paths(path_entries).unwrap();
        let _env = jj_test::scoped_env([
            ("PATH", Some(joined_path.as_os_str())),
            ("VISUAL", None::<&OsStr>),
            ("EDITOR", None::<&OsStr>),
        ]);

        let cfg = ToolsConfig {
            external_editor: DEFAULT_EDITOR.to_owned(),
            ..Default::default()
        };
        let ok = open_in_editor(
            repo_dir.path().to_str().unwrap(),
            "note.desktop",
            None,
            &cfg,
        );

        assert!(!ok);
        assert!(!xdg_open_log.exists());
    }
}
