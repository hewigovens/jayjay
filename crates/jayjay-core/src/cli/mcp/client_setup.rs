use std::path::Path;

use jayjay_primitives::JAYJAY_MCP_COMMAND;
use serde_json::json;

use crate::{JayError, JayResult};

const SERVER_NAME: &str = "jayjay";

#[derive(Debug, Clone)]
pub struct McpClientSetup {
    pub id: String,
    pub name: String,
    pub snippet: String,
    pub config_file: Option<String>,
}

impl McpClientSetup {
    pub fn for_current_executable() -> JayResult<Vec<Self>> {
        let executable = std::env::current_exe().map_err(|error| {
            JayError::internal(format!("locate the JayJay executable: {error}"))
        })?;
        Ok(Self::all(&executable))
    }

    fn all(executable: &Path) -> Vec<Self> {
        let executable = executable.to_string_lossy();
        let command = shell_words::join([executable.as_ref(), JAYJAY_MCP_COMMAND]);
        let config = serde_json::to_string_pretty(&json!({
            "mcpServers": { SERVER_NAME: { "command": executable, "args": [JAYJAY_MCP_COMMAND] } }
        }))
        .expect("a JSON value serializes");
        let setup = |id: &str, name: &str, snippet: String, config_file: Option<&str>| Self {
            id: id.to_owned(),
            name: name.to_owned(),
            snippet,
            config_file: config_file.map(str::to_owned),
        };
        vec![
            setup(
                "claude-code",
                "Claude Code",
                format!("claude mcp add --scope user {SERVER_NAME} -- {command}"),
                None,
            ),
            setup(
                "claude-desktop",
                "Claude Desktop",
                config.clone(),
                Some("~/Library/Application Support/Claude/claude_desktop_config.json"),
            ),
            setup(
                "codex",
                "Codex",
                format!("codex mcp add {SERVER_NAME} -- {command}"),
                None,
            ),
            setup(
                "antigravity",
                "Antigravity",
                config,
                Some("~/.gemini/config/mcp_config.json"),
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_with_spaces_and_quotes_survives_the_shell_and_json() {
        let executable = Path::new("/Users/me/My \"Apps\"/JayJay.app/Contents/MacOS/JayJay");
        for setup in McpClientSetup::all(executable) {
            let launch = match setup.config_file {
                Some(_) => {
                    let config: serde_json::Value = serde_json::from_str(&setup.snippet).unwrap();
                    let server = &config["mcpServers"]["jayjay"];
                    vec![
                        server["command"].as_str().unwrap().to_owned(),
                        server["args"][0].as_str().unwrap().to_owned(),
                    ]
                }
                None => {
                    let words = shell_words::split(&setup.snippet).unwrap();
                    words[words.len() - 2..].to_vec()
                }
            };
            assert_eq!(
                launch,
                [executable.to_str().unwrap(), "mcp"],
                "{}",
                setup.id
            );
        }
    }
}
