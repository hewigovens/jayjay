mod dispatch;
mod import;
mod jsonrpc;
mod mcp;
mod parser;
mod review;
#[cfg(feature = "review-server")]
mod review_server;
mod workspace;

pub use dispatch::{run_app_cli_command, run_review_command};
pub use mcp::{McpClientSetup, serve_mcp};
#[cfg(feature = "review-server")]
pub use review_server::serve_review;

#[cfg(test)]
pub(crate) fn args(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}
