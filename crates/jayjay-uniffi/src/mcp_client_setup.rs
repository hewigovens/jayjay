use jayjay_core::{JayError, McpClientSetup};

#[uniffi::remote(Record)]
pub struct McpClientSetup {
    pub id: String,
    pub name: String,
    pub snippet: String,
    pub config_file: Option<String>,
}

#[uniffi::export]
fn mcp_client_setups() -> Result<Vec<McpClientSetup>, JayError> {
    McpClientSetup::for_current_executable()
}
