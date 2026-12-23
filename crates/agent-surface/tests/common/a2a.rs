//! Request builders for the A2A endpoint (`/a2a`, JSON-RPC, A2A 1.0).

use agent_surface::Request;
use serde_json::{Value, json};

use super::ORIGIN;

/// A POST to `/a2a` with `A2A-Version: 1.0` and this JSON-RPC body.
pub fn post(body: &Value) -> Request {
    raw(&body.to_string()).with_header("A2A-Version", "1.0")
}

/// A POST to `/a2a` with this raw body and no version header.
pub fn raw(body: &str) -> Request {
    Request::new("POST", ORIGIN, "/a2a")
        .with_header("content-type", "application/json")
        .with_body(body.as_bytes().to_vec())
}

/// A JSON-RPC request (id 1) of `method` with `params`.
pub fn rpc(method: &str, params: Value) -> Request {
    post(&json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }))
}

/// A user message with these parts.
pub fn message(parts: Value) -> Value {
    json!({ "messageId": "m-1", "role": "ROLE_USER", "parts": parts })
}

/// `SendMessage` of a user message with these parts.
pub fn send_parts(parts: Value) -> Request {
    rpc("SendMessage", json!({ "message": message(parts) }))
}

/// The data part that names `skill` with `input`.
pub fn skill_part(skill: &str, input: Value) -> Value {
    json!({ "data": { "skill": skill, "input": input } })
}

/// `SendMessage` of one data part that calls `skill` with `input`.
pub fn call(skill: &str, input: Value) -> Request {
    send_parts(json!([skill_part(skill, input)]))
}

/// `SendMessage` of one text part.
pub fn text(text: &str) -> Request {
    send_parts(json!([{ "text": text }]))
}

/// The `save_item` input of the tests.
pub fn save_input() -> Value {
    json!({ "id": 7, "slug": "plane", "title": "Plane", "tags": [] })
}

/// The JSON-RPC error code of a body (`null` for a result).
pub fn code(v: &Value) -> Value {
    v["error"]["code"].clone()
}
