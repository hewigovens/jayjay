mod client_setup;
#[cfg(not(target_os = "macos"))]
mod control;
mod jsonrpc;
mod protocol;
#[cfg(target_os = "macos")]
mod scripting;
mod server;
mod tools;

pub use client_setup::McpClientSetup;
pub(super) use server::run_cli;
pub use server::serve_mcp;
