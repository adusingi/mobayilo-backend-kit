//! The JSON-RPC message of one POST, parsed once. The dispatcher, the usage
//! report and [`Registry::target`](crate::Registry::target) all read this
//! value, so they cannot disagree about the call (a repeated key counts
//! once, with its last value).

use serde_json::{Map, Value};

use super::{INVALID_PARAMS, INVALID_REQUEST, PARSE_ERROR, RpcError};
use crate::text::cut;

/// One JSON-RPC message.
pub(crate) enum Message {
    /// A notification (no `id`).
    Notification,
    /// A request with a valid `id`.
    Request(Call),
}

/// The fields of a request that the dispatcher uses.
pub(crate) struct Call {
    /// A string or an integer.
    pub id: Value,
    /// The method.
    pub method: String,
    /// `params`, or an empty object.
    pub params: Map<String, Value>,
}

/// A message that is not valid: its id (when known) and the error.
pub(crate) type Invalid = (Option<Value>, RpcError);

fn invalid(id: Option<&Value>, code: i64, message: impl Into<String>) -> Invalid {
    (id.cloned(), RpcError::new(code, message))
}

/// Parse `body` as one JSON-RPC 2.0 message.
pub(crate) fn parse(body: &[u8]) -> Result<Message, Invalid> {
    let body: Value = serde_json::from_slice(body).map_err(|e| {
        invalid(
            None,
            PARSE_ERROR,
            format!("Parse error: {}", cut(&e.to_string())),
        )
    })?;
    let Value::Object(mut msg) = body else {
        let what = if body.is_array() {
            "Batches are not supported; send one JSON-RPC message per POST"
        } else {
            "Expected a JSON-RPC request object"
        };
        return Err(invalid(None, INVALID_REQUEST, what));
    };
    let id = msg.get("id").filter(|v| !v.is_null()).cloned();
    let version_ok = msg.get("jsonrpc").and_then(Value::as_str) == Some("2.0");
    let method = match (version_ok, msg.remove("method")) {
        (true, Some(Value::String(m))) => m,
        _ => {
            return Err(invalid(
                id.as_ref(),
                INVALID_REQUEST,
                "Expected {\"jsonrpc\": \"2.0\", \"method\": …}",
            ));
        }
    };
    let Some(id) = id else {
        if msg.contains_key("id") {
            return Err(invalid(None, INVALID_REQUEST, "id must not be null"));
        }
        return Ok(Message::Notification);
    };
    if !(id.is_string() || id.is_i64() || id.is_u64()) {
        return Err(invalid(
            None,
            INVALID_REQUEST,
            "id must be a string or an integer",
        ));
    }
    let params = match msg.remove("params") {
        None => Map::new(),
        Some(Value::Object(p)) => p,
        Some(_) => {
            return Err(invalid(
                Some(&id),
                INVALID_PARAMS,
                "params must be an object",
            ));
        }
    };
    Ok(Message::Request(Call { id, method, params }))
}
