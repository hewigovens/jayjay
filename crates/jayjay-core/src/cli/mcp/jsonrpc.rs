use serde::{Deserialize, Serialize};
use serde_json::Value;

pub(super) const JSONRPC_VERSION: &str = "2.0";

pub(super) const ERR_PARSE: i64 = -32700;
pub(super) const ERR_INVALID_REQUEST: i64 = -32600;
pub(super) const ERR_METHOD_NOT_FOUND: i64 = -32601;
pub(super) const ERR_INVALID_PARAMS: i64 = -32602;

#[derive(Debug, Deserialize)]
pub(super) struct RpcRequest {
    pub(super) jsonrpc: String,
    #[serde(default)]
    pub(super) id: Option<Value>,
    pub(super) method: String,
    #[serde(default)]
    pub(super) params: Value,
}

#[derive(Debug, Serialize)]
pub(super) struct RpcResponse {
    pub(super) jsonrpc: &'static str,
    pub(super) id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) error: Option<RpcError>,
}

impl RpcResponse {
    pub(super) fn ok(id: Value, result: Value) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION,
            id,
            result: Some(result),
            error: None,
        }
    }

    pub(super) fn err(id: Value, code: i64, message: impl Into<String>) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION,
            id,
            result: None,
            error: Some(RpcError {
                code,
                message: message.into(),
            }),
        }
    }
}

#[derive(Debug, Serialize)]
pub(super) struct RpcError {
    pub(super) code: i64,
    pub(super) message: String,
}
