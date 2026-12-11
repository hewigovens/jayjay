use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::Instant;

use serde::Serialize;
use serde::de::DeserializeOwned;

const MAX_MESSAGE_BYTES: usize = 1 << 20;

pub(super) fn nonce() -> String {
    format!("{:032x}", rand::random::<u128>())
}

pub(super) fn send(mut stream: &TcpStream, message: &impl Serialize) -> io::Result<()> {
    let mut line = serde_json::to_vec(message).map_err(io::Error::other)?;
    line.push(b'\n');
    stream.write_all(&line)
}

/// Reads one line; the two sides take turns, so nothing follows the newline until this side has answered.
pub(super) fn receive<T: DeserializeOwned>(
    mut stream: &TcpStream,
    deadline: Instant,
) -> io::Result<T> {
    let mut line = Vec::new();
    let mut chunk = [0; 4096];
    loop {
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .filter(|remaining| !remaining.is_zero())
            .ok_or(io::ErrorKind::TimedOut)?;
        stream.set_read_timeout(Some(remaining))?;
        let read = stream.read(&mut chunk)?;
        if read == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        line.extend_from_slice(&chunk[..read]);
        if let Some(end) = line.iter().position(|byte| *byte == b'\n') {
            return serde_json::from_slice(&line[..end])
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error));
        }
        if line.len() > MAX_MESSAGE_BYTES {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
}
