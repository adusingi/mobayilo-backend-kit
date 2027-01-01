//! The MCP endpoint: transport rules (methods, browser origins, body
//! limit) and access (the host's decision as 401, 403 and 429).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use agent_surface::{Admission, Request};
use common::{Host, ORIGIN, body, call, modern, post};
use serde_json::json;

const PING: &str = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;

fn save_args() -> serde_json::Value {
    json!({ "id": 7, "slug": "plane", "title": "Plane", "tags": [] })
}

#[test]
fn methods_other_than_post_are_refused() {
    let host = Host::anonymous();
    for method in ["GET", "DELETE", "PUT"] {
        let answer = host.call(method, "/mcp");
        assert_eq!(answer.response.status, 405, "{method}");
        assert_eq!(answer.response.header_value("allow"), Some("POST, OPTIONS"));
    }
    let pre = host.send(
        &Request::new("OPTIONS", ORIGIN, "/mcp").with_header("origin", "http://localhost:6274"),
    );
    assert_eq!(pre.response.status, 204);
    let allowed = pre
        .response
        .header_value("access-control-allow-headers")
        .unwrap();
    for h in [
        "Authorization",
        "MCP-Protocol-Version",
        "Mcp-Method",
        "Mcp-Name",
        "Mcp-Session-Id",
    ] {
        assert!(allowed.contains(h), "{h}");
    }
    assert_eq!(
        pre.response.header_value("access-control-allow-origin"),
        Some("http://localhost:6274")
    );
    // A session id is ignored and never minted.
    let answer = host.send(&post(PING).with_header("Mcp-Session-Id", "abc"));
    assert_eq!(answer.response.status, 200);
    assert!(answer.response.header_value("mcp-session-id").is_none());
}

#[test]
fn browser_origins_are_checked() {
    let mut host = Host::anonymous();
    let res = host
        .send(&post(PING).with_header("origin", "https://evil.example"))
        .response;
    assert_eq!(res.status, 403);
    assert!(res.header_value("access-control-allow-origin").is_none());
    let v: serde_json::Value = serde_json::from_slice(&res.body).unwrap();
    assert!(v.get("id").is_none(), "the spec: an error without id");
    for ok in [
        ORIGIN,
        "http://127.0.0.1:6274",
        "http://localhost",
        "http://[::1]:3000",
    ] {
        let res = host.send(&post(PING).with_header("origin", ok)).response;
        assert_eq!(res.status, 200, "{ok}");
        assert_eq!(res.header_value("access-control-allow-origin"), Some(ok));
        assert_eq!(
            res.header_value("access-control-expose-headers"),
            Some("WWW-Authenticate")
        );
    }
    for bad in [
        "http://localhost.evil.example",
        "http://127.0.0.1.evil.example",
        "null",
        "file://",
        "http://localhost:x",
    ] {
        let res = host.send(&post(PING).with_header("origin", bad)).response;
        assert_eq!(res.status, 403, "{bad}");
    }
    host.origins = vec!["https://a.example", "https://evil.example"];
    let res = host
        .send(&post(PING).with_header("origin", "https://evil.example"))
        .response;
    assert_eq!(res.status, 200);
    // No Origin (an agent outside a browser): open CORS.
    let res = host.send(&post(PING)).response;
    assert_eq!(res.header_value("access-control-allow-origin"), Some("*"));
}

#[test]
fn a_large_body_is_refused() {
    let host = Host::anonymous();
    let mut big = post(PING);
    big.body = vec![b' '; 64 * 1024 + 1];
    assert_eq!(host.send(&big).response.status, 413);
    let mut fits = post(PING);
    fits.body.resize(64 * 1024, b' ');
    assert_eq!(host.send(&fits).response.status, 200);
}

#[test]
fn a_token_tool_without_a_credential_is_a_401_challenge() {
    let host = Host::anonymous();
    let (status, v, answer) = host.mcp(&call("save_item", save_args()));
    assert_eq!(status, 401);
    assert_eq!((&v["id"], &v["error"]["code"]), (&json!(1), &json!(-31401)));
    assert_eq!(v["error"]["data"]["code"], "unauthorized");
    assert!(v["error"]["message"].as_str().unwrap().contains("/tokens"));
    let res = &answer.response;
    assert_eq!(
        res.header_value("www-authenticate"),
        Some("Bearer realm=\"catalog\"")
    );
    assert_eq!(
        res.header_value("access-control-expose-headers"),
        Some("WWW-Authenticate")
    );
    // The modern era gets the same HTTP-level answer.
    let req = modern(
        "tools/call",
        json!({ "name": "rename_item", "arguments": { "id": 1, "title": "X" } }),
    );
    assert_eq!(host.mcp(&req).0, 401);
    // Nothing was saved; public tools and tools/list need no credential.
    assert!(host.backend.items.borrow().iter().all(|i| i.id != 7));
    assert_eq!(host.mcp(&call("list_tags", json!({}))).0, 200);
}

#[test]
fn an_allowed_caller_runs_a_token_tool() {
    let host = Host::allowed();
    let (status, v, _) = host.mcp(&call("save_item", save_args()));
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["result"]["structuredContent"]["created"], true);
    // The same backend as REST: the item is there.
    let got = body(&host.call("GET", "/api/v1/items/plane"));
    assert_eq!(got["data"]["id"], 7);
    let mut args = save_args();
    args["tittle"] = json!("typo");
    let (_, v, _) = host.mcp(&call("save_item", args));
    assert_eq!(v["result"]["isError"], true, "unknown fields are refused");
}

#[test]
fn refusals_of_the_host_are_http_errors() {
    let host = Host::refused(Admission::Forbidden);
    let (status, v, answer) = host.mcp(&call("save_item", save_args()));
    assert_eq!((status, &v["error"]["code"]), (403, &json!(-31403)));
    assert_eq!(v["error"]["data"]["code"], "forbidden");
    assert!(answer.response.header_value("www-authenticate").is_none());

    let challenge = "Bearer error=\"invalid_token\"".to_owned();
    let host = Host::refused(Admission::Unauthorized {
        challenge: challenge.clone(),
    });
    let (status, v, answer) = host.mcp(&call("list_tags", json!({})));
    assert_eq!(
        (status, &v["error"]["code"]),
        (401, &json!(-31401)),
        "public tools too"
    );
    assert_eq!(
        answer.response.header_value("www-authenticate"),
        Some(challenge.as_str())
    );

    let host = Host::refused(Admission::RateLimited {
        retry_after_secs: 30,
    });
    let (status, v, answer) = host.mcp(&post(PING));
    assert_eq!((status, &v["error"]["code"]), (429, &json!(-31429)));
    assert_eq!(answer.response.header_value("retry-after"), Some("30"));
    // A preflight is never refused.
    assert_eq!(host.call("OPTIONS", "/mcp").response.status, 204);
}

/// A host reads no body of a caller that it refused (review 31, S3).
#[test]
fn a_refused_caller_hears_why_also_without_a_body() {
    let challenge = "Bearer error=\"invalid_token\"".to_owned();
    for (admission, expected) in [
        (Admission::Unauthorized { challenge }, (401, -31401)),
        (Admission::Forbidden, (403, -31403)),
        (
            Admission::RateLimited {
                retry_after_secs: 9,
            },
            (429, -31429),
        ),
    ] {
        let (status, v, answer) = Host::refused(admission).mcp(&post(""));
        assert_eq!(
            (status, v["error"]["code"].as_i64()),
            (expected.0, Some(expected.1))
        );
        // MCP leaves out an id that is not known.
        assert!(v.get("id").is_none(), "{v}");
        let challenge = answer.response.header_value("www-authenticate");
        assert_eq!(challenge.is_some(), status == 401);
    }
    assert_eq!(Host::allowed().mcp(&post("")).0, 400);
}

/// Review 19b G27: the CORS answer depends on `Origin`, so a shared cache
/// must key on it.
#[test]
fn every_mcp_answer_varies_on_origin() {
    let host = Host::anonymous();
    for req in [
        post(PING),
        post(PING).with_header("origin", "http://localhost:6274"),
        post("{"),
        Request::new("OPTIONS", ORIGIN, "/mcp"),
        Request::new("GET", ORIGIN, "/mcp"),
    ] {
        let res = host.send(&req).response;
        assert_eq!(res.header_value("vary"), Some("Origin"), "{req:?}");
    }
}
