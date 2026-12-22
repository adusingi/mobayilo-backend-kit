//! What an MCP message puts in the usage report: the call (a registry tool,
//! `initialize` or `unknown`) and the client name. Only `initialize` and
//! `tools/call` are reported.

use serde::Deserialize;
use serde_json::Value;

use crate::registry::Registry;

/// Where a modern (2026-07-28) request names its client.
const META_CLIENT_INFO: &str = "io.modelcontextprotocol/clientInfo";
/// Longest client name kept, in bytes.
const MAX_CLIENT_NAME: usize = 64;

/// The JSON-RPC fields that name the call; the rest is skipped.
#[derive(Deserialize)]
struct Message {
    method: String,
    #[serde(default)]
    params: Option<Params>,
}

#[derive(Deserialize)]
struct Params {
    #[serde(default)]
    name: Option<Value>,
    #[serde(default, rename = "clientInfo")]
    client_info: Option<Value>,
    #[serde(default, rename = "_meta")]
    meta: Option<Value>,
}

/// The call and the client of a message, or `None` when it is not reported.
pub(super) fn target<B: ?Sized>(
    registry: &Registry<B>,
    body: &[u8],
) -> Option<(&'static str, Option<String>)> {
    let msg: Message = serde_json::from_slice(body).ok()?;
    let params = msg.params;
    match msg.method.as_str() {
        "initialize" => {
            let info = params.as_ref().and_then(|p| p.client_info.as_ref());
            Some(("initialize", client_name(info)))
        }
        "tools/call" => {
            let name = params.as_ref().and_then(|p| p.name.as_ref());
            let call = name
                .and_then(Value::as_str)
                .and_then(|n| registry.tool(n))
                .map_or("unknown", |t| t.name);
            let info = params
                .as_ref()
                .and_then(|p| p.meta.as_ref())
                .and_then(|m| m.get(META_CLIENT_INFO));
            Some((call, client_name(info)))
        }
        _ => None,
    }
}

/// `clientInfo.name` as stored: printable ASCII only, at most
/// [`MAX_CLIENT_NAME`] bytes, trimmed; `None` when nothing is left.
fn client_name(info: Option<&Value>) -> Option<String> {
    let name = info?.get("name")?.as_str()?;
    let clean: String = name
        .chars()
        .filter(|c| c.is_ascii_graphic() || *c == ' ')
        .take(MAX_CLIENT_NAME)
        .collect();
    let clean = clean.trim();
    (!clean.is_empty()).then(|| clean.to_owned())
}
