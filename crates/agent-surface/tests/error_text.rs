//! Review 19b L6: an error repeats at most 100 characters of the caller's
//! text, cut on a character boundary and marked with `… [cut]`.
#![allow(clippy::unwrap_used, missing_docs)]

mod common;

use common::{Host, body, call, json_request, modern, post};
use serde_json::{Value, json};

const MARK: &str = "… [cut]";

/// `message` repeats the first 100 characters of `sent`, then the mark.
fn assert_cut(message: &str, sent: &str) {
    let kept: String = sent.chars().take(100).collect();
    let more: String = sent.chars().take(101).collect();
    assert!(message.contains(&format!("{kept}{MARK}")), "{message}");
    assert!(!message.contains(&more), "{message}");
}

fn mcp_message(v: &Value) -> String {
    v["error"]["message"].as_str().unwrap().to_owned()
}

#[test]
fn a_tool_input_error_is_cut_in_mcp_and_rest() {
    let host = Host::allowed();
    let (_, v, _) = host.mcp(&call("get_item", json!({ "id": "A".repeat(60_000) })));
    let text = v["result"]["content"][0]["text"].as_str().unwrap();
    assert!(v["result"]["isError"].as_bool().unwrap());
    assert!(text.len() < 300, "{} bytes", text.len());
    assert!(text.contains(MARK), "{text}");
    let req = json_request("POST", "/api/v1/items", &json!({ "id": "日".repeat(500) }));
    let answer = host.send(&req);
    assert_eq!(answer.response.status, 400);
    let message = body(&answer)["error"]["message"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(message.chars().count() < 200, "{message}");
    assert!(message.contains(MARK), "{message}");
}

#[test]
fn an_unknown_method_is_cut() {
    let method = "m".repeat(500);
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method });
    let (_, v, _) = Host::anonymous().mcp(&post(&body.to_string()));
    assert_cut(&mcp_message(&v), &method);
}

#[test]
fn an_unknown_tool_name_is_cut() {
    let host = Host::anonymous();
    let name = "日".repeat(500);
    let (_, v, _) = host.mcp(&call(&name, json!({})));
    assert_cut(&mcp_message(&v), &name);
}

#[test]
fn rest_paths_and_query_values_are_cut() {
    let host = Host::anonymous();
    let path = format!("/api/v1/{}", "p".repeat(500));
    let answer = host.call("GET", &path);
    assert_eq!(answer.response.status, 404);
    assert_cut(body(&answer)["error"]["message"].as_str().unwrap(), &path);
    let limit = "x".repeat(500);
    let answer = host.call("GET", &format!("/api/v1/items?limit={limit}"));
    assert_eq!(answer.response.status, 400);
    assert_cut(body(&answer)["error"]["message"].as_str().unwrap(), &limit);
}

#[test]
fn origins_versions_and_header_values_are_cut() {
    let host = Host::anonymous();
    let ping = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
    let origin = format!("https://{}.example", "o".repeat(500));
    let (status, v, _) = host.mcp(&post(ping).with_header("origin", &origin));
    assert_eq!(status, 403);
    assert_cut(&mcp_message(&v), &origin);

    let version = "9".repeat(500);
    let (status, v, _) = host.mcp(&post(ping).with_header("MCP-Protocol-Version", &version));
    assert_eq!(status, 400);
    assert_cut(&mcp_message(&v), &version);
    assert_cut(v["error"]["data"]["requested"].as_str().unwrap(), &version);

    let mut req = modern(
        "tools/call",
        json!({ "name": "list_tags", "arguments": {} }),
    );
    req.headers.retain(|(k, _)| k != "Mcp-Name");
    let name = "n".repeat(500);
    let (status, v, _) = host.mcp(&req.with_header("Mcp-Name", &name));
    assert_eq!(status, 400);
    assert_cut(&mcp_message(&v), &name);
}
