//! Review 19b L5: `Mcp-Method` and `Mcp-Name` are checked in every era when
//! they are present, and a repeated MCP header is refused, so a gateway
//! that routes on a header sees the call that runs.
#![allow(clippy::unwrap_used, missing_docs)]

mod common;

use agent_surface::Request;
use common::{Host, call, legacy, modern};
use serde_json::{Value, json};

fn save() -> Request {
    call(
        "save_item",
        json!({ "id": 7, "slug": "plane", "title": "Plane", "tags": [] }),
    )
}

/// The status and the JSON-RPC error code; checks that nothing was saved.
fn refused(req: &Request) -> (u16, Value) {
    let host = Host::allowed();
    let (status, v, _) = host.mcp(req);
    assert!(
        !host.backend.items.borrow().iter().any(|i| i.id == 7),
        "save_item ran"
    );
    (status, v["error"]["code"].clone())
}

const MISMATCH: (u16, i64) = (400, -32020);

fn is_mismatch(req: &Request) {
    let (status, code) = refused(req);
    assert_eq!((status, code), (MISMATCH.0, json!(MISMATCH.1)));
}

#[test]
fn legacy_mirrored_headers_must_match_the_body() {
    is_mismatch(
        &save()
            .with_header("Mcp-Method", "tools/call")
            .with_header("Mcp-Name", "list_items"),
    );
    is_mismatch(&save().with_header("Mcp-Method", "tools/list"));
    is_mismatch(&save().with_header("Mcp-Name", "=?base64?bGlzdF90YWdz?="));
    is_mismatch(&legacy("tools/list", json!({})).with_header("Mcp-Name", "save_item"));
    let host = Host::allowed();
    let ok = save()
        .with_header("MCP-Protocol-Version", "2025-06-18")
        .with_header("Mcp-Method", "tools/call")
        .with_header("Mcp-Name", "save_item");
    assert_eq!(host.mcp(&ok).0, 200);
    // Absent headers stay optional in the legacy era.
    assert_eq!(Host::allowed().mcp(&save()).0, 200);
}

#[test]
fn a_repeated_mcp_header_is_refused_in_every_era() {
    let modern_save = || {
        modern(
            "tools/call",
            json!({ "name": "save_item", "arguments": { "id": 7, "slug": "plane", "title": "Plane", "tags": [] } }),
        )
    };
    is_mismatch(&modern_save().with_header("Mcp-Name", "list_items"));
    is_mismatch(&modern_save().with_header("mcp-name", "save_item"));
    is_mismatch(&modern_save().with_header("Mcp-Method", "tools/call"));
    is_mismatch(&modern_save().with_header("MCP-Protocol-Version", "2026-07-28"));
    is_mismatch(
        &save()
            .with_header("MCP-Protocol-Version", "2025-06-18")
            .with_header("mcp-protocol-version", "2025-06-18"),
    );
    is_mismatch(
        &save()
            .with_header("Mcp-Name", "save_item")
            .with_header("Mcp-Name", "save_item"),
    );
    is_mismatch(
        &save()
            .with_header("Mcp-Method", "tools/call")
            .with_header("MCP-METHOD", "tools/call"),
    );
    assert_eq!(Host::allowed().mcp(&modern_save()).0, 200);
}

#[test]
fn mcp_name_mirrors_params_uri() {
    // Review 19c N2: no method of the crate reads `params.uri` today, but a
    // gateway that routes on `Mcp-Name` must see the same resource.
    let read = |name: &str| {
        legacy("resources/read", json!({ "uri": "file:///a.txt" })).with_header("Mcp-Name", name)
    };
    is_mismatch(&read("file:///b.txt"));
    let (status, v, _) = Host::allowed().mcp(&read("file:///a.txt"));
    assert_ne!(v["error"]["code"], json!(MISMATCH.1), "{status} {v}");
}
