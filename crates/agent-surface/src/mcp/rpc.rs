//! The MCP rules for a JSON-RPC error: the two codes of MCP 2026-07-28,
//! the outcome code of the usage report, and the HTTP status that each era
//! wants. The error body itself is shared ([`crate::rpc`]).

use serde_json::{Value, json};

pub use crate::rpc::{
    FORBIDDEN, INTERNAL_ERROR, INVALID_PARAMS, INVALID_REQUEST, METHOD_NOT_FOUND, PARSE_ERROR,
    RATE_LIMITED, UNAUTHORIZED,
};

use super::{Era, PROTOCOL_VERSIONS};
use crate::http::Response;
pub(crate) use crate::rpc::RpcError;
use crate::text::cut;

/// HTTP headers missing or not matching the body (MCP 2026-07-28).
pub const HEADER_MISMATCH: i64 = -32020;
/// Unsupported protocol version (MCP 2026-07-28).
pub const UNSUPPORTED_PROTOCOL_VERSION: i64 = -32022;

/// `-32022` with the versions this server speaks.
pub(crate) fn unsupported_version(requested: &str) -> RpcError {
    let requested = cut(requested);
    RpcError {
        data: Some(json!({ "supported": PROTOCOL_VERSIONS, "requested": requested })),
        ..RpcError::new(
            UNSUPPORTED_PROTOCOL_VERSION,
            format!(
                "Unsupported protocol version {requested:?}; this server supports {}",
                PROTOCOL_VERSIONS.join(", ")
            ),
        )
    }
}

/// The stable outcome code of the usage report.
pub(crate) fn outcome(err: &RpcError) -> &'static str {
    match err.code {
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

/// The HTTP status. Modern clients (2026-07-28) get the statuses that the
/// spec names (400, 404 for an unknown method). Legacy clients get
/// method-level errors with 200, because their SDKs read a JSON-RPC error
/// only from a successful HTTP response. Auth and rate-limit errors are
/// HTTP-level in both eras.
pub(crate) fn status(err: &RpcError, era: Era) -> u16 {
    match (err.code, era) {
        (UNAUTHORIZED, _) => 401,
        (FORBIDDEN, _) => 403,
        (RATE_LIMITED, _) => 429,
        (PARSE_ERROR | INVALID_REQUEST | HEADER_MISMATCH | UNSUPPORTED_PROTOCOL_VERSION, _) => 400,
        (METHOD_NOT_FOUND, Era::Modern) => 404,
        (INVALID_PARAMS, Era::Modern) => 400,
        (_, Era::Legacy) => 200,
        (_, Era::Modern) => 500,
    }
}

/// The response in `era`, for request `id` (left out when unknown).
pub(crate) fn response(err: RpcError, id: Option<&Value>, era: Era) -> Response {
    let status = status(&err, era);
    err.response(id, status)
}
