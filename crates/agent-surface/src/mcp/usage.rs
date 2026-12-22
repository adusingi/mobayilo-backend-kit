//! What an MCP request puts in the usage report: the call (a registry tool,
//! `initialize` or `unknown`) and the client name. Only `initialize` and
//! `tools/call` are reported. The values are the ones that the dispatcher
//! uses ([`super::envelope`]); a notification runs nothing and gives no
//! report.

use serde_json::{Map, Value};

use super::methods::named_tool;
use crate::registry::Registry;

/// Where a modern (2026-07-28) request names its client.
const META_CLIENT_INFO: &str = "io.modelcontextprotocol/clientInfo";
/// Longest client name kept, in bytes.
const MAX_CLIENT_NAME: usize = 64;

/// The call and the client of a request, or `None` when it is not reported.
pub(super) fn target<B: ?Sized>(
    registry: &Registry<B>,
    method: &str,
    params: &Map<String, Value>,
) -> Option<(&'static str, Option<String>)> {
    match method {
        "initialize" => Some(("initialize", client_name(params.get("clientInfo")))),
        "tools/call" => {
            let call = named_tool(registry, params).map_or("unknown", |t| t.name);
            let info = params.get("_meta").and_then(|m| m.get(META_CLIENT_INFO));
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
