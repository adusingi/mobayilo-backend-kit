//! The browser side of the MCP endpoint: the origin rule against DNS
//! rebinding, and the CORS preflight.

use crate::http::{Request, Response};

/// The answer to a CORS preflight.
pub(super) fn preflight() -> Response {
    Response::empty(204)
        .header("access-control-allow-methods", "POST, OPTIONS")
        .header(
            "access-control-allow-headers",
            "Content-Type, Accept, Authorization, MCP-Protocol-Version, Mcp-Method, \
             Mcp-Name, Mcp-Session-Id, Last-Event-ID",
        )
        .header("access-control-max-age", "86400")
}

/// A browser origin may call the endpoint when it is the own origin, a
/// loopback development tool (MCP Inspector and the like), or listed.
/// Agents outside a browser send no `Origin`.
pub(super) fn allowed(req: &Request, origin: &str, allowed: &[&str]) -> bool {
    origin == req.origin || is_loopback(origin) || allowed.contains(&origin)
}

/// `http(s)://localhost`, `127.0.0.1` or `[::1]`, with any port.
fn is_loopback(origin: &str) -> bool {
    let Some(rest) = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))
    else {
        return false;
    };
    let end = if rest.starts_with('[') {
        rest.find(']').map_or(rest.len(), |i| i + 1)
    } else {
        rest.find(':').unwrap_or(rest.len())
    };
    let (host, port) = rest.split_at(end);
    let port_ok = port.is_empty()
        || port.strip_prefix(':').is_some_and(|p| {
            !p.is_empty() && p.len() <= 5 && p.bytes().all(|b| b.is_ascii_digit())
        });
    matches!(host, "localhost" | "127.0.0.1" | "[::1]") && port_ok
}
