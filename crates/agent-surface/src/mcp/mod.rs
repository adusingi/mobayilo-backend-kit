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
//! One JSON-RPC message per POST, answered with one JSON object (no SSE);
//! notifications get 202; batches are refused. `GET` and `DELETE` get 405.
//! A browser `Origin` must be the own origin, a loopback origin or in the
//! allowlist (DNS rebinding defence), else 403.

mod era;
mod methods;
mod origin;
mod rpc;
mod usage;

pub use rpc::{
    FORBIDDEN, HEADER_MISMATCH, INTERNAL_ERROR, INVALID_PARAMS, INVALID_REQUEST, METHOD_NOT_FOUND,
    PARSE_ERROR, RATE_LIMITED, UNAUTHORIZED, UNSUPPORTED_PROTOCOL_VERSION,
};

use serde_json::{Map, Value, json};

use crate::http::{
    Admission, Answer, Context, Interface, MAX_BODY_BYTES, Report, Request, Response,
};
use crate::registry::Registry;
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
        let err = RpcError::new(INVALID_REQUEST, format!("Origin {o} is not allowed"));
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
    let small = req.body.len() <= MAX_BODY_BYTES;
    let target = if small {
        usage::target(registry, &req.body)
    } else {
        None
    };
    let (res, outcome) = if let Admission::RateLimited { retry_after_secs } = cx.admission {
        let err = RpcError::new(
            RATE_LIMITED,
            format!("Too many requests; retry after {retry_after_secs} seconds"),
        );
        let res = err.into_response(None, Era::Modern);
        (
            res.header("retry-after", retry_after_secs.to_string()),
            "rate_limited",
        )
    } else if !small {
        let err = RpcError::new(
            INVALID_REQUEST,
            format!("Body is larger than {MAX_BODY_BYTES} bytes"),
        );
        let res = err.into_response(None, Era::Modern);
        (Response { status: 413, ..res }, "payload_too_large")
    } else {
        match message(registry, req, cx).await {
            Ok(done) => done,
            Err((id, era, fail)) => fail_response(registry, id.as_ref(), era, fail),
        }
    };
    let report = target.map(|(call, client)| Report {
        call,
        interface: Interface::Mcp,
        outcome,
        client,
    });
    (res, report)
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

type Failure = (Option<Value>, Era, Fail);

fn invalid(id: Option<&Value>, code: i64, message: impl Into<String>) -> Failure {
    let err = RpcError::new(code, message);
    (id.cloned(), Era::Modern, Fail::Rpc(err))
}

async fn message<B: ?Sized>(
    registry: &Registry<B>,
    req: &Request,
    cx: &Context<'_, B>,
) -> Result<(Response, &'static str), Failure> {
    let body: Value = serde_json::from_slice(&req.body)
        .map_err(|e| invalid(None, PARSE_ERROR, format!("Parse error: {e}")))?;
    let Value::Object(msg) = body else {
        let what = if body.is_array() {
            "Batches are not supported; send one JSON-RPC message per POST"
        } else {
            "Expected a JSON-RPC request object"
        };
        return Err(invalid(None, INVALID_REQUEST, what));
    };
    let id = msg.get("id").filter(|v| !v.is_null()).cloned();
    let method = match (
        msg.get("jsonrpc").and_then(Value::as_str),
        msg.get("method"),
    ) {
        (Some("2.0"), Some(Value::String(m))) => m.as_str(),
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
        // A notification (for example notifications/initialized): accepted, ignored.
        return Ok((Response::empty(202), "ok"));
    };
    if !(id.is_string() || id.is_i64() || id.is_u64()) {
        return Err(invalid(
            None,
            INVALID_REQUEST,
            "id must be a string or an integer",
        ));
    }
    let empty = Map::new();
    let params = match msg.get("params") {
        None => &empty,
        Some(Value::Object(p)) => p,
        Some(_) => {
            return Err(invalid(
                Some(&id),
                INVALID_PARAMS,
                "params must be an object",
            ));
        }
    };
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
