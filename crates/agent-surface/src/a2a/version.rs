//! The `A2A-Version` rule (A2A 1.0, section 3.6): the header, else the
//! query parameter of the same name; only major and minor count (`1.0.1`
//! is `1.0`); an absent or empty value means 0.3. This server speaks 1.0
//! only.
//!
//! A second copy is refused, as at `/mcp`: two headers, two query
//! parameters, or a header and a query parameter that differ. A gateway
//! that reads another copy than this server must not see another version.

use serde_json::json;

use super::PROTOCOL_VERSION;
use super::error::{VERSION_NOT_SUPPORTED, a2a};
use crate::http::Request;
use crate::rpc::RpcError;
use crate::text::cut;

/// The name of the header and of the query parameter.
pub const HEADER: &str = "A2A-Version";

/// `Ok` when `req` asks for A2A 1.0.
pub(super) fn check(req: &Request) -> Result<(), RpcError> {
    let headers: Vec<&str> = req
        .headers
        .iter()
        .filter(|(k, _)| k.eq_ignore_ascii_case(HEADER))
        .map(|(_, v)| v.as_str())
        .collect();
    let query: Vec<String> = req
        .query_pairs()
        .into_iter()
        .filter(|(k, _)| k.eq_ignore_ascii_case(HEADER))
        .map(|(_, v)| v)
        .collect();
    let once = |what: &str| refused(format!("{HEADER} must appear once as a {what}"));
    if headers.len() > 1 {
        return Err(once("header"));
    }
    if query.len() > 1 {
        return Err(once("query parameter"));
    }
    let value = match (headers.first(), query.first()) {
        (Some(h), Some(q)) if h.trim() != q.trim() => {
            return Err(refused(format!(
                "The {HEADER} header and query parameter differ"
            )));
        }
        (Some(h), _) => h.trim(),
        (None, Some(q)) => q.trim(),
        (None, None) => "",
    };
    if value.is_empty() {
        return Err(refused(format!(
            "No {HEADER}: that means A2A 0.3, which this server does not speak"
        )));
    }
    if major_minor(value) == Some((1, 0)) {
        return Ok(());
    }
    Err(refused(format!(
        "A2A version {:?} is not supported",
        cut(value)
    )))
}

/// `Major.Minor` of `Major.Minor[.Patch]`, each part ASCII digits.
fn major_minor(value: &str) -> Option<(u32, u32)> {
    let mut parts = value.split('.');
    let mut number = || -> Option<u32> {
        let part = parts.next()?;
        if part.is_empty() || part.len() > 9 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        part.parse().ok()
    };
    let (major, minor) = (number()?, number()?);
    match parts.next() {
        None => Some((major, minor)),
        Some(patch) if !patch.is_empty() && patch.bytes().all(|b| b.is_ascii_digit()) => {
            parts.next().is_none().then_some((major, minor))
        }
        Some(_) => None,
    }
}

/// `-32009`: the message names the version that this server speaks.
fn refused(why: String) -> RpcError {
    a2a(
        VERSION_NOT_SUPPORTED,
        format!(
            "{why}; this server speaks A2A {PROTOCOL_VERSION}: send {HEADER}: {PROTOCOL_VERSION}"
        ),
        Some(json!({ "supportedVersions": PROTOCOL_VERSION })),
    )
}
