//! The REST view of the registry: every route is a tool, every answer is
//! the envelope `{ "success": true, "data": … }` or
//! `{ "success": false, "error": { "code", "message" } }`.
//!
//! A public tool's responses carry `Access-Control-Allow-Origin: *`; a token
//! tool's responses carry no CORS header, so a page on another origin cannot
//! read them.

mod client;
mod route;

pub(crate) use client::example_request;
pub use client::{ClientRequest, client_request};

pub(crate) use route::too_large;
pub use route::{Route, build_input, route};

use serde::{Deserialize, Serialize};

use crate::binding::{Access, RestOutput};
use crate::error::{ErrorBody, ErrorKind, ToolError};
use crate::http::{
    Admission, Answer, Context, Interface, Report, Request, Response, SURFACE_HEADER,
};
use crate::registry::Registry;
use crate::text::cut;

/// `{ "success": false, "error": { "code", "message" } }`, in this order.
#[derive(Serialize)]
struct ErrorEnvelope {
    success: bool,
    error: ErrorBody,
}

/// The envelope response of a failed call.
#[must_use]
pub fn error_response(err: &ToolError) -> Response {
    let body = ErrorEnvelope {
        success: false,
        error: ErrorBody::from(err),
    };
    Response::json(err.status(), &body).header("cache-control", "no-store")
}

/// 401 `unauthorized`, 403 `forbidden` or 429 `rate_limited` for a refusal
/// of the host, with its `WWW-Authenticate` or `Retry-After` header.
pub(crate) fn refusal(admission: &Admission) -> Option<(ToolError, Response)> {
    let (err, header) = match admission {
        Admission::Anonymous | Admission::Allowed => return None,
        Admission::Unauthorized { challenge } => (
            unauthorized("A valid credential is required"),
            ("www-authenticate", challenge.clone()),
        ),
        Admission::Forbidden => (
            ToolError::new(
                ErrorKind::Forbidden,
                "forbidden",
                "This credential may not call this tool",
            ),
            ("", String::new()),
        ),
        Admission::RateLimited { retry_after_secs } => (
            ToolError::new(
                ErrorKind::RateLimited,
                "rate_limited",
                format!("Too many requests; retry after {retry_after_secs} seconds"),
            ),
            ("retry-after", retry_after_secs.to_string()),
        ),
    };
    let res = error_response(&err);
    let res = if header.0.is_empty() {
        res
    } else {
        res.header(header.0, header.1)
    };
    Some((err, res))
}

/// 401 `unauthorized` with this message.
pub(crate) fn unauthorized(message: &str) -> ToolError {
    ToolError::new(ErrorKind::Unauthorized, "unauthorized", message)
}

/// Handle a request under the API prefix.
pub(crate) async fn handle<B: ?Sized>(
    registry: &Registry<B>,
    req: &Request,
    cx: &Context<'_, B>,
) -> Answer {
    if req.method == "OPTIONS" {
        return Answer {
            response: preflight(registry, &req.path),
            report: None,
        };
    }
    let interface = match req.header(SURFACE_HEADER) {
        Some(v) if v.trim().eq_ignore_ascii_case("utcp") => Interface::Utcp,
        Some(v) if v.trim().eq_ignore_ascii_case("cli") => Interface::Cli,
        _ => Interface::Rest,
    };
    let (tool, params) = match route(registry.tools, &req.method, &req.path) {
        Route::Tool(tool, params) => (tool, params),
        Route::MethodNotAllowed(methods) => {
            let names: Vec<&str> = methods.iter().map(|m| m.as_str()).collect();
            let err = ToolError::new(
                ErrorKind::MethodNotAllowed,
                "method_not_allowed",
                format!("Use {} for this route", names.join(" or ")),
            );
            let res = error_response(&err).header("allow", names.join(", "));
            return Answer {
                response: cors(registry, &req.path, res),
                report: None,
            };
        }
        Route::NotFound => {
            let err = ToolError::not_found(format!(
                "No API route at {}; see {}",
                cut(&req.path),
                registry.service.paths.openapi
            ));
            let res = match cx.admission {
                Admission::RateLimited { .. } => refusal(cx.admission).map(|(_, res)| res),
                _ => None,
            };
            return Answer {
                response: res.unwrap_or_else(|| error_response(&err)),
                report: None,
            };
        }
    };
    let public = tool.access == Access::Public;
    let (outcome, res) = match call(registry, tool, &params, req, cx).await {
        Ok(res) => ("ok", res),
        Err((err, res)) => (err.code, res),
    };
    Answer {
        response: if public { open(res) } else { res },
        report: Some(Report {
            call: tool.name,
            interface,
            outcome,
            client: None,
        }),
    }
}

type Failure = (ToolError, Response);

fn fail(err: ToolError) -> Failure {
    let res = error_response(&err);
    (err, res)
}

async fn call<B: ?Sized>(
    registry: &Registry<B>,
    tool: &crate::ToolDef<B>,
    params: &[(&'static crate::Param, String)],
    req: &Request,
    cx: &Context<'_, B>,
) -> Result<Response, Failure> {
    let challenge = registry.service.token.challenge;
    if let Some(refused) = refusal(cx.admission) {
        return Err(refused);
    }
    if tool.access == Access::Token && *cx.admission != Admission::Allowed {
        let err = unauthorized(&format!(
            "{} needs a token: {}",
            tool.name, registry.service.token.how
        ));
        let res = error_response(&err).header("www-authenticate", challenge);
        return Err((err, res));
    }
    if req.body.len() > crate::MAX_BODY_BYTES {
        return Err(fail(too_large()));
    }
    let input = build_input(tool, params, &req.query_pairs(), &req.body).map_err(fail)?;
    let data = tool.call(cx.backend, input).await.map_err(fail)?;
    let created = tool.rest.output == RestOutput::JsonCreated
        && serde_json::from_str::<Created>(data.get()).is_ok_and(|c| c.created);
    let body = format!("{{\"success\":true,\"data\":{}}}", data.get());
    Ok(Response::empty(if created { 201 } else { 200 })
        .header("content-type", "application/json")
        .header("cache-control", "no-store")
        .with_body(body.into_bytes()))
}

/// The `created` flag of a [`RestOutput::JsonCreated`] result.
#[derive(Deserialize)]
struct Created {
    #[serde(default)]
    created: bool,
}

fn open(res: Response) -> Response {
    res.header("access-control-allow-origin", "*")
}

/// Open CORS on `res` when a public tool has this path.
fn cors<B: ?Sized>(registry: &Registry<B>, path: &str, res: Response) -> Response {
    if !public_methods(registry, path).is_empty() {
        open(res)
    } else {
        res
    }
}

/// The methods of the public tools on `path`.
fn public_methods<B: ?Sized>(registry: &Registry<B>, path: &str) -> Vec<&'static str> {
    registry
        .tools
        .iter()
        .filter(|t| t.access == Access::Public)
        .filter(|t| {
            let method = t.rest.method.as_str();
            matches!(
                route(std::slice::from_ref(*t), method, path),
                Route::Tool(..)
            )
        })
        .map(|t| t.rest.method.as_str())
        .collect()
}

/// A CORS preflight: only the public tools of the path are open.
fn preflight<B: ?Sized>(registry: &Registry<B>, path: &str) -> Response {
    let methods = public_methods(registry, path);
    if methods.is_empty() {
        return Response::empty(204);
    }
    open(
        Response::empty(204)
            .header(
                "access-control-allow-methods",
                format!("{}, OPTIONS", methods.join(", ")),
            )
            .header(
                "access-control-allow-headers",
                format!("Content-Type, {SURFACE_HEADER}"),
            )
            .header("access-control-max-age", "86400"),
    )
}
