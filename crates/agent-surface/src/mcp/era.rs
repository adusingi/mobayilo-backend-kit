//! Which protocol generation a request follows, and the rules for the
//! `MCP-Protocol-Version`, `Mcp-Method` and `Mcp-Name` headers: required
//! in 2026-07-28, checked against the body whenever they are present.

use base64::Engine;
use serde_json::{Map, Value};

use super::rpc::{HEADER_MISMATCH, INVALID_PARAMS, RpcError, unsupported_version};
use super::{Era, LEGACY_VERSIONS, MODERN_VERSION};
use crate::http::Request;
use crate::text::cut;

pub(super) const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const META_CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";

/// The headers that mirror the body. Each may appear once.
const MIRRORED: [&str; 3] = ["MCP-Protocol-Version", "Mcp-Method", "Mcp-Name"];

/// Pick the era from the body and check the header rules.
///
/// - A header of [`MIRRORED`] that appears more than once is refused in
///   every era: a gateway may read another copy than this server.
/// - `_meta` names a version: it must be 2026-07-28, with client
///   capabilities and the headers that this revision requires.
/// - No `_meta` version: legacy (`initialize`, a legacy header, or no
///   header, which the spec lets a server treat as 2025-03-26). A modern
///   header without `_meta` is a malformed modern request.
/// - `Mcp-Method` and `Mcp-Name` must match the body when present, in
///   every era, so that a gateway that routes on them sees the call
///   that runs. `Mcp-Name` mirrors `params.name` (or `params.uri`).
pub(super) fn select_era(
    req: &Request,
    method: &str,
    params: &Map<String, Value>,
) -> Result<Era, RpcError> {
    for name in MIRRORED {
        let count = req
            .headers
            .iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case(name))
            .count();
        if count > 1 {
            return Err(RpcError::new(
                HEADER_MISMATCH,
                format!("Header {name} must appear once"),
            ));
        }
    }
    let era = pick(req, method, params)?;
    let modern = era == Era::Modern;
    mirror(req, "Mcp-Method", Some(method), modern)?;
    let name = params
        .get("name")
        .or_else(|| params.get("uri"))
        .and_then(Value::as_str);
    mirror(req, "Mcp-Name", name, modern && method == "tools/call")?;
    Ok(era)
}

fn pick(req: &Request, method: &str, params: &Map<String, Value>) -> Result<Era, RpcError> {
    let header = req.header("mcp-protocol-version");
    let meta = params.get("_meta").and_then(Value::as_object);
    let Some(version) = meta.and_then(|m| m.get(META_VERSION)) else {
        return match header {
            _ if method == "initialize" => Ok(Era::Legacy),
            None => Ok(Era::Legacy),
            Some(h) if LEGACY_VERSIONS.contains(&h) => Ok(Era::Legacy),
            Some(MODERN_VERSION) => Err(RpcError::new(
                INVALID_PARAMS,
                format!(
                    "A {MODERN_VERSION} request needs params._meta[\"{META_VERSION}\"] and [\"{META_CAPABILITIES}\"]"
                ),
            )),
            Some(h) => Err(unsupported_version(h)),
        };
    };
    let version = version.as_str().unwrap_or_default();
    if version != MODERN_VERSION {
        return Err(unsupported_version(version));
    }
    if !meta
        .and_then(|m| m.get(META_CAPABILITIES))
        .is_some_and(Value::is_object)
    {
        return Err(RpcError::new(
            INVALID_PARAMS,
            format!("params._meta[\"{META_CAPABILITIES}\"] must be an object"),
        ));
    }
    mirror(req, "MCP-Protocol-Version", Some(version), true)?;
    Ok(Era::Modern)
}

/// Header `name` against its body value: required or not, equal when present.
fn mirror(req: &Request, name: &str, body: Option<&str>, required: bool) -> Result<(), RpcError> {
    match req.header(name).map(decode_header) {
        None if required => Err(RpcError::new(
            HEADER_MISMATCH,
            format!("Header {name} is required"),
        )),
        None => Ok(()),
        Some(h) if Some(h.as_str()) == body => Ok(()),
        Some(h) => Err(RpcError::new(
            HEADER_MISMATCH,
            format!(
                "Header mismatch: {name} header value {:?} does not match body value {:?}",
                cut(&h),
                cut(body.unwrap_or_default())
            ),
        )),
    }
}

/// Decode the `=?base64?…?=` header form of the spec; other values as they are.
fn decode_header(value: &str) -> String {
    value
        .strip_prefix("=?base64?")
        .and_then(|v| v.strip_suffix("?="))
        .and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok())
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_else(|| value.to_owned())
}
