//! An A2A 1.0 server over the JSON-RPC binding, a thin adapter over the
//! registry: a message names a tool and its input, and the answer is a
//! finished task with the result. Nothing is stored and nothing streams.
//!
//! The checks run in the order of `/mcp`, with the same code
//! ([`crate::rpc`]): the browser origin, the body size (64 KiB), the rate
//! limit of the host, the JSON-RPC parse (one request; no batches), the
//! `A2A-Version`, the host's refusal of the caller, then the method. A body
//! that is not valid gets the refusal too, because a host may leave out the
//! body of a caller that it refused. A token tool runs only with
//! [`Admission::Allowed`]. A notification (no `id`)
//! runs nothing and gets 202 with no body, as JSON-RPC 2.0 says.
//!
//! A JSON-RPC result or error is HTTP 200, as the binding wants; a refusal
//! of the host is 401 (with `WWW-Authenticate`), 403 or 429 (with
//! `Retry-After`), a large body 413 and another HTTP method 405, as at
//! `/mcp`.
//!
//! [`Admission::Allowed`]: crate::Admission::Allowed

mod answer;
mod error;
mod list;
mod message;
mod methods;
mod version;

#[cfg(all(test, feature = "testkit"))]
mod tests;

pub use error::{
    CONTENT_TYPE_NOT_SUPPORTED, PUSH_NOTIFICATION_NOT_SUPPORTED, TASK_NOT_FOUND,
    UNSUPPORTED_OPERATION, VERSION_NOT_SUPPORTED,
};
pub use version::HEADER as VERSION_HEADER;

#[cfg(feature = "testkit")]
pub(crate) use message::{Ask, integral, read as read_message};

use serde_json::Value;

use crate::http::{Answer, Context, Interface, Report, Request, Response};
use crate::registry::Registry;
use crate::rpc::envelope::{self, Message};
use crate::rpc::{RpcError, browser, refusal};
use answer::Fill;
use methods::{Call, Fail};

/// The A2A protocol version that this server speaks.
pub const PROTOCOL_VERSION: &str = "1.0";

/// The protocol binding of the endpoint in the agent card.
pub const PROTOCOL_BINDING: &str = "JSONRPC";

/// The request headers that a browser may send to the A2A endpoint.
const ALLOW_HEADERS: &str = "Content-Type, Accept, Authorization, A2A-Version, A2A-Extensions";

/// Handle a request to the A2A path.
pub(crate) async fn handle<B: ?Sized>(
    registry: &Registry<B>,
    req: &Request,
    cx: &Context<'_, B>,
) -> Answer {
    handle_with(registry, req, cx, answer::host_random).await
}

/// [`handle`] with this random source.
async fn handle_with<B: ?Sized>(
    registry: &Registry<B>,
    req: &Request,
    cx: &Context<'_, B>,
    fill: Fill,
) -> Answer {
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
        "POST" => post(registry, req, cx, fill).await,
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
    fill: Fill,
) -> (Response, Option<Report>) {
    let unknown = Value::Null;
    if let Some(res) = refusal::oversized(req.body.len(), cx.admission, Some(&unknown)) {
        return (res, None);
    }
    let parsed = envelope::parse(&req.body);
    let call = match &parsed {
        Ok(Message::Request(c)) => named(registry, c),
        _ => None,
    };
    let (res, outcome) = match (refusal::limit(cx.admission), parsed) {
        (Some(secs), _) => (refusal::rate_limited(secs, Some(&unknown)), "rate_limited"),
        // A host reads no body of a caller that it refused: say why, not "parse error".
        (None, Err((id, err))) => match refusal::denied(cx.admission) {
            Some(denied) => refused(denied, id.as_ref().unwrap_or(&unknown)),
            None => error(err, id.as_ref()),
        },
        (None, Ok(Message::Notification)) => (Response::empty(202), "ok"),
        (None, Ok(Message::Request(c))) => request(registry, req, cx, c, fill).await,
    };
    let report = call.map(|call| Report {
        call,
        interface: Interface::A2a,
        outcome,
        client: None,
    });
    (res, report)
}

/// The report name of a `SendMessage` that names a skill: the registry
/// tool, or `unknown`. `None` for anything else.
fn named<B: ?Sized>(registry: &Registry<B>, c: &envelope::Call) -> Option<&'static str> {
    if c.method != "SendMessage" {
        return None;
    }
    let skill = message::skill(&c.params)?;
    Some(registry.tool(skill).map_or("unknown", |t| t.name))
}

/// The tool that an A2A request body calls: the skill of a `SendMessage`
/// request (not a notification), read as the dispatcher reads it. It names
/// the tool also when the message is refused later, never less.
pub(crate) fn target<B: ?Sized>(
    registry: &Registry<B>,
    body: &[u8],
) -> Option<&'static crate::ToolDef<B>> {
    if body.len() > crate::MAX_BODY_BYTES {
        return None;
    }
    match envelope::parse(body).ok()? {
        Message::Request(c) if c.method == "SendMessage" => {
            message::skill(&c.params).and_then(|s| registry.tool(s))
        }
        _ => None,
    }
}

/// A JSON-RPC error (HTTP 200); the id is `null` when unknown.
fn error(err: RpcError, id: Option<&Value>) -> (Response, &'static str) {
    let outcome = error::outcome(&err);
    (err.response(Some(id.unwrap_or(&Value::Null)), 200), outcome)
}

/// A 401 or 403 of the host for request `id`.
fn refused(denied: refusal::Denied, id: &Value) -> (Response, &'static str) {
    let outcome = error::outcome(&denied.error);
    (denied.response(Some(id)), outcome)
}

async fn request<B: ?Sized>(
    registry: &Registry<B>,
    req: &Request,
    cx: &Context<'_, B>,
    c: envelope::Call,
    fill: Fill,
) -> (Response, &'static str) {
    let envelope::Call { id, method, params } = c;
    if let Err(err) = version::check(req) {
        return error(err, Some(&id));
    }
    if let Some(denied) = refusal::denied(cx.admission) {
        return refused(denied, &id);
    }
    let call = Call {
        registry,
        cx,
        origin: &req.origin,
        fill,
    };
    match methods::call(&call, &method, &params).await {
        Ok((result, outcome)) => (crate::rpc::result(&id, &result), outcome),
        Err(Fail::Rpc(err)) => error(err, Some(&id)),
        Err(Fail::Input(err)) => (error(err, Some(&id)).0, "invalid_request"),
        Err(Fail::NeedsToken(message)) => {
            let challenge = registry.service.token.challenge.to_owned();
            refused(refusal::needs_credential(&message, challenge), &id)
        }
    }
}
