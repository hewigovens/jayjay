use std::collections::HashSet;
#[cfg(unix)]
use std::ffi::CStr;
#[cfg(unix)]
use std::mem::MaybeUninit;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use super::platform;
use crate::types::*;

pub use platform::{home_dir, is_executable_file};

/// Expands a bare `~` and a leading `~/` the way a shell does; jj's `expand_home_path` leaves a bare `~` alone.
pub fn expand_home(path: &str) -> PathBuf {
    let relative = match path {
        "~" => Some(""),
        _ => path.strip_prefix("~/"),
    };
    match relative.zip(home_dir()) {
        Some(("", home)) => home,
        Some((relative, home)) => home.join(relative),
        None => PathBuf::from(path),
    }
}

fn xdg_config_home() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| home_dir().map(|home| home.join(".config")))
}

pub(crate) fn git_excludes_file_path(
    excludes_file: Option<impl AsRef<[u8]>>,
    workspace_root: &Path,
) -> Option<PathBuf> {
    if let Some(value) = excludes_file {
        let path = std::str::from_utf8(value.as_ref())
            .ok()
            .map(|path| jj_lib::file_util::expand_home_path(path, home_dir().as_deref()))?;
        return Some(if path.is_absolute() {
            path
        } else {
            workspace_root.join(path)
        });
    }

    xdg_config_home().map(|path| path.join("git").join("ignore"))
}

/// Find a CLI binary. macOS app bundles don't inherit shell PATH.
fn find_binary(name: &str) -> String {
    find_existing_binary(name).unwrap_or_else(|| name.to_string())
}

/// Build a subprocess with the same CLI environment JayJay uses to resolve tools.
pub(crate) fn command(binary: impl AsRef<std::ffi::OsStr>) -> Command {
    let binary = binary.as_ref();
    let program = if Path::new(binary).components().count() == 1 {
        find_binary(&binary.to_string_lossy()).into()
    } else {
        binary.to_os_string()
    };
    let mut command = platform::command(program);
    apply_command_environment(&mut command);
    command
}

fn apply_command_environment(command: &mut Command) {
    if let Some(path) = command_path() {
        command.env("PATH", path);
    }
    if let Some(sock) = ssh_auth_sock() {
        command.env("SSH_AUTH_SOCK", sock);
    }
}

fn command_path() -> Option<String> {
    let login_shell_path = cached_login_shell_path().as_ref().cloned();
    let inherited_path = std::env::var("PATH").ok();
    let mut entries = path_entries_from_values([login_shell_path, inherited_path], home_dir());
    let shim_targets: Vec<PathBuf> = CHILD_STARTED_TOOLS
        .iter()
        .filter_map(|name| shim_target_dir(name, &entries))
        .collect();
    entries.splice(0..0, shim_targets);
    join_path_entries(entries)
}

/// jj and gh start these by name and would find the shim JayJay itself launches around; the target's folder ahead on PATH makes them start the target too.
const CHILD_STARTED_TOOLS: [&str; 1] = ["git"];

fn shim_target_dir(name: &str, entries: &[PathBuf]) -> Option<PathBuf> {
    let shim = binary_candidates(name, entries)
        .into_iter()
        .find(|path| is_executable_file(path))?;
    let target = platform::launch_target(shim.clone());
    (target != shim)
        .then(|| target.parent().map(Path::to_path_buf))
        .flatten()
}

/// Resolve a CLI binary from PATH, login-shell PATH, and common fallback paths.
pub fn find_existing_binary(name: &str) -> Option<String> {
    let inherited_path = std::env::var("PATH").ok();
    find_existing_candidate(binary_candidates_from_paths(
        name,
        [inherited_path, None],
        home_dir(),
    ))
    .or_else(|| {
        let shell_path = cached_login_shell_path().as_ref().cloned();
        find_existing_candidate(binary_candidates_from_paths(name, [shell_path, None], None))
    })
}

fn find_existing_candidate(candidates: Vec<PathBuf>) -> Option<String> {
    for path in candidates {
        if is_executable_file(&path) {
            let path = platform::launch_target(path);
            return Some(path.to_string_lossy().into_owned());
        }
    }
    None
}

fn binary_candidates_from_paths(
    name: &str,
    path_values: [Option<String>; 2],
    home: Option<PathBuf>,
) -> Vec<PathBuf> {
    binary_candidates(name, &path_entries_from_values(path_values, home))
}

fn binary_candidates(name: &str, entries: &[PathBuf]) -> Vec<PathBuf> {
    let names = platform::executable_names(name);
    entries
        .iter()
        .flat_map(|entry| names.iter().map(move |name| entry.join(name)))
        .collect()
}

fn path_entries_from_values(
    path_values: [Option<String>; 2],
    home: Option<PathBuf>,
) -> Vec<PathBuf> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    let mut push_entry = |entry: PathBuf| {
        if entry.is_absolute() && seen.insert(entry.clone()) {
            entries.push(entry);
        }
    };

    for path in path_values.into_iter().flatten() {
        // Skip relative PATH entries so a repo-local `jj`/`gh` can't shadow a system binary.
        for entry in std::env::split_paths(&path) {
            push_entry(entry);
        }
    }
    if let Some(home) = home {
        push_entry(home.join(".local").join("bin"));
        push_entry(home.join(".cargo").join("bin"));
    }
    for entry in platform::system_path_entries() {
        push_entry(entry);
    }
    entries
}

fn join_path_entries(entries: Vec<PathBuf>) -> Option<String> {
    std::env::join_paths(entries)
        .ok()
        .map(|path| path.to_string_lossy().into_owned())
        .filter(|path| !path.is_empty())
}

fn ssh_auth_sock() -> Option<String> {
    std::env::var("SSH_AUTH_SOCK")
        .ok()
        .filter(|value| !value.is_empty())
        .or_else(platform::session_ssh_auth_sock)
}

pub fn login_shell_path() -> Option<String> {
    cached_login_shell_path().clone()
}

fn cached_login_shell_path() -> &'static Option<String> {
    static PATH: OnceLock<Option<String>> = OnceLock::new();
    PATH.get_or_init(resolve_login_shell_path)
}

fn resolve_login_shell_path() -> Option<String> {
    #[cfg(unix)]
    {
        let shell = login_shell();
        let command = if shell.ends_with("fish") {
            "string join : -- $PATH"
        } else {
            "printf %s \"$PATH\""
        };
        run_shell_path_command(&shell, command)
    }
    #[cfg(windows)]
    {
        platform::registry_path()
    }
}

#[cfg(unix)]
pub fn login_shell() -> String {
    login_shell_from_passwd()
        .or_else(|| {
            std::env::var("SHELL")
                .ok()
                .filter(|value| !value.is_empty())
        })
        .unwrap_or_else(|| "/bin/zsh".to_string())
}

#[cfg(not(unix))]
pub fn login_shell() -> String {
    String::new()
}

#[cfg(unix)]
fn login_shell_from_passwd() -> Option<String> {
    // getpwuid_r is thread-safe; getpwuid returns a shared static and races other callers.
    let buf_size = match unsafe { libc::sysconf(libc::_SC_GETPW_R_SIZE_MAX) } {
        n if n > 0 => n as usize,
        _ => 16 * 1024,
    };
    let mut buf = vec![0u8; buf_size];
    let mut passwd = MaybeUninit::<libc::passwd>::uninit();
    let mut result: *mut libc::passwd = std::ptr::null_mut();

    // SAFETY: getpwuid_r writes the passwd record into `passwd` and string fields into `buf`.
    let rc = unsafe {
        libc::getpwuid_r(
            libc::getuid(),
            passwd.as_mut_ptr(),
            buf.as_mut_ptr() as *mut libc::c_char,
            buf.len(),
            &mut result,
        )
    };
    if rc != 0 || result.is_null() {
        return None;
    }
    // SAFETY: getpwuid_r returned 0 and a non-null result, so `passwd` is initialized.
    let passwd = unsafe { passwd.assume_init() };
    if passwd.pw_shell.is_null() {
        return None;
    }
    // SAFETY: pw_shell points into `buf` and is NUL-terminated by getpwuid_r.
    unsafe { CStr::from_ptr(passwd.pw_shell) }
        .to_str()
        .ok()
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
}

#[cfg(unix)]
fn run_shell_path_command(shell: &str, command: &str) -> Option<String> {
    let child = Command::new(shell)
        .args(["-l", "-c", command])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let path = wait_for_stdout(child, Duration::from_secs(2))?;
    (!path.is_empty()).then_some(path)
}

pub(crate) fn wait_for_stdout(mut child: Child, timeout: Duration) -> Option<String> {
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait().ok()? {
            Some(status) if status.success() => {
                let output = child.wait_with_output().ok()?;
                return Some(String::from_utf8_lossy(&output.stdout).trim().to_string());
            }
            Some(_) => return None,
            None if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

pub fn jj_binary() -> String {
    find_binary("jj")
}

/// The detected jj binary, or the error to show when Jujutsu is missing.
pub(crate) fn require_jj() -> JayResult<String> {
    let status = check_jj_environment();
    if !status.is_installed || status.path.is_empty() {
        return Err(JayError::internal(
            "jj is not installed. Install Jujutsu and try again.",
        ));
    }
    Ok(status.path)
}

fn check_cli(binary: &str) -> CliStatus {
    let resolved = find_binary(binary);
    let is_fallback = resolved == binary;
    if is_fallback {
        return match command_version_text(binary) {
            Some(version) => CliStatus {
                is_installed: true,
                version,
                path: binary.to_string(),
            },
            None => CliStatus {
                is_installed: false,
                version: String::new(),
                path: String::new(),
            },
        };
    }
    let version = command_version_text(&resolved).unwrap_or_else(|| {
        log::warn!("{resolved} did not report a version");
        String::new()
    });
    CliStatus {
        is_installed: true,
        version,
        path: resolved,
    }
}

fn command_version_text(binary: &str) -> Option<String> {
    for arg in ["version", "--version"] {
        let Ok(output) = command(binary).arg(arg).output() else {
            continue;
        };
        if !output.status.success() {
            continue;
        }
        let text = extract_version(&String::from_utf8_lossy(&output.stdout));
        if !text.is_empty() {
            return Some(text);
        }
    }
    None
}

/// Extract a semver-like token from verbose version output (e.g., "gh version 2.89.0 (2026-03-26)" → "2.89.0").
fn extract_version(raw: &str) -> String {
    raw.split_whitespace()
        .find(|w| w.chars().next().is_some_and(|c| c.is_ascii_digit()) && w.contains('.'))
        .unwrap_or(raw.trim())
        .to_string()
}

pub fn check_jj_environment() -> CliStatus {
    check_cli("jj")
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::io::Write;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn expand_home_expands_a_bare_tilde_and_a_leading_tilde_slash_only() {
        let home = home_dir().expect("home directory");
        assert_eq!(expand_home("~"), home);
        assert_eq!(expand_home("~/src/repo"), home.join("src/repo"));
        for unchanged in ["~other/repo", "/srv/~", "repo/~/x", ""] {
            assert_eq!(
                expand_home(unchanged),
                PathBuf::from(unchanged),
                "{unchanged:?}"
            );
        }
    }

    // Tests below use Unix-style PATH (`:` separator, absolute paths starting with `/`),
    // so they rely on Unix semantics from `std::env::split_paths` / `Path::is_absolute`.
    #[cfg(unix)]
    #[test]
    fn binary_candidates_include_login_shell_path_entries() {
        let candidates = binary_candidates_from_paths(
            "jj",
            [
                Some("/usr/bin:/bin".to_string()),
                Some(
                    "/etc/profiles/per-user/alice/bin:/nix/var/nix/profiles/default/bin"
                        .to_string(),
                ),
            ],
            Some(PathBuf::from("/Users/alice")),
        );

        assert_eq!(candidates[0], PathBuf::from("/usr/bin/jj"));
        assert!(candidates.contains(&PathBuf::from("/etc/profiles/per-user/alice/bin/jj")));
        assert!(candidates.contains(&PathBuf::from("/nix/var/nix/profiles/default/bin/jj")));
        assert!(candidates.contains(&PathBuf::from("/Users/alice/.local/bin/jj")));
        assert!(candidates.contains(&PathBuf::from("/Users/alice/.cargo/bin/jj")));
    }

    #[cfg(unix)]
    #[test]
    fn command_path_prefers_login_shell_path_and_skips_relative_entries() {
        let path = join_path_entries(path_entries_from_values(
            [
                Some("/opt/homebrew/bin:bin:/usr/local/bin".to_string()),
                Some("/usr/bin:.:/opt/homebrew/bin".to_string()),
            ],
            Some(PathBuf::from("/Users/alice")),
        ))
        .expect("joined PATH");
        let entries = std::env::split_paths(&path).collect::<Vec<_>>();

        assert_eq!(entries[0], PathBuf::from("/opt/homebrew/bin"));
        assert!(entries.contains(&PathBuf::from("/Users/alice/.local/bin")));
        assert!(entries.contains(&PathBuf::from("/Users/alice/.cargo/bin")));
        assert!(!entries.iter().any(|p| !p.is_absolute()));
        let homebrew_bin = Path::new("/opt/homebrew/bin");
        assert_eq!(
            entries
                .iter()
                .filter(|p| p.as_path() == homebrew_bin)
                .count(),
            1
        );
    }

    #[cfg(unix)]
    #[test]
    fn binary_candidates_skip_relative_path_entries() {
        // Relative PATH entries like "." or "bin" must not become candidate paths,
        // otherwise a repo-local jj/gh could shadow a trusted system binary.
        let candidates = binary_candidates_from_paths(
            "jj",
            [Some(".:bin:/usr/bin:./tools".to_string()), None],
            None,
        );

        assert!(candidates.contains(&PathBuf::from("/usr/bin/jj")));
        assert!(!candidates.iter().any(|p| !p.is_absolute()));
    }

    #[test]
    fn extract_version_takes_the_first_dotted_number() {
        assert_eq!(
            extract_version("gh version 2.89.0 (2026-03-26)\n"),
            "2.89.0"
        );
        assert_eq!(extract_version("jj 0.45.1-7c41cdeb"), "0.45.1-7c41cdeb");
        assert_eq!(extract_version("origin 7 beta\n"), "origin 7 beta");
    }

    #[cfg(windows)]
    #[test]
    fn discovers_and_runs_wrappers_without_relative_path_entries() {
        let dir = tempfile::tempdir().unwrap();
        let wrapper = dir.path().join("jj-test.CMD");
        std::fs::write(&wrapper, "@echo off\r\necho wrapper 1.2.3\r\nexit /b 7\r\n").unwrap();
        let paths = std::env::join_paths([Path::new("."), Path::new("bin"), dir.path()]).unwrap();
        let candidates = binary_candidates_from_paths(
            "jj-test",
            [Some(paths.to_string_lossy().into_owned()), None],
            None,
        );
        assert!(candidates.iter().all(|path| path.is_absolute()));
        let found = find_existing_candidate(candidates).unwrap();
        let result = command(found).output().unwrap();
        assert_eq!(result.status.code(), Some(7));
        assert_eq!(
            String::from_utf8(result.stdout).unwrap().trim(),
            "wrapper 1.2.3"
        );
        assert_eq!(
            find_existing_binary(wrapper.to_str().unwrap()).as_deref(),
            wrapper.to_str()
        );
        let document = dir.path().join("fake.txt");
        std::fs::write(&document, "").unwrap();
        assert!(!is_executable_file(&document));
    }

    #[cfg(windows)]
    #[test]
    fn finds_the_folder_a_shimmed_tool_runs_from() {
        let dir = tempfile::tempdir().unwrap();
        let shims = dir.path().join("shims");
        std::fs::create_dir(&shims).unwrap();
        std::fs::write(shims.join("git.exe"), "").unwrap();
        let entries = [dir.path().join("empty"), shims.clone()];
        assert_eq!(shim_target_dir("git", &entries), None);

        let target = dir.path().join(r"apps\git\2.0\cmd");
        let shim = format!("path = \"{}\"\r\n", target.join("git.exe").display());
        std::fs::write(shims.join("git.shim"), shim).unwrap();
        assert_eq!(shim_target_dir("git", &entries), Some(target));
    }

    #[cfg(unix)]
    #[test]
    fn find_existing_candidate_requires_executable_bit() {
        let dir = tempfile::tempdir().unwrap();
        let non_exec = dir.path().join("jj-nonexec");
        let exec = dir.path().join("jj-exec");

        std::fs::File::create(&non_exec)
            .unwrap()
            .write_all(b"#!/bin/sh\n")
            .unwrap();
        std::fs::set_permissions(&non_exec, std::fs::Permissions::from_mode(0o644)).unwrap();

        std::fs::File::create(&exec)
            .unwrap()
            .write_all(b"#!/bin/sh\n")
            .unwrap();
        std::fs::set_permissions(&exec, std::fs::Permissions::from_mode(0o755)).unwrap();

        // Non-executable comes first; resolver must skip it and keep looking.
        let resolved = find_existing_candidate(vec![non_exec.clone(), exec.clone()]);
        assert_eq!(resolved, Some(exec.to_string_lossy().into_owned()));
    }
}
