//! The MCP endpoint: the JSON-RPC layer in both eras, transport rules and
//! errors. Ported from the protocol tests of the source copies.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use agent_surface::Request;
use common::{Host, ORIGIN, REGISTRY, body, call, legacy, modern, post};
use serde_json::{Value, json};

#[test]
fn legacy_handshake_ping_and_notifications() {
    let host = Host::anonymous();
    let (status, v, answer) = host.mcp(&legacy(
        "initialize",
        json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "t", "version": "1" } }),
    ));
    assert_eq!(status, 200);
    assert_eq!(v["id"], 1);
    assert_eq!(v["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(v["result"]["capabilities"]["tools"]["listChanged"], false);
    assert_eq!(v["result"]["serverInfo"]["name"], "catalog");
    assert_eq!(v["result"]["serverInfo"]["websiteUrl"], ORIGIN);
    assert!(
        v["result"]["instructions"]
            .as_str()
            .unwrap()
            .contains("save_item")
    );
    assert!(
        answer.response.header_value("mcp-session-id").is_none(),
        "stateless"
    );
    // An unknown version gets the newest legacy one.
    let (_, v, _) = host.mcp(&legacy(
        "initialize",
        json!({ "protocolVersion": "2099-01-01" }),
    ));
    assert_eq!(v["result"]["protocolVersion"], "2025-11-25");
    for version in ["2025-03-26", "2025-11-25"] {
        let (_, v, _) = host.mcp(&legacy("initialize", json!({ "protocolVersion": version })));
        assert_eq!(v["result"]["protocolVersion"], version);
    }

    let (status, _, answer) = host.mcp(&post(
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
    ));
    assert_eq!((status, answer.response.body.is_empty()), (202, true));
    let (_, v, _) = host.mcp(&post(r#"{"jsonrpc":"2.0","id":"p","method":"ping"}"#));
    assert_eq!((&v["id"], &v["result"]), (&json!("p"), &json!({})));
}

#[test]
fn tools_list_in_both_eras() {
    let host = Host::anonymous();
    let (status, v, _) = host.mcp(&legacy("tools/list", json!({})));
    assert_eq!(status, 200);
    let tools = v["result"]["tools"].as_array().unwrap();
    assert_eq!(tools, &REGISTRY.mcp_tools());
    let save = tools.iter().find(|t| t["name"] == "save_item").unwrap();
    assert_eq!(save["annotations"]["readOnlyHint"], false);
    assert!(
        v["result"].get("resultType").is_none(),
        "legacy has no resultType"
    );

    let (status, v, _) = host.mcp(&modern("tools/list", json!({})));
    assert_eq!(status, 200);
    assert_eq!(v["result"]["resultType"], "complete");
    assert_eq!(v["result"]["ttlMs"], 3_600_000);
    assert_eq!(v["result"]["cacheScope"], "public");
    assert_eq!(
        v["result"]["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "catalog"
    );
    let (_, v, _) = host.mcp(&modern("server/discover", json!({})));
    assert_eq!(v["result"]["supportedVersions"][0], "2026-07-28");
    assert!(
        v["result"].get("serverInfo").is_none(),
        "modern: in _meta only"
    );
    let (_, v, _) = host.mcp(&legacy("server/discover", json!({})));
    assert_eq!(v["result"]["serverInfo"]["name"], "catalog");
}

#[test]
fn public_tools_match_rest() {
    let host = Host::anonymous();
    let (status, v, _) = host.mcp(&call("search_items", json!({ "q": "saw" })));
    assert_eq!(status, 200);
    let result = &v["result"];
    assert!(result.get("isError").is_none());
    let rest = body(&host.call("GET", "/api/v1/search?q=saw"));
    assert_eq!(result["structuredContent"], rest["data"]);
    let text: Value = serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(text, rest["data"]);

    let (status, v, _) = host.mcp(&modern(
        "tools/call",
        json!({ "name": "list_tags", "arguments": {} }),
    ));
    assert_eq!(status, 200);
    assert_eq!(v["result"]["resultType"], "complete");
    assert_eq!(v["result"]["structuredContent"]["tags"], json!(["tools"]));
    // No arguments at all is an empty object.
    let (_, v, _) = host.mcp(&legacy("tools/call", json!({ "name": "list_tags" })));
    assert!(v["result"]["structuredContent"]["tags"].is_array());
}

#[test]
fn the_backend_of_the_request_sets_the_limit() {
    let anonymous = Host::anonymous();
    let (_, v, _) = anonymous.mcp(&call("list_items", json!({ "limit": 50 })));
    assert_eq!(v["result"]["structuredContent"]["limit"], 5);
    let allowed = Host::allowed();
    let (_, v, _) = allowed.mcp(&call("list_items", json!({ "limit": 50 })));
    assert_eq!(v["result"]["structuredContent"]["limit"], 50);
}

#[test]
fn tool_errors_are_results_the_model_can_fix() {
    let host = Host::anonymous();
    for (name, args, code) in [
        (
            "search_items",
            json!({ "q": "x", "nope": 1 }),
            "invalid_request",
        ),
        ("search_items", json!({}), "invalid_request"),
        ("get_item", json!({ "id": 999 }), "not_found"),
    ] {
        let (status, v, answer) = host.mcp(&call(name, args));
        assert_eq!(status, 200, "{name}");
        assert_eq!(v["result"]["isError"], true, "{name}");
        let text = v["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.starts_with(code), "{name}: {text}");
        assert!(v["result"].get("structuredContent").is_none());
        assert_eq!(answer.report.unwrap().outcome, code);
    }
}

fn error(host: &Host, req: &Request) -> (u16, Value) {
    let (status, v, _) = host.mcp(req);
    assert_eq!(v["jsonrpc"], "2.0", "{v}");
    (status, v)
}

#[test]
fn json_rpc_errors() {
    let host = Host::anonymous();
    let (status, v) = error(&host, &post("{not json"));
    assert_eq!((status, &v["error"]["code"]), (400, &json!(-32700)));
    assert!(v.get("id").is_none());
    let (status, v) = error(
        &host,
        &post(r#"[{"jsonrpc":"2.0","id":1,"method":"ping"}]"#),
    );
    assert_eq!((status, &v["error"]["code"]), (400, &json!(-32600)));
    assert!(v["error"]["message"].as_str().unwrap().contains("Batches"));
    let (_, v) = error(&host, &post(r#"{"id":1,"method":"ping"}"#));
    assert_eq!(v["error"]["code"], -32600);
    let (_, v) = error(
        &host,
        &post(r#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#),
    );
    assert_eq!(v["error"]["code"], -32600);
    let (_, v) = error(
        &host,
        &post(r#"{"jsonrpc":"2.0","id":1.5,"method":"ping"}"#),
    );
    assert_eq!(v["error"]["code"], -32600);

    // Unknown method: 200 for legacy SDKs, 404 in the modern era.
    let (status, v) = error(&host, &legacy("resources/list", json!({})));
    assert_eq!(
        (status, &v["error"]["code"], &v["id"]),
        (200, &json!(-32601), &json!(1))
    );
    let (status, v) = error(&host, &modern("prompts/list", json!({})));
    assert_eq!((status, &v["error"]["code"]), (404, &json!(-32601)));
    // initialize is legacy only.
    let (status, _) = error(&host, &modern("initialize", json!({})));
    assert_eq!(status, 404);

    // Unknown tool and invalid params.
    let (_, v) = error(&host, &call("drop_tables", json!({})));
    assert_eq!(v["error"]["code"], -32602);
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("search_items")
    );
    let (_, v) = error(
        &host,
        &legacy(
            "tools/call",
            json!({ "name": "search_items", "arguments": [1] }),
        ),
    );
    assert_eq!(v["error"]["code"], -32602);
    let (_, v) = error(&host, &legacy("tools/call", json!({})));
    assert_eq!(v["error"]["code"], -32602);
    let (_, v) = error(
        &host,
        &post(r#"{"jsonrpc":"2.0","id":3,"method":"tools/list","params":[1]}"#),
    );
    assert_eq!((&v["error"]["code"], &v["id"]), (&json!(-32602), &json!(3)));
    let (status, v) = error(&host, &modern("tools/call", json!({ "name": "nope" })));
    assert_eq!((status, &v["error"]["code"]), (400, &json!(-32602)));
}

#[test]
fn modern_header_rules() {
    let host = Host::anonymous();
    let req = modern(
        "tools/call",
        json!({ "name": "list_tags", "arguments": {} }),
    );
    let without = |name: &str| {
        let mut r = req.clone();
        r.headers.retain(|(k, _)| !k.eq_ignore_ascii_case(name));
        r
    };
    let (status, v) = error(
        &host,
        &without("mcp-name").with_header("Mcp-Name", "search_items"),
    );
    assert_eq!((status, &v["error"]["code"]), (400, &json!(-32020)));
    assert_eq!(
        error(&host, &without("mcp-method")).1["error"]["code"],
        -32020
    );
    assert_eq!(
        error(&host, &without("mcp-protocol-version")).1["error"]["code"],
        -32020
    );
    // The Base64 form of Mcp-Name is decoded before the comparison.
    let b64 = without("mcp-name").with_header("Mcp-Name", "=?base64?bGlzdF90YWdz?=");
    assert_eq!(host.mcp(&b64).0, 200);
    // Header names are case-insensitive.
    let mut lower = req.clone();
    lower.headers = lower
        .headers
        .into_iter()
        .map(|(k, v)| (k.to_ascii_lowercase(), v))
        .collect();
    assert_eq!(host.mcp(&lower).0, 200);

    let unsupported = post(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#)
        .with_header("MCP-Protocol-Version", "2099-01-01");
    let (status, v) = error(&host, &unsupported);
    assert_eq!((status, &v["error"]["code"]), (400, &json!(-32022)));
    assert_eq!(v["error"]["data"]["supported"][0], "2026-07-28");
    let mut wrong_meta = modern("tools/list", json!({}));
    let text = String::from_utf8(wrong_meta.body)
        .unwrap()
        .replace("2026-07-28", "2099-01-01");
    wrong_meta.body = text.into_bytes();
    assert_eq!(error(&host, &wrong_meta).1["error"]["code"], -32022);
    let no_meta = post(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#)
        .with_header("MCP-Protocol-Version", "2026-07-28");
    let (status, v) = error(&host, &no_meta);
    assert_eq!((status, &v["error"]["code"]), (400, &json!(-32602)));
    let no_caps = post(
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28"}}}"#,
    )
    .with_header("MCP-Protocol-Version", "2026-07-28")
    .with_header("Mcp-Method", "tools/list");
    assert_eq!(error(&host, &no_caps).1["error"]["code"], -32602);
    // A legacy header without _meta is fine, and so is no header.
    for version in ["2025-06-18", "2025-03-26", "2025-11-25"] {
        let old = post(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#)
            .with_header("MCP-Protocol-Version", version);
        assert_eq!(host.mcp(&old).0, 200, "{version}");
    }
}
