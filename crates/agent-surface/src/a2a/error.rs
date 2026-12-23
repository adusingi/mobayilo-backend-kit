//! The A2A errors of the JSON-RPC binding (A2A 1.0, sections 5.4 and 9.5):
//! the codes, the `google.rpc.ErrorInfo` detail that each A2A error
//! carries, the `google.rpc.BadRequest` detail of invalid params, and the
//! outcome code of the usage report.

use serde_json::{Value, json};

use crate::rpc::{
    FORBIDDEN, INTERNAL_ERROR, INVALID_PARAMS, INVALID_REQUEST, METHOD_NOT_FOUND, PARSE_ERROR,
    RATE_LIMITED, RpcError, UNAUTHORIZED,
};

/// `TaskNotFoundError`: this server keeps no task.
pub const TASK_NOT_FOUND: i64 = -32001;
/// `PushNotificationNotSupportedError`.
pub const PUSH_NOTIFICATION_NOT_SUPPORTED: i64 = -32003;
/// `UnsupportedOperationError`: streaming, subscriptions, the extended card.
pub const UNSUPPORTED_OPERATION: i64 = -32004;
/// `ContentTypeNotSupportedError`: a `raw` or `url` part, or another media type.
pub const CONTENT_TYPE_NOT_SUPPORTED: i64 = -32005;
/// `VersionNotSupportedError`: an `A2A-Version` other than 1.0.
pub const VERSION_NOT_SUPPORTED: i64 = -32009;

/// The `domain` of the `ErrorInfo` of an A2A error.
const DOMAIN: &str = "a2a-protocol.org";

/// The reason of an A2A error code, as the standard names it.
fn reason(code: i64) -> &'static str {
    match code {
        TASK_NOT_FOUND => "TASK_NOT_FOUND",
        PUSH_NOTIFICATION_NOT_SUPPORTED => "PUSH_NOTIFICATION_NOT_SUPPORTED",
        UNSUPPORTED_OPERATION => "UNSUPPORTED_OPERATION",
        CONTENT_TYPE_NOT_SUPPORTED => "CONTENT_TYPE_NOT_SUPPORTED",
        _ => "VERSION_NOT_SUPPORTED",
    }
}

/// An A2A error with its `ErrorInfo` detail (`metadata` when not empty).
pub(super) fn a2a(code: i64, message: impl Into<String>, metadata: Option<Value>) -> RpcError {
    let mut info = json!({
        "@type": "type.googleapis.com/google.rpc.ErrorInfo",
        "reason": reason(code),
        "domain": DOMAIN,
    });
    if let Some(metadata) = metadata {
        info["metadata"] = metadata;
    }
    RpcError {
        data: Some(json!([info])),
        ..RpcError::new(code, message)
    }
}

/// `-32602` with a `BadRequest` detail that names the `field` and repeats
/// `message` as its description. Caller text in `message` is cut already.
pub(super) fn invalid(field: &str, message: impl Into<String>) -> RpcError {
    let message = message.into();
    RpcError {
        data: Some(json!([{
            "@type": "type.googleapis.com/google.rpc.BadRequest",
            "fieldViolations": [{ "field": field, "description": message }],
        }])),
        ..RpcError::new(INVALID_PARAMS, message)
    }
}

/// `-32603`, with no detail.
pub(super) fn internal() -> RpcError {
    RpcError::new(INTERNAL_ERROR, "Internal error; retry later")
}

/// The stable outcome code of the usage report.
pub(super) fn outcome(err: &RpcError) -> &'static str {
    match err.code {
        PARSE_ERROR => "parse_error",
        INVALID_REQUEST => "invalid_request",
        METHOD_NOT_FOUND => "method_not_found",
        INVALID_PARAMS => "invalid_params",
        TASK_NOT_FOUND => "task_not_found",
        PUSH_NOTIFICATION_NOT_SUPPORTED => "push_notification_not_supported",
        UNSUPPORTED_OPERATION => "unsupported_operation",
        CONTENT_TYPE_NOT_SUPPORTED => "content_type_not_supported",
        VERSION_NOT_SUPPORTED => "version_not_supported",
        UNAUTHORIZED => "unauthorized",
        FORBIDDEN => "forbidden",
        RATE_LIMITED => "rate_limited",
        _ => "internal_error",
    }
}
