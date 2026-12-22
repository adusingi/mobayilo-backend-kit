//! A stateless MCP server over Streamable HTTP, a thin adapter over the
//! registry.
//!
//! Dual-era, as MCP 2026-07-28 allows:
//! - **Modern** (2026-07-28): every request carries
//!   `params._meta["io.modelcontextprotocol/protocolVersion"]` and the
//!   `MCP-Protocol-Version`, `Mcp-Method` and (for `tools/call`) `Mcp-Name`
//!   headers, which must match the body. Results carry `resultType`.
//! - **Legacy** (2025-11-25, 2025-06-18, 2025-03-26): `initialize`, then
//!   plain requests. No session is minted (`Mcp-Session-Id` is ignored).
//!
//! `Mcp-Method` and `Mcp-Name` must match the body whenever they are present,
//! in both eras, and each MCP header may appear once.
//!
//! One JSON-RPC message per POST, answered with one JSON object (no SSE);
//! notifications get 202 and run nothing. Batches are refused (400,
//! `-32600`), although 2025-03-26 says that a server MUST receive them: a
//! batch would let one request that the host counted and checked run many
//! calls. `GET` and `DELETE` get 405.
//!
//! A browser `Origin` must be the own origin ([`Request::origin`]), a
//! loopback origin or in the allowlist, else 403. This defence against DNS
//! rebinding holds only when `Request::origin` is the configured public
//! origin of the service: an origin built from the `Host` header is the
//! attacker's own origin in a rebinding attack.

mod envelope;
mod era;
mod methods;
mod origin;
mod rpc;
mod usage;

pub use rpc::{
    FORBIDDEN, HEADER_MISMATCH, INTERNAL_ERROR, INVALID_PARAMS, INVALID_REQUEST, METHOD_NOT_FOUND,
    PARSE_ERROR, RATE_LIMITED, UNAUTHORIZED, UNSUPPORTED_PROTOCOL_VERSION,
};

use serde_json::{Value, json};

use crate::http::{
    Admission, Answer, Context, Interface, MAX_BODY_BYTES, Report, Request, Response,
};
use crate::registry::Registry;
use crate::text::cut;
use envelope::{Failure, Message};
use methods::{Call, Fail};
use rpc::RpcError;

/// The current MCP revision: per-request `_meta`, no handshake.
pub const MODERN_VERSION: &str = "2026-07-28";
/// Older revisions, served after an `initialize` handshake, newest first.
pub const LEGACY_VERSIONS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];
/// Every revision that the server speaks, newest first.
pub const PROTOCOL_VERSIONS: [&str; 4] = [
    MODERN_VERSION,
    LEGACY_VERSIONS[0],
    LEGACY_VERSIONS[1],
    LEGACY_VERSIONS[2],
];

/// Which protocol generation a request follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Era {
    /// 2026-07-28: per-request `_meta`, no handshake.
    Modern,
    /// 2025-11-25 and older: `initialize` handshake.
    Legacy,
}

/// Handle a request to the MCP path.
pub(crate) async fn handle<B: ?Sized>(
    registry: &Registry<B>,
    req: &Request,
    cx: &Context<'_, B>,
) -> Answer {
    let origin = req.header("origin").map(str::to_owned);
    if let Some(o) = origin.as_deref()
        && !origin::allowed(req, o, cx.allowed_origins)
    {
        // The spec's MUST: 403, a JSON-RPC error without id, no CORS headers.
        let err = RpcError::new(INVALID_REQUEST, format!("Origin {} is not allowed", cut(o)));
        let res = err.into_response(None, Era::Modern);
        return Answer {
            response: Response { status: 403, ..res },
            report: None,
        };
    }
    let (res, report) = match req.method.as_str() {
        "OPTIONS" => (origin::preflight(), None),
        "POST" => post(registry, req, cx).await,
        _ => (Response::empty(405).header("allow", "POST, OPTIONS"), None),
    };
    // Only allowed origins get here. The crate reads no cookie, so CORS
    // can be open; a browser origin is echoed.
    let res = res
        .header(
            "access-control-allow-origin",
            origin.unwrap_or_else(|| "*".to_owned()),
        )
        .header("access-control-expose-headers", "WWW-Authenticate")
        .header("vary", "Origin");
    Answer {
        response: res,
        report,
    }
}

async fn post<B: ?Sized>(
    registry: &Registry<B>,
    req: &Request,
    cx: &Context<'_, B>,
) -> (Response, Option<Report>) {
    let limited = match cx.admission {
        Admission::RateLimited { retry_after_secs } => Some(*retry_after_secs),
        _ => None,
    };
    if req.body.len() > MAX_BODY_BYTES {
        let res = limited.map_or_else(
            || {
                let err = RpcError::new(
                    INVALID_REQUEST,
                    format!("Body is larger than {MAX_BODY_BYTES} bytes"),
                );
                Response {
                    status: 413,
                    ..err.into_response(None, Era::Modern)
                }
            },
            rate_limited,
        );
        return (res, None);
    }
    let parsed = envelope::parse(&req.body);
    let target = match &parsed {
        Ok(Message::Request(c)) => usage::target(registry, &c.method, &c.params),
        _ => None,
    };
    let (res, outcome) = match (limited, parsed) {
        (Some(secs), _) => (rate_limited(secs), "rate_limited"),
        (None, Err((id, era, fail))) => fail_response(registry, id.as_ref(), era, fail),
        (None, Ok(Message::Notification)) => (Response::empty(202), "ok"),
        (None, Ok(Message::Request(c))) => match request(registry, req, cx, c).await {
            Ok(done) => done,
            Err((id, era, fail)) => fail_response(registry, id.as_ref(), era, fail),
        },
    };
    let report = target.map(|(call, client)| Report {
        call,
        interface: Interface::Mcp,
        outcome,
        client,
    });
    (res, report)
}

/// 429 with `Retry-After`.
fn rate_limited(retry_after_secs: u32) -> Response {
    let err = RpcError::new(
        RATE_LIMITED,
        format!("Too many requests; retry after {retry_after_secs} seconds"),
    );
    err.into_response(None, Era::Modern)
        .header("retry-after", retry_after_secs.to_string())
}

/// The tool that an MCP request body calls: a `tools/call` request (not a
/// notification) of a registry tool, read as the dispatcher reads it.
pub(crate) fn target<B: ?Sized>(
    registry: &Registry<B>,
    body: &[u8],
) -> Option<&'static crate::ToolDef<B>> {
    if body.len() > MAX_BODY_BYTES {
        return None;
    }
    match envelope::parse(body).ok()? {
        Message::Request(c) if c.method == "tools/call" => methods::named_tool(registry, &c.params),
        _ => None,
    }
}

fn fail_response<B: ?Sized>(
    registry: &Registry<B>,
    id: Option<&Value>,
    era: Era,
    fail: Fail,
) -> (Response, &'static str) {
    let err = match fail {
        Fail::Rpc(err) => err,
        Fail::NeedsToken(message) => {
            let challenge = registry.service.token.challenge.to_owned();
            return auth_error(UNAUTHORIZED, &message, Some(challenge), id, era);
        }
    };
    let outcome = err.outcome();
    (err.into_response(id, era), outcome)
}

/// A 401 or 403 JSON-RPC error with `data.code` and an optional challenge.
fn auth_error(
    code: i64,
    message: &str,
    challenge: Option<String>,
    id: Option<&Value>,
    era: Era,
) -> (Response, &'static str) {
    let err = RpcError {
        data: Some(
            json!({ "code": if code == UNAUTHORIZED { "unauthorized" } else { "forbidden" } }),
        ),
        ..RpcError::new(code, message)
    };
    let outcome = err.outcome();
    let res = err.into_response(id, era);
    let res = match challenge {
        Some(c) => res.header("www-authenticate", c),
        None => res,
    };
    (res, outcome)
}

async fn request<B: ?Sized>(
    registry: &Registry<B>,
    req: &Request,
    cx: &Context<'_, B>,
    c: envelope::Call,
) -> Result<(Response, &'static str), Failure> {
    let envelope::Call { id, method, params } = c;
    let (method, params) = (method.as_str(), &params);
    let failure = |era, fail| (Some(id.clone()), era, fail);
    let era =
        era::select_era(req, method, params).map_err(|e| failure(Era::Modern, Fail::Rpc(e)))?;
    match cx.admission {
        Admission::Unauthorized { challenge } => {
            let message = "A valid credential is required";
            return Ok(auth_error(
                UNAUTHORIZED,
                message,
                Some(challenge.clone()),
                Some(&id),
                era,
            ));
        }
        Admission::Forbidden => {
            let message = "This credential may not call this";
            return Ok(auth_error(FORBIDDEN, message, None, Some(&id), era));
        }
        _ => {}
    }
    let call = Call {
        registry,
        cx,
        origin: &req.origin,
        era,
    };
    let (result, outcome) = methods::call(&call, method, params)
        .await
        .map_err(|f| failure(era, f))?;
    Ok((rpc::result(&id, &result), outcome))
}
