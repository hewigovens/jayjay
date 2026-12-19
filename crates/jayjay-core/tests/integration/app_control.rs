use std::cell::RefCell;
use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use jayjay_core::app_control::{
    AppControl, ControlServer, Reply, RepositoryLink, Request, WindowState,
};
use serde_json::{Value, json};

type Seen = Arc<Mutex<Vec<Request>>>;

fn fake_app(dir: &Path, path: &str, activated_at: u64) -> (ControlServer, Seen) {
    fake_app_with_tabs(dir, path, activated_at, true)
}

fn fake_app_with_tabs(
    dir: &Path,
    path: &str,
    activated_at: u64,
    tabs: bool,
) -> (ControlServer, Seen) {
    let path = path.to_owned();
    let seen = Seen::default();
    let log = seen.clone();
    let window = move |path: &str| {
        Reply::Window(WindowState {
            path: path.to_owned(),
            revset: "all()".to_owned(),
            selected_change_ids: vec!["kkmpptxz".to_owned()],
            error_message: None,
            notice: None,
            activated_at,
            tabs,
        })
    };
    let server = ControlServer::start_in(dir, move |request| {
        log.lock().unwrap().push(request.clone());
        match request {
            Request::Selection { repo: Some(repo) } if repo != path => Reply::Closed,
            Request::Selection { .. } => window(&path),
            Request::Navigate { repo, .. } => window(repo.as_deref().unwrap_or(&path)),
            Request::Follow(link) => window(&link.path),
            Request::Overview { change, .. } => Reply::Lane(change),
        }
    })
    .expect("start control server");
    (server, seen)
}

/// An absolute path on every platform; nothing has to exist there.
fn work(name: &str) -> String {
    env::temp_dir().join(name).to_str().unwrap().to_owned()
}

fn navigations(seen: &Seen) -> Vec<Request> {
    let seen = seen.lock().unwrap();
    seen.iter()
        .filter(|request| matches!(request, Request::Navigate { .. }))
        .cloned()
        .collect()
}

fn never_launch(_: &str) -> std::io::Result<()> {
    panic!("a running app should have been used")
}

#[test]
fn requests_reach_the_process_showing_the_repository_or_the_most_recent_window() {
    let dir = tempfile::tempdir().unwrap();
    let (_older, older_seen) = fake_app(dir.path(), &work("older"), 10);
    let (_newer, newer_seen) = fake_app(dir.path(), &work("newer"), 20);
    let control = AppControl::with_launcher(dir.path(), &never_launch);

    let opened = control
        .navigate(Some(&work("older")), Some("all()"), Some("@-"), None)
        .expect("navigate a shown repository");
    assert_eq!(
        serde_json::from_str::<Value>(&opened).unwrap(),
        json!({
            "open": true,
            "path": work("older"),
            "revset": "all()",
            "selected_change_ids": ["kkmpptxz"],
        })
    );
    assert_eq!(
        navigations(&older_seen),
        [Request::Navigate {
            repo: Some(work("older")),
            revset: Some("all()".to_owned()),
            change: Some("@-".to_owned()),
            file: None,
        }]
    );

    control
        .navigate(None, None, None, Some("src/lib.rs"))
        .expect("navigate the front window");
    control
        .navigate(Some(&work("unopened")), None, None, None)
        .expect("open in a running process");
    let front: Value = serde_json::from_str(&control.selection(None).unwrap()).unwrap();
    let unopened: Value =
        serde_json::from_str(&control.selection(Some(&work("unopened"))).unwrap()).unwrap();

    let relative = control
        .navigate(Some("work/older"), None, None, None)
        .expect_err("a relative path");

    assert!(relative.to_string().contains("absolute"), "{relative}");
    assert_eq!(front["path"], work("newer"));
    assert_eq!(unopened, json!({ "open": false }));
    assert_eq!(
        navigations(&newer_seen)[0],
        Request::Navigate {
            repo: None,
            revset: None,
            change: None,
            file: Some("src/lib.rs".to_owned()),
        }
    );
    assert_eq!(
        navigations(&older_seen).len() + navigations(&newer_seen).len(),
        3
    );
}

#[test]
fn a_repository_opens_only_in_a_running_app_with_tabs_and_launches_none() {
    let dir = tempfile::tempdir().unwrap();
    let control = AppControl::with_launcher(dir.path(), &never_launch);
    let follows = |seen: &Seen| {
        let seen = seen.lock().unwrap();
        let paths = seen.iter().filter_map(|request| match request {
            Request::Follow(link) => Some(link.path.clone()),
            _ => None,
        });
        paths.collect::<Vec<_>>()
    };

    assert!(!control.open_in_running(&work("new")).unwrap());
    let (_untabbed, untabbed_seen) = fake_app_with_tabs(dir.path(), &work("untabbed"), 30, false);
    assert!(!control.open_in_running(&work("new")).unwrap());
    assert!(!control.open_in_running(&work("untabbed")).unwrap());

    let (_shown, shown_seen) = fake_app(dir.path(), &work("shown"), 10);
    let (_front, front_seen) = fake_app(dir.path(), &work("front"), 20);
    assert!(control.open_in_running(&work("shown")).unwrap());
    let (release, released) = mpsc::channel::<()>();
    let released = Mutex::new(released);
    let _busy = ControlServer::start_in(dir.path(), move |_| {
        let _ = released.lock().unwrap().recv();
        Reply::Closed
    })
    .unwrap();
    assert!(control.open_in_running(&work("new")).unwrap());

    assert!(follows(&untabbed_seen).is_empty());
    assert_eq!(follows(&shown_seen), [work("shown")]);
    assert_eq!(follows(&front_seen), [work("new")]);
    drop(release);
}

#[test]
fn the_overview_opens_in_the_process_showing_the_repository_and_reports_its_lane() {
    let dir = tempfile::tempdir().unwrap();
    let (_older, older_seen) = fake_app(dir.path(), &work("older"), 10);
    let (_newer, _) = fake_app(dir.path(), &work("newer"), 20);
    let control = AppControl::with_launcher(dir.path(), &never_launch);

    let selected = control
        .show_overview(&work("older"), "side", Some("@-"))
        .expect("show the overview");
    let unselected = control
        .show_overview(&work("older"), "", None)
        .expect("show the overview without a lane");
    let relative = control
        .show_overview("work/older", "", None)
        .expect_err("a relative path");

    assert_eq!(
        serde_json::from_str::<Value>(&selected).unwrap(),
        json!({ "filter": "side", "selected_lane_id": "@-" })
    );
    assert_eq!(
        serde_json::from_str::<Value>(&unselected).unwrap(),
        json!({ "filter": "" })
    );
    assert!(relative.to_string().contains("absolute"), "{relative}");
    assert!(older_seen.lock().unwrap().contains(&Request::Overview {
        repo: work("older"),
        filter: "side".to_owned(),
        change: Some("@-".to_owned()),
    }));
}

#[test]
fn a_link_is_followed_by_the_process_showing_its_repository() {
    let dir = tempfile::tempdir().unwrap();
    let (_older, older_seen) = fake_app(dir.path(), &work("older"), 10);
    let (_newer, newer_seen) = fake_app(dir.path(), &work("newer"), 20);
    let control = AppControl::with_launcher(dir.path(), &never_launch);
    let link = RepositoryLink {
        path: work("older"),
        revset: None,
        change: Some("@-".to_owned()),
        file: None,
    };
    let relative = RepositoryLink {
        path: "work/older".to_owned(),
        ..link.clone()
    };

    control.follow(&link).expect("follow the link");
    let refused = control.follow(&relative).expect_err("a relative path");

    #[cfg(windows)]
    for path in [
        r"\\server\share\repo",
        "//server/share/repo",
        r"\\?\UNC\server\share\repo",
        r"\\.\pipe\repo",
    ] {
        let remote = RepositoryLink {
            path: path.to_owned(),
            ..link.clone()
        };
        control.follow(&remote).expect_err(path);
    }

    assert!(refused.to_string().contains("absolute"), "{refused}");
    assert!(older_seen.lock().unwrap().contains(&Request::Follow(link)));
    assert!(
        !newer_seen
            .lock()
            .unwrap()
            .iter()
            .any(|request| matches!(request, Request::Follow(_)))
    );
}

#[test]
fn a_repository_is_launched_when_no_process_runs_and_stale_registrations_are_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let dead_port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let stale = dir.path().join("stale.json");
    fs::write(
        &stale,
        json!({ "port": dead_port, "token": "gone" }).to_string(),
    )
    .unwrap();

    let launched = RefCell::new(Vec::new());
    let launch = |repo: &str| {
        launched
            .borrow_mut()
            .push(fake_app(dir.path(), &work("fresh"), 1));
        assert_eq!(repo, work("fresh"));
        Ok(())
    };
    let control = AppControl::with_launcher(dir.path(), &launch);

    assert_eq!(
        serde_json::from_str::<Value>(&control.selection(None).unwrap()).unwrap(),
        json!({ "open": false })
    );
    assert!(!stale.exists());
    let error = control
        .navigate(None, None, Some("@"), None)
        .expect_err("no window to navigate");
    assert!(
        error
            .to_string()
            .contains("No JayJay repository window is open")
    );

    control
        .navigate(Some(&work("fresh")), None, None, None)
        .expect("launch and navigate");
    assert_eq!(launched.borrow().len(), 1);
}

fn registration(dir: &Path) -> PathBuf {
    let mut entries = fs::read_dir(dir).unwrap();
    entries.next().expect("a registration").unwrap().path()
}

#[test]
fn a_caller_without_the_token_is_not_answered() {
    let dir = tempfile::tempdir().unwrap();
    let (_app, seen) = fake_app(dir.path(), &work("repo"), 1);
    let endpoint: Value =
        serde_json::from_slice(&fs::read(registration(dir.path())).unwrap()).unwrap();

    let mut stream =
        TcpStream::connect(("127.0.0.1", endpoint["port"].as_u64().unwrap() as u16)).unwrap();
    stream.write_all(b"{\"nonce\":\"guess\"}\n").unwrap();
    let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
    let challenge = lines.next().expect("a challenge").unwrap();
    assert!(!challenge.contains(endpoint["token"].as_str().unwrap()));
    stream
        .write_all(b"{\"proof\":\"guess\",\"request\":{\"command\":\"selection\",\"repo\":null}}\n")
        .unwrap();

    assert!(lines.next().is_none());
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn a_listener_that_is_not_the_registered_app_learns_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let stale = dir.path().join("stale.json");
    fs::write(
        &stale,
        json!({ "port": listener.local_addr().unwrap().port(), "token": "the-secret" }).to_string(),
    )
    .unwrap();
    let received = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut hello = String::new();
        BufReader::new(stream.try_clone().unwrap())
            .read_line(&mut hello)
            .unwrap();
        stream
            .write_all(b"{\"proof\":\"forged\",\"nonce\":\"n\"}\n")
            .unwrap();
        let mut rest = String::new();
        stream.read_to_string(&mut rest).unwrap();
        hello + &rest
    });

    let control = AppControl::with_launcher(dir.path(), &never_launch);
    let selection = control.selection(Some(&work("private"))).unwrap();

    assert_eq!(
        serde_json::from_str::<Value>(&selection).unwrap(),
        json!({ "open": false })
    );
    assert!(!stale.exists());
    let received = received.join().unwrap();
    assert!(
        !received.contains("the-secret") && !received.contains(&work("private")),
        "{received}"
    );
}

#[test]
fn an_app_too_busy_to_answer_is_neither_closed_nor_launched_again() {
    let dir = tempfile::tempdir().unwrap();
    let (release, released) = mpsc::channel::<()>();
    let released = Mutex::new(released);
    let _busy = ControlServer::start_in(dir.path(), move |_| {
        let _ = released.lock().unwrap().recv();
        Reply::Closed
    })
    .unwrap();
    let (_older, older_seen) = fake_app(dir.path(), &work("older"), 1);
    let control = AppControl::with_launcher(dir.path(), &never_launch);

    let error = control
        .navigate(Some(&work("repo")), None, None, None)
        .expect_err("the running app did not answer");
    control
        .navigate(None, None, Some("@"), None)
        .expect_err("the busy app may own the front window");

    assert!(navigations(&older_seen).is_empty());
    assert!(
        error.to_string().contains("did not answer in time"),
        "{error}"
    );
    drop(release);
}

#[test]
fn a_dropped_server_stops_listening() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = fake_app(dir.path(), &work("repo"), 1);
    let endpoint: Value =
        serde_json::from_slice(&fs::read(registration(dir.path())).unwrap()).unwrap();
    let port = endpoint["port"].as_u64().unwrap() as u16;

    drop(app);

    let deadline = Instant::now() + Duration::from_secs(5);
    while TcpStream::connect(("127.0.0.1", port)).is_ok() {
        assert!(Instant::now() < deadline, "the listener is still accepting");
        thread::sleep(Duration::from_millis(10));
    }
    assert!(fs::read_dir(dir.path()).unwrap().next().is_none());
}
