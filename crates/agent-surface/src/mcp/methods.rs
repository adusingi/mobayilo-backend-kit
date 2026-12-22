//! The MCP methods: `initialize` (legacy), `server/discover`, `ping`,
//! `tools/list` and `tools/call`. Tools run through [`ToolDef::call`] on
//! the same backend as the REST API, so validation and results are the same.

use serde::Serialize;
use serde_json::value::RawValue;
use serde_json::{Map, Value, json};

use super::rpc::{INTERNAL_ERROR, INVALID_PARAMS, METHOD_NOT_FOUND, RpcError};
use super::{Era, LEGACY_VERSIONS, PROTOCOL_VERSIONS};
use crate::binding::Access;
use crate::http::{Admission, Context};
use crate::registry::Registry;
use crate::text::cut;
use crate::tool::ToolDef;

/// How long a client may cache `tools/list` and `server/discover` (1 hour).
const TTL_MS: u64 = 3_600_000;

/// What a request needs to run a method.
pub(super) struct Call<'a, B: ?Sized + 'static> {
    pub registry: &'a Registry<B>,
    pub cx: &'a Context<'a, B>,
    /// The request's origin, for `websiteUrl`.
    pub origin: &'a str,
    pub era: Era,
}

/// Why a method failed: a JSON-RPC error, or a token tool called without a
/// credential (HTTP 401 with the service challenge).
#[derive(Debug)]
pub(super) enum Fail {
    /// A protocol error.
    Rpc(RpcError),
    /// No credential for a token tool; the message.
    NeedsToken(String),
}

impl From<RpcError> for Fail {
    fn from(err: RpcError) -> Self {
        Self::Rpc(err)
    }
}

/// Run `method`: its serialized result and the outcome code of the report.
pub(super) async fn call<B: ?Sized>(
    c: &Call<'_, B>,
    method: &str,
    params: &Map<String, Value>,
) -> Result<(Box<RawValue>, &'static str), Fail> {
    let mut result = match (method, c.era) {
        ("initialize", Era::Legacy) => initialize(c, params),
        ("server/discover", _) => discover(c),
        ("ping", _) => json!({}),
        ("tools/list", _) => tools_list(c.registry, c.era),
        ("tools/call", _) => return tools_call(c, params).await,
        _ => {
            return Err(Fail::Rpc(RpcError::new(
                METHOD_NOT_FOUND,
                format!("Method not found: {}", cut(method)),
            )));
        }
    };
    if let (Some(Value::Object(extra)), Some(r)) = (modern_fields(c), result.as_object_mut()) {
        r.extend(extra);
    }
    Ok((raw(&result)?, "ok"))
}

/// The fields that every modern result carries; `None` for legacy.
fn modern_fields<B: ?Sized>(c: &Call<'_, B>) -> Option<Value> {
    (c.era == Era::Modern).then(|| {
        json!({
            "resultType": "complete",
            "_meta": { "io.modelcontextprotocol/serverInfo": server_info(c) },
        })
    })
}

fn raw(value: &impl Serialize) -> Result<Box<RawValue>, RpcError> {
    serde_json::value::to_raw_value(value)
        .map_err(|_| RpcError::new(INTERNAL_ERROR, "Internal error; retry later"))
}

fn server_info<B: ?Sized>(c: &Call<'_, B>) -> Value {
    let s = &c.registry.service;
    json!({
        "name": s.name,
        "title": s.title,
        "version": s.version,
        "description": s.summary,
        "websiteUrl": c.origin,
    })
}

fn capabilities() -> Value {
    json!({ "tools": { "listChanged": false } })
}

/// Legacy handshake: answer with the client's version when this server
/// speaks it, else the newest legacy version. No session is minted.
fn initialize<B: ?Sized>(c: &Call<'_, B>, params: &Map<String, Value>) -> Value {
    let asked = params.get("protocolVersion").and_then(Value::as_str);
    let version = asked
        .filter(|v| LEGACY_VERSIONS.contains(v))
        .unwrap_or(LEGACY_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": capabilities(),
        "serverInfo": server_info(c),
        "instructions": c.registry.service.instructions,
    })
}

fn discover<B: ?Sized>(c: &Call<'_, B>) -> Value {
    let mut result = json!({
        "supportedVersions": PROTOCOL_VERSIONS,
        "capabilities": capabilities(),
        "instructions": c.registry.service.instructions,
        "ttlMs": TTL_MS,
        "cacheScope": "public",
    });
    if c.era == Era::Legacy {
        result["serverInfo"] = server_info(c);
    }
    result
}

fn tools_list<B: ?Sized>(registry: &Registry<B>, era: Era) -> Value {
    let tools: Vec<Value> = registry.tools.iter().map(crate::views::mcp_tool).collect();
    let mut result = json!({ "tools": tools });
    if era == Era::Modern {
        result["ttlMs"] = json!(TTL_MS);
        result["cacheScope"] = json!("public");
    }
    result
}

/// A `tools/call` result. The tool output is serialized once, by the tool,
/// and embedded as it is (text and `structuredContent`).
#[derive(Serialize)]
struct CallResult<'a> {
    content: [TextContent<'a>; 1],
    #[serde(rename = "structuredContent", skip_serializing_if = "Option::is_none")]
    structured: Option<&'a RawValue>,
    #[serde(rename = "isError", skip_serializing_if = "std::ops::Not::not")]
    is_error: bool,
    #[serde(flatten)]
    modern: Option<Value>,
}

#[derive(Serialize)]
struct TextContent<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    text: &'a str,
}

/// The registry tool that `params.name` names.
pub(super) fn named_tool<B: ?Sized>(
    registry: &Registry<B>,
    params: &Map<String, Value>,
) -> Option<&'static ToolDef<B>> {
    params
        .get("name")
        .and_then(Value::as_str)
        .and_then(|n| registry.tool(n))
}

/// Protocol errors (no tool name, unknown tool, arguments not an object)
/// are JSON-RPC errors; a token tool without a credential is HTTP 401, so
/// the client asks for one; everything that the tool reports, input
/// validation included, is a result with `isError: true`, so that the model
/// can fix its call.
async fn tools_call<B: ?Sized>(
    c: &Call<'_, B>,
    params: &Map<String, Value>,
) -> Result<(Box<RawValue>, &'static str), Fail> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| RpcError::new(INVALID_PARAMS, "params.name must be a tool name"))?;
    let def = named_tool(c.registry, params).ok_or_else(|| {
        let names: Vec<&str> = c.registry.tools.iter().map(|t| t.name).collect();
        RpcError::new(
            INVALID_PARAMS,
            format!("Unknown tool: {}. Tools: {}", cut(name), names.join(", ")),
        )
    })?;
    let arguments = match params.get("arguments") {
        None | Some(Value::Null) => json!({}),
        Some(v @ Value::Object(_)) => v.clone(),
        Some(_) => {
            return Err(Fail::Rpc(RpcError::new(
                INVALID_PARAMS,
                "params.arguments must be an object",
            )));
        }
    };
    if def.access == Access::Token && *c.cx.admission != Admission::Allowed {
        let how = c.registry.service.token.how;
        return Err(Fail::NeedsToken(format!("{name} needs a token: {how}")));
    }
    let modern = modern_fields(c);
    let (result, outcome) = match def.call(c.cx.backend, arguments).await {
        Ok(output) => (
            raw(&CallResult {
                content: [TextContent {
                    kind: "text",
                    text: output.get(),
                }],
                structured: Some(&output),
                is_error: false,
                modern,
            }),
            "ok",
        ),
        Err(err) => (
            raw(&CallResult {
                content: [TextContent {
                    kind: "text",
                    text: &format!("{}: {}", err.code, err.message),
                }],
                structured: None,
                is_error: true,
                modern,
            }),
            err.code,
        ),
    };
    Ok((result?, outcome))
}
