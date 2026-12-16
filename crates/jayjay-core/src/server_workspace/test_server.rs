use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use futures::TryStreamExt as _;
use tokio::net::TcpListener;
use tonic::transport::server::{Router, TcpIncoming};

use super::ServerWorkspace;

/// Turns the jj repository at `repo` into a workspace of a local server running `services`, and counts the connections it accepts.
pub(super) fn serve(repo: &Path, services: Router) -> (ServerWorkspace, Arc<AtomicUsize>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    listener.set_nonblocking(true).unwrap();
    let store = repo.join(".jj/repo/store");
    fs::write(store.join("type"), "jj_server").unwrap();
    fs::write(
        store.join("config.toml"),
        format!("server_url = 'http://{addr}'\nrepo_id = 'test'"),
    )
    .unwrap();
    let workspace = ServerWorkspace::open(repo.to_owned(), store).unwrap();
    let connections = Arc::new(AtomicUsize::new(0));
    let accepted = connections.clone();
    workspace.runtime.spawn(async move {
        let listener = TcpListener::from_std(listener).unwrap();
        let incoming = TcpIncoming::from(listener)
            .with_nodelay(Some(true))
            .inspect_ok(move |_| {
                accepted.fetch_add(1, Ordering::Relaxed);
            });
        services.serve_with_incoming(incoming).await.unwrap();
    });
    (workspace, connections)
}
