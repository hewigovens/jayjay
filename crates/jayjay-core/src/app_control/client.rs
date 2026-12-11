use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;

use super::endpoint::Endpoint;
use super::protocol::{Reply, Request, WindowState};
use crate::tools::detach_stdio;
use crate::{JayError, JayResult};

const PROBE_TIMEOUT: Duration = Duration::from_secs(3);
const NAVIGATE_TIMEOUT: Duration = Duration::from_secs(60);
const LAUNCH_TIMEOUT: Duration = Duration::from_secs(30);
const LAUNCH_POLL: Duration = Duration::from_millis(100);

/// Drives the running app processes of this user; each process serves its own repository windows.
pub struct AppControl<'a> {
    dir: PathBuf,
    launch: &'a dyn Fn(&str) -> io::Result<()>,
}

impl AppControl<'static> {
    pub fn new() -> JayResult<Self> {
        Ok(Self {
            dir: Endpoint::default_dir().map_err(JayError::internal)?,
            launch: &launch_app,
        })
    }
}

impl<'a> AppControl<'a> {
    pub fn with_launcher(dir: &Path, launch: &'a dyn Fn(&str) -> io::Result<()>) -> Self {
        Self {
            dir: dir.to_owned(),
            launch,
        }
    }

    /// The window state as the MCP app tools report it, or `{"open": false}` when no process shows the repository.
    pub fn selection(&self, repo: Option<&str>) -> JayResult<String> {
        let request = Request::Selection {
            repo: absolute(repo)?.map(str::to_owned),
        };
        Ok(match frontmost(&self.probe(&request)?) {
            Some((_, state)) => window_json(&state),
            None => json!({ "open": false }).to_string(),
        })
    }

    pub fn navigate(
        &self,
        repo: Option<&str>,
        revset: Option<&str>,
        change: Option<&str>,
        file: Option<&str>,
    ) -> JayResult<String> {
        let endpoint = match absolute(repo)? {
            Some(repo) => self.host(repo)?,
            None => {
                frontmost(&self.probe(&Request::Selection { repo: None })?)
                    .ok_or_else(|| JayError::internal("No JayJay repository window is open"))?
                    .0
            }
        };
        let request = Request::Navigate {
            repo: repo.map(str::to_owned),
            revset: revset.map(str::to_owned),
            change: change.map(str::to_owned),
            file: file.map(str::to_owned),
        };
        match endpoint.call(&request, NAVIGATE_TIMEOUT) {
            Ok(Reply::Window(state)) => Ok(window_json(&state)),
            Ok(Reply::Closed) => Err(JayError::internal("The repository window closed")),
            Ok(Reply::Error(message)) => Err(JayError::internal(message)),
            Err(error) => Err(JayError::internal(format!(
                "JayJay did not answer: {error}"
            ))),
        }
    }

    /// The process showing the repository, else any running one, else a newly launched one once its window exists.
    fn host(&self, repo: &str) -> JayResult<Endpoint> {
        let showing = Request::Selection {
            repo: Some(repo.to_owned()),
        };
        let running = self.probe(&showing)?;
        if let Some((endpoint, _)) = frontmost(&running) {
            return Ok(endpoint);
        }
        if let Some((endpoint, _)) = running.into_iter().next() {
            return Ok(endpoint);
        }
        (self.launch)(repo)
            .map_err(|error| JayError::internal(format!("failed to launch JayJay: {error}")))?;
        let deadline = Instant::now() + LAUNCH_TIMEOUT;
        while Instant::now() < deadline {
            if let Ok(answers) = self.probe(&showing)
                && let Some((endpoint, _)) = frontmost(&answers)
            {
                return Ok(endpoint);
            }
            thread::sleep(LAUNCH_POLL);
        }
        Err(JayError::internal(
            "The repository window did not appear within 30 seconds.",
        ))
    }

    /// An app too busy to answer may be the one showing the window asked about, so its silence is an error unless another process shows that repository.
    fn probe(&self, request: &Request) -> JayResult<Vec<(Endpoint, Reply)>> {
        let mut answers = Vec::new();
        let mut unanswered = false;
        for (registration, endpoint) in Endpoint::registered(&self.dir) {
            match endpoint.call(request, PROBE_TIMEOUT) {
                Ok(reply) => answers.push((endpoint, reply)),
                // Nothing listens, or what does is not the app that registered: the registration outlived its app.
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::ConnectionRefused
                            | io::ErrorKind::PermissionDenied
                            | io::ErrorKind::InvalidData
                            | io::ErrorKind::UnexpectedEof
                    ) =>
                {
                    let _ = fs::remove_file(registration);
                }
                Err(_) => unanswered = true,
            }
        }
        let names_repository = matches!(request, Request::Selection { repo: Some(_) });
        if unanswered && !(names_repository && frontmost(&answers).is_some()) {
            return Err(JayError::internal(
                "A running JayJay did not answer in time; try again.",
            ));
        }
        Ok(answers)
    }
}

fn frontmost(answers: &[(Endpoint, Reply)]) -> Option<(Endpoint, WindowState)> {
    answers
        .iter()
        .filter_map(|(endpoint, reply)| match reply {
            Reply::Window(state) => Some((endpoint.clone(), state.clone())),
            _ => None,
        })
        .max_by_key(|(_, state)| state.activated_at)
}

/// The app would resolve a relative path against its own working directory, not the caller's.
fn absolute(repo: Option<&str>) -> JayResult<Option<&str>> {
    match repo {
        Some(path) if !Path::new(path).is_absolute() => Err(JayError::internal(
            "Expected an absolute local repository path.",
        )),
        repo => Ok(repo),
    }
}

fn window_json(state: &WindowState) -> String {
    let mut window = json!(state);
    if let Some(fields) = window.as_object_mut() {
        fields.remove("activated_at");
        fields.insert("open".to_owned(), true.into());
    }
    serde_json::to_string_pretty(&window).unwrap_or_default()
}

fn launch_app(repo: &str) -> io::Result<()> {
    // An AppImage's own executable lives in a mount that goes away with the process that started it.
    let executable = env::var_os("APPIMAGE")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .map_or_else(env::current_exe, Ok)?;
    let mut command = Command::new(executable);
    command.arg("--repo").arg(repo);
    let mut child = detach_stdio(&mut command).spawn()?;
    // On Linux the app re-executes itself detached and this child exits at once; unreaped, it would stay a zombie while the MCP server runs.
    thread::spawn(move || child.wait());
    Ok(())
}
