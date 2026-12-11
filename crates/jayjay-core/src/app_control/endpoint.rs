use std::fs;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use jayjay_primitives::hex_sha256;
use serde::{Deserialize, Serialize};

use super::protocol::{Challenge, Envelope, Hello, Reply, Request};
use super::wire::{nonce, receive, send};
use crate::{AppDirs, write_atomically};

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Clone, Copy)]
pub(super) enum Party {
    App,
    Caller,
}

/// Where one running app process listens, with the secret that only this user's processes can read.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Endpoint {
    pub(super) port: u16,
    pub(super) token: String,
}

impl Endpoint {
    pub(super) fn default_dir() -> io::Result<PathBuf> {
        AppDirs::new()
            .map(|dirs| dirs.cache.join("control"))
            .ok_or_else(|| io::Error::other("no cache directory for the control endpoint"))
    }

    pub(super) fn register(&self, dir: &Path) -> io::Result<PathBuf> {
        fs::create_dir_all(dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
        }
        let path = dir.join(format!("{}.json", self.port));
        write_atomically(&path, &serde_json::to_vec(self).map_err(io::Error::other)?)?;
        Ok(path)
    }

    pub(super) fn registered(dir: &Path) -> Vec<(PathBuf, Self)> {
        let Ok(entries) = fs::read_dir(dir) else {
            return Vec::new();
        };
        entries
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                let endpoint = serde_json::from_slice(&fs::read(&path).ok()?).ok()?;
                Some((path, endpoint))
            })
            .collect()
    }

    /// The token never crosses the socket: each side hashes it with the other's fresh nonce, so a port reused by another program learns nothing.
    pub(super) fn proof(&self, party: Party, nonce: &str) -> String {
        let party = match party {
            Party::App => "app",
            Party::Caller => "caller",
        };
        hex_sha256(format!("{}:{party}:{nonce}", self.token).as_bytes())
    }

    /// `ConnectionRefused` when nothing listens, `PermissionDenied` when the listener is not the app that registered.
    pub(super) fn call(&self, request: &Request, timeout: Duration) -> io::Result<Reply> {
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, self.port));
        let stream = TcpStream::connect_timeout(&address, HANDSHAKE_TIMEOUT).map_err(|error| {
            // Windows reports a closed loopback port as a timeout rather than a refusal.
            if cfg!(windows) && error.kind() == io::ErrorKind::TimedOut {
                io::ErrorKind::ConnectionRefused.into()
            } else {
                error
            }
        })?;
        stream.set_write_timeout(Some(HANDSHAKE_TIMEOUT))?;
        let hello = Hello { nonce: nonce() };
        send(&stream, &hello)?;
        let challenge: Challenge = receive(&stream, Instant::now() + HANDSHAKE_TIMEOUT)?;
        if challenge.proof != self.proof(Party::App, &hello.nonce) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let envelope = Envelope {
            proof: self.proof(Party::Caller, &challenge.nonce),
            request: request.clone(),
        };
        send(&stream, &envelope)?;
        receive(&stream, Instant::now() + timeout)
    }
}
