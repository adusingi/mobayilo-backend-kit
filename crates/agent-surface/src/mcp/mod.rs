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
//! loopback origin or in the allowlist, else 403 ([`crate::rpc::browser`]). This defence against DNS
//! rebinding holds only when `Request::origin` is the configured public
//! origin of the service: an origin built from the `Host` header is the
//! attacker's own origin in a rebinding attack.

mod era;
mod methods;
mod rpc;
mod usage;

pub use rpc::{
    FORBIDDEN, HEADER_MISMATCH, INTERNAL_ERROR, INVALID_PARAMS, INVALID_REQUEST, METHOD_NOT_FOUND,
    PARSE_ERROR, RATE_LIMITED, UNAUTHORIZED, UNSUPPORTED_PROTOCOL_VERSION,
};

use serde_json::{Value, json};

use crate::http::{Answer, Context, Interface, Report, Request, Response};
use crate::registry::Registry;
use crate::rpc::envelope::{self, Message};
use crate::rpc::{browser, refusal};
use methods::{Call, Fail};

/// The request headers that a browser may send to the MCP endpoint.
const ALLOW_HEADERS: &str = "Content-Type, Accept, Authorization, MCP-Protocol-Version, \
                             Mcp-Method, Mcp-Name, Mcp-Session-Id, Last-Event-ID";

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

/// A failure before dispatch: the id (when known), the era of the answer
/// and the error.
type Failure = (Option<Value>, Era, Fail);

/// Handle a request to the MCP path.
pub(crate) async fn handle<B: ?Sized>(
    registry: &Registry<B>,
    req: &Request,
    cx: &Context<'_, B>,
) -> Answer {
    // The spec's MUST: 403, a JSON-RPC error without id, no CORS headers.
    let origin = match browser::guard(req, cx.allowed_origins) {
        Ok(origin) => origin,
        Err(response) => {
            return Answer {
                response,
                report: None,
            };
        }
    };
    let (res, report) = match req.method.as_str() {
        "OPTIONS" => (browser::preflight(ALLOW_HEADERS), None),
        "POST" => post(registry, req, cx).await,
        _ => (Response::empty(405).header("allow", "POST, OPTIONS"), None),
    };
    Answer {
        response: browser::cors(res, origin),
        report,
    }
}

async fn post<B: ?Sized>(
    registry: &Registry<B>,
    req: &Request,
    cx: &Context<'_, B>,
) -> (Response, Option<Report>) {
    if let Some(res) = refusal::oversized(req.body.len(), cx.admission, None) {
        return (res, None);
    }
    let parsed = envelope::parse(&req.body);
    let target = match &parsed {
        Ok(Message::Request(c)) => usage::target(registry, &c.method, &c.params),
        _ => None,
    };
    let (res, outcome) = match (refusal::limit(cx.admission), parsed) {
        (Some(secs), _) => (refusal::rate_limited(secs, None), "rate_limited"),
        // A host reads no body of a caller that it refused: say why, not "parse error".
        (None, Err((id, err))) => match refusal::denied(cx.admission) {
            Some(denied) => auth_error(denied, id.as_ref()),
            None => fail_response(registry, id.as_ref(), Era::Modern, Fail::Rpc(err)),
        },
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

/// The tool that an MCP request body calls: a `tools/call` request (not a
/// notification) of a registry tool, read as the dispatcher reads it.
pub(crate) fn target<B: ?Sized>(
    registry: &Registry<B>,
    body: &[u8],
) -> Option<&'static crate::ToolDef<B>> {
    if body.len() > crate::MAX_BODY_BYTES {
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
            return auth_error(refusal::needs_credential(&message, challenge), id);
        }
    };
    let outcome = rpc::outcome(&err);
    (rpc::response(err, id, era), outcome)
}

/// A 401 or 403 JSON-RPC error with `data.code` and an optional challenge.
fn auth_error(mut denied: refusal::Denied, id: Option<&Value>) -> (Response, &'static str) {
    let code = if denied.error.code == UNAUTHORIZED {
        "unauthorized"
    } else {
        "forbidden"
    };
    denied.error.data = Some(json!({ "code": code }));
    let outcome = rpc::outcome(&denied.error);
    (denied.response(id), outcome)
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
    if let Some(denied) = refusal::denied(cx.admission) {
        return Ok(auth_error(denied, Some(&id)));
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
    Ok((crate::rpc::result(&id, &result), outcome))
}
