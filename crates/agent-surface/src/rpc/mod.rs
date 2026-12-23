//! JSON-RPC 2.0 over one HTTP POST, as the MCP and A2A endpoints share it:
//! the error codes, the error and success bodies, the parse of one message,
//! the browser origin rule with its CORS headers, and the answers to a
//! refusal of the host or to a body that is too large.

pub(crate) mod browser;
pub(crate) mod envelope;
pub(crate) mod refusal;

use serde::Serialize;
use serde_json::value::RawValue;
use serde_json::{Value, json};

use crate::http::Response;

/// Invalid JSON.
pub const PARSE_ERROR: i64 = -32700;
/// Not a valid JSON-RPC request (also: a batch).
pub const INVALID_REQUEST: i64 = -32600;
/// Unknown method.
pub const METHOD_NOT_FOUND: i64 = -32601;
/// Bad params, unknown tool, missing modern `_meta` fields.
pub const INVALID_PARAMS: i64 = -32602;
/// The server failed.
pub const INTERNAL_ERROR: i64 = -32603;
/// No valid credential (HTTP 401). New codes stay outside the JSON-RPC
/// reserved range (-32768 to -32000); clients act on the HTTP status and
/// `WWW-Authenticate`, the code only names it.
pub const UNAUTHORIZED: i64 = -31401;
/// The credential may not call this (HTTP 403).
pub const FORBIDDEN: i64 = -31403;
/// Too many requests (HTTP 429).
pub const RATE_LIMITED: i64 = -31429;

/// A JSON-RPC error response in the making.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RpcError {
    /// The JSON-RPC error code.
    pub code: i64,
    /// What went wrong, for the client.
    pub message: String,
    /// Extra data, for example the supported protocol versions.
    pub data: Option<Value>,
}

impl RpcError {
    /// An error without data.
    pub fn new(code: i64, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            data: None,
        }
    }

    /// The response with this HTTP status, for request `id` (left out
    /// when `None`).
    pub fn response(self, id: Option<&Value>, status: u16) -> Response {
        let mut error = json!({ "code": self.code, "message": self.message });
        if let Some(data) = self.data {
            error["data"] = data;
        }
        let mut body = json!({ "jsonrpc": "2.0", "error": error });
        if let Some(id) = id {
            body["id"] = id.clone();
        }
        Response::json(status, &body).header("cache-control", "no-store")
    }
}

#[derive(Serialize)]
struct Success<'a> {
    jsonrpc: &'static str,
    id: &'a Value,
    result: &'a RawValue,
}

/// A successful response (200) to request `id`. `result` is embedded as it
/// is, so a tool output keeps its bytes.
pub(crate) fn result(id: &Value, result: &RawValue) -> Response {
    let body = Success {
        jsonrpc: "2.0",
        id,
        result,
    };
    Response::json(200, &body).header("cache-control", "no-store")
}
