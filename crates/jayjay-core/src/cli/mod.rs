mod dispatch;
mod import;
mod mcp;
mod parser;
mod review;
mod symbol;
mod workspace;

pub use dispatch::run_app_cli_command;
pub use mcp::{McpClientSetup, serve_mcp};

#[cfg(test)]
pub(crate) fn args(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}
