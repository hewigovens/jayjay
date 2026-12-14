use gpui::{App, AsyncApp, Global};
use jayjay_core::app_control::{ControlServer, Reply, Request};

use crate::repo::RepoWindow;
use crate::windows::overview::OverviewView;

/// Dropping the server removes its registration, so it lives as long as the app.
struct Control {
    _server: ControlServer,
}

impl Global for Control {}

pub(super) fn install(cx: &mut App) {
    let (requests, incoming) = flume::unbounded::<(Request, flume::Sender<Reply>)>();
    let server = ControlServer::start(move |request| {
        let (reply, answer) = flume::bounded(1);
        if requests.send((request, reply)).is_err() {
            return Reply::Closed;
        }
        answer.recv().unwrap_or(Reply::Closed)
    });
    match server {
        Ok(server) => cx.set_global(Control { _server: server }),
        Err(error) => {
            log::warn!("app control is unavailable: {error}");
            return;
        }
    }
    cx.spawn(async move |cx| {
        while let Ok((request, reply)) = incoming.recv_async().await {
            // A navigation waits for its window to load, so other callers are answered meanwhile.
            cx.spawn(async move |cx| {
                let _ = reply.send(answer(request, cx).await);
            })
            .detach();
        }
    })
    .detach();
}

async fn answer(request: Request, cx: &mut AsyncApp) -> Reply {
    match request {
        Request::Selection { repo } => cx.update(|cx| {
            RepoWindow::controlled(repo.as_deref(), cx)
                .and_then(|view| view.read_with(cx, |view, cx| view.control_state(cx)).ok())
                .map_or(Reply::Closed, Reply::Window)
        }),
        Request::Navigate {
            repo,
            revset,
            change,
            file,
        } => match RepoWindow::navigate(repo, revset, change, file, cx).await {
            Ok(state) => Reply::Window(state),
            Err(message) => Reply::Error(message),
        },
        Request::Follow(link) => match RepoWindow::follow(link, cx).await {
            Ok(state) => Reply::Window(state),
            Err(message) => Reply::Error(message),
        },
        Request::Overview {
            repo,
            filter,
            change,
        } => match OverviewView::show(repo, filter, change, cx).await {
            Ok(lane) => Reply::Lane(lane),
            Err(message) => Reply::Error(message),
        },
    }
}
