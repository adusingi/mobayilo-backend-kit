//! JSON-RPC 2.0 errors and responses, with the HTTP status that each era wants.

use serde::Serialize;
use serde_json::value::RawValue;
use serde_json::{Value, json};

use super::{Era, PROTOCOL_VERSIONS};
use crate::http::Response;
use crate::text::cut;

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
/// HTTP headers missing or not matching the body (MCP 2026-07-28).
pub const HEADER_MISMATCH: i64 = -32020;
/// Unsupported protocol version (MCP 2026-07-28).
pub const UNSUPPORTED_PROTOCOL_VERSION: i64 = -32022;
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

    /// `-32022` with the versions this server speaks.
    pub fn unsupported_version(requested: &str) -> Self {
        let requested = cut(requested);
        Self {
            data: Some(json!({ "supported": PROTOCOL_VERSIONS, "requested": requested })),
            ..Self::new(
                UNSUPPORTED_PROTOCOL_VERSION,
                format!(
                    "Unsupported protocol version {requested:?}; this server supports {}",
                    PROTOCOL_VERSIONS.join(", ")
                ),
            )
        }
    }

    /// The stable outcome code of the usage report.
    pub fn outcome(&self) -> &'static str {
        match self.code {
            PARSE_ERROR => "parse_error",
            INVALID_REQUEST => "invalid_request",
            METHOD_NOT_FOUND => "method_not_found",
            INVALID_PARAMS => "invalid_params",
            HEADER_MISMATCH => "header_mismatch",
            UNSUPPORTED_PROTOCOL_VERSION => "unsupported_protocol_version",
            UNAUTHORIZED => "unauthorized",
            FORBIDDEN => "forbidden",
            RATE_LIMITED => "rate_limited",
            _ => "internal_error",
        }
    }

    /// The HTTP status. Modern clients (2026-07-28) get the statuses that
    /// the spec names (400, 404 for an unknown method). Legacy clients get
    /// method-level errors with 200, because their SDKs read a JSON-RPC
    /// error only from a successful HTTP response. Auth and rate-limit errors
    /// are HTTP-level in both eras.
    pub fn status(&self, era: Era) -> u16 {
        match (self.code, era) {
            (UNAUTHORIZED, _) => 401,
            (FORBIDDEN, _) => 403,
            (RATE_LIMITED, _) => 429,
            (PARSE_ERROR | INVALID_REQUEST | HEADER_MISMATCH | UNSUPPORTED_PROTOCOL_VERSION, _) => {
                400
            }
            (METHOD_NOT_FOUND, Era::Modern) => 404,
            (INVALID_PARAMS, Era::Modern) => 400,
            (_, Era::Legacy) => 200,
            (_, Era::Modern) => 500,
        }
    }

    /// The response, for request `id` (left out when unknown).
    pub fn into_response(self, id: Option<&Value>, era: Era) -> Response {
        let status = self.status(era);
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

/// A successful response to request `id`.
pub(crate) fn result(id: &Value, result: &RawValue) -> Response {
    let body = Success {
        jsonrpc: "2.0",
        id,
        result,
    };
    Response::json(200, &body).header("cache-control", "no-store")
}
