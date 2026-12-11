use std::fs;
use std::io;
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use super::endpoint::{Endpoint, Party};
use super::protocol::{Challenge, Envelope, Hello, Reply, Request};
use super::wire::{nonce, receive, send};

/// A caller sends its request at once, so a silent connection gives its worker back after this long.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
/// A navigation holds its worker until the window has loaded; connections past this many wait their turn.
const WORKERS: usize = 8;

type Handler = dyn Fn(Request) -> Reply + Send + Sync;

/// Lets `jayjay mcp` drive this app process: a loopback listener whose port and token are published in a per-user file until the server is dropped.
pub struct ControlServer {
    registration: PathBuf,
    port: u16,
    stopped: Arc<AtomicBool>,
}

impl ControlServer {
    pub fn start(handler: impl Fn(Request) -> Reply + Send + Sync + 'static) -> io::Result<Self> {
        Self::start_in(&Endpoint::default_dir()?, handler)
    }

    pub fn start_in(
        dir: &Path,
        handler: impl Fn(Request) -> Reply + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        let endpoint = Arc::new(Endpoint {
            port,
            token: nonce(),
        });
        let handler: Arc<Handler> = Arc::new(handler);
        let (queue, connections) = sync_channel::<TcpStream>(0);
        let connections = Arc::new(Mutex::new(connections));
        for _ in 0..WORKERS {
            let (connections, endpoint, handler) =
                (connections.clone(), endpoint.clone(), handler.clone());
            thread::Builder::new()
                .name("jayjay-control".to_owned())
                .spawn(move || serve(&connections, &endpoint, &*handler))?;
        }
        let stopped = Arc::new(AtomicBool::new(false));
        let server = Self {
            registration: endpoint.register(dir)?,
            port,
            stopped: stopped.clone(),
        };
        thread::Builder::new()
            .name("jayjay-control-accept".to_owned())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    if stopped.load(Ordering::Relaxed) || queue.send(stream).is_err() {
                        break;
                    }
                }
            })?;
        Ok(server)
    }
}

impl Drop for ControlServer {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.registration);
        self.stopped.store(true, Ordering::Relaxed);
        // The accept loop only notices the flag once a connection wakes it.
        let _ = TcpStream::connect((Ipv4Addr::LOCALHOST, self.port));
    }
}

fn serve(connections: &Mutex<Receiver<TcpStream>>, endpoint: &Endpoint, handler: &Handler) {
    loop {
        let next = connections.lock().map(|connections| connections.recv());
        let Ok(Ok(stream)) = next else {
            return;
        };
        if let Err(error) = answer(&stream, endpoint, handler) {
            log::debug!("control request failed: {error}");
        }
    }
}

fn answer(stream: &TcpStream, endpoint: &Endpoint, handler: &Handler) -> io::Result<()> {
    let deadline = Instant::now() + REQUEST_TIMEOUT;
    stream.set_write_timeout(Some(REQUEST_TIMEOUT))?;
    let hello: Hello = receive(stream, deadline)?;
    let challenge = Challenge {
        proof: endpoint.proof(Party::App, &hello.nonce),
        nonce: nonce(),
    };
    send(stream, &challenge)?;
    let envelope: Envelope = receive(stream, deadline)?;
    if envelope.proof != endpoint.proof(Party::Caller, &challenge.nonce) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    send(stream, &handler(envelope.request))
}
