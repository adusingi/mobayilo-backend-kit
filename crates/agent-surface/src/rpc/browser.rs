//! The browser side of a JSON-RPC endpoint: the origin rule against DNS
//! rebinding, the CORS headers of an answer and the CORS preflight.
//!
//! A browser `Origin` must be the own origin ([`Request::origin`]), a
//! loopback origin or in the allowlist of the host, else 403. This defence
//! holds only when `Request::origin` is the configured public origin of the
//! service: an origin built from the `Host` header is the attacker's own
//! origin in a rebinding attack.

use super::{INVALID_REQUEST, RpcError};
use crate::http::{Request, Response};
use crate::text::cut;

/// The browser origin of `req`, when it may call the endpoint (`Ok(None)`:
/// no `Origin`, an agent outside a browser). `Err`: the 403 to send, a
/// JSON-RPC error without id and without CORS headers.
pub(crate) fn guard(req: &Request, allowed: &[&str]) -> Result<Option<String>, Response> {
    let Some(origin) = req.header("origin") else {
        return Ok(None);
    };
    if is_allowed(req, origin, allowed) {
        return Ok(Some(origin.to_owned()));
    }
    let err = RpcError::new(
        INVALID_REQUEST,
        format!("Origin {} is not allowed", cut(origin)),
    );
    Err(err.response(None, 403))
}

/// The CORS headers of an answer to an allowed caller. The crate reads no
/// cookie, so CORS can be open; a browser origin is echoed, and a shared
/// cache must key on it (`Vary: Origin`).
pub(crate) fn cors(res: Response, origin: Option<String>) -> Response {
    res.header(
        "access-control-allow-origin",
        origin.unwrap_or_else(|| "*".to_owned()),
    )
    .header("access-control-expose-headers", "WWW-Authenticate")
    .header("vary", "Origin")
}

/// The answer to a CORS preflight that allows `POST` with these request
/// headers.
pub(crate) fn preflight(allow_headers: &str) -> Response {
    Response::empty(204)
        .header("access-control-allow-methods", "POST, OPTIONS")
        .header("access-control-allow-headers", allow_headers)
        .header("access-control-max-age", "86400")
}

/// A browser origin may call the endpoint when it is the own origin, a
/// loopback development tool (MCP Inspector and the like), or listed.
fn is_allowed(req: &Request, origin: &str, allowed: &[&str]) -> bool {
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
