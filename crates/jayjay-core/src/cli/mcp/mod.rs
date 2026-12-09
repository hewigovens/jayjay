mod jsonrpc;
mod protocol;
#[cfg(target_os = "macos")]
mod scripting;
mod server;
mod tools;

pub(super) use server::run_cli;
pub use server::serve_mcp;
