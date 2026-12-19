use std::env;
use std::fs;
use std::io;
#[cfg(windows)]
use std::path::{Component, Prefix};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;

use super::endpoint::Endpoint;
use super::link::RepositoryLink;
use super::protocol::{Reply, Request, WindowState};
use crate::tools::detach_stdio;
use crate::{JayError, JayResult};

const PROBE_TIMEOUT: Duration = Duration::from_secs(3);
const NAVIGATE_TIMEOUT: Duration = Duration::from_secs(60);
const LAUNCH_TIMEOUT: Duration = Duration::from_secs(30);
const LAUNCH_POLL: Duration = Duration::from_millis(100);
const MISMATCHED: &str = "JayJay answered a different request; update it.";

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
            repo: repo.map(absolute).transpose()?.map(str::to_owned),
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
        let endpoint = match repo.map(absolute).transpose()? {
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
        match answer(&endpoint, &request)? {
            Reply::Window(state) => Ok(window_json(&state)),
            _ => Err(JayError::internal(MISMATCHED)),
        }
    }

    /// Launches the app when none runs; what the link asks for and the window cannot show is reported there, not here.
    pub fn follow(&self, link: &RepositoryLink) -> JayResult<()> {
        let path = absolute(&link.path)?;
        #[cfg(windows)]
        if !on_local_drive(path) {
            return Err(JayError::internal(
                "Expected a repository path on a local drive.",
            ));
        }
        let endpoint = self.host(path)?;
        answer(&endpoint, &Request::Follow(link.clone())).map(|_| ())
    }

    /// Opens the repository in a running app that opens repositories as tabs, the one showing it before the one used last; false when there is none, and nothing is launched.
    pub fn open_in_running(&self, repo: &str) -> JayResult<bool> {
        absolute(repo)?;
        let tabbed = |repo: Option<&str>| {
            let showing = Request::Selection {
                repo: repo.map(str::to_owned),
            };
            let (mut answers, _) = self.answers(&showing);
            answers.retain(|(_, reply)| matches!(reply, Reply::Window(state) if state.tabs));
            frontmost(&answers)
        };
        let Some((endpoint, _)) = tabbed(Some(repo)).or_else(|| tabbed(None)) else {
            return Ok(false);
        };
        let link = RepositoryLink {
            path: repo.to_owned(),
            revset: None,
            change: None,
            file: None,
        };
        answer(&endpoint, &Request::Follow(link)).map(|_| true)
    }

    /// The filter and the selected lane's ID, as the MCP `app_show_overview` tool reports them.
    pub fn show_overview(
        &self,
        repo: &str,
        filter: &str,
        change: Option<&str>,
    ) -> JayResult<String> {
        let endpoint = self.host(absolute(repo)?)?;
        let request = Request::Overview {
            repo: repo.to_owned(),
            filter: filter.to_owned(),
            change: change.map(str::to_owned),
        };
        match answer(&endpoint, &request)? {
            Reply::Lane(lane) => {
                let mut shown = json!({ "filter": filter });
                if let Some(lane) = lane {
                    shown["selected_lane_id"] = lane.into();
                }
                Ok(serde_json::to_string_pretty(&shown).unwrap_or_default())
            }
            _ => Err(JayError::internal(MISMATCHED)),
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
        let (answers, unanswered) = self.answers(request);
        let names_repository = matches!(request, Request::Selection { repo: Some(_) });
        if unanswered && !(names_repository && frontmost(&answers).is_some()) {
            return Err(JayError::internal(
                "A running JayJay did not answer in time; try again.",
            ));
        }
        Ok(answers)
    }

    /// What each running app answered, and whether one was too busy to.
    fn answers(&self, request: &Request) -> (Vec<(Endpoint, Reply)>, bool) {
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
        (answers, unanswered)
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
fn absolute(repo: &str) -> JayResult<&str> {
    if Path::new(repo).is_absolute() {
        Ok(repo)
    } else {
        Err(JayError::internal(
            "Expected an absolute local repository path.",
        ))
    }
}

/// Anyone can write a link, and looking at a path on a share or device would send them the user's Windows credentials.
#[cfg(windows)]
fn on_local_drive(path: &str) -> bool {
    matches!(
        Path::new(path).components().next(),
        Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_))
    )
}

fn answer(endpoint: &Endpoint, request: &Request) -> JayResult<Reply> {
    match endpoint.call(request, NAVIGATE_TIMEOUT) {
        Ok(Reply::Closed) => Err(JayError::internal("The repository window closed")),
        Ok(Reply::Error(message)) => Err(JayError::internal(message)),
        Ok(reply) => Ok(reply),
        Err(error) => Err(JayError::internal(format!(
            "JayJay did not answer: {error}"
        ))),
    }
}

fn window_json(state: &WindowState) -> String {
    let mut window = json!(state);
    if let Some(fields) = window.as_object_mut() {
        fields.remove("activated_at");
        fields.remove("tabs");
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
