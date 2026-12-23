//! The A2A view in the usage report and in `Registry::target`, and the rule
//! that an error repeats at most 100 characters of the caller's text.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use agent_surface::{Interface, Report};
use common::a2a::{call, post, rpc, save_input, send_parts, skill_part, text};
use common::{Host, REGISTRY};
use serde_json::{Value, json};

fn report(call: &'static str, outcome: &'static str) -> Option<Report> {
    Some(Report {
        call,
        interface: Interface::A2a,
        outcome,
        client: None,
    })
}

#[test]
fn one_report_for_each_send_message_that_names_a_skill() {
    assert_eq!(Interface::A2a.as_str(), "a2a");
    let host = Host::anonymous();
    assert_eq!(
        host.send(&call("get_item", json!({ "id": 1 }))).report,
        report("get_item", "ok")
    );
    assert_eq!(
        host.send(&call("get_item", json!({ "id": 99 }))).report,
        report("get_item", "not_found")
    );
    assert_eq!(
        host.send(&call("save_item", save_input())).report,
        report("save_item", "unauthorized")
    );
    assert_eq!(
        host.send(&call("alice@example.com", json!({}))).report,
        report("unknown", "invalid_params")
    );
    // Input that does not fit the tool, as at REST and MCP.
    assert_eq!(
        host.send(&call("get_item", json!({ "id": "x" }))).report,
        report("get_item", "invalid_request")
    );
    let two = send_parts(json!([
        skill_part("list_tags", json!({})),
        skill_part("get_item", json!({}))
    ]));
    assert_eq!(
        host.send(&two).report,
        None,
        "two data parts name no one skill"
    );
    for req in [
        text("hi"),
        rpc("GetTask", json!({ "id": "x" })),
        rpc("ListTasks", json!({})),
    ] {
        assert!(host.send(&req).report.is_none());
    }
}

#[test]
fn target_names_the_skill_of_the_message() {
    let save = call("save_item", save_input());
    assert_eq!(REGISTRY.target(&save).map(|t| t.name), Some("save_item"));
    // A message that is refused later still names its tool, so the host
    // can decide first; nothing else names one.
    let mut refused = common::a2a::message(json!([skill_part("rename_item", json!({}))]));
    refused["taskId"] = json!("t");
    let req = rpc("SendMessage", json!({ "message": refused }));
    assert_eq!(REGISTRY.target(&req).map(|t| t.name), Some("rename_item"));
    let notification = post(&json!({ "jsonrpc": "2.0", "method": "SendMessage",
        "params": { "message": common::a2a::message(json!([skill_part("save_item", save_input())])) } }));
    // A body above 64 KiB names nothing: the endpoint refuses it unread.
    let mut big = common::a2a::message(json!([skill_part("save_item", save_input())]));
    big["metadata"] = json!({ "pad": "x".repeat(agent_surface::MAX_BODY_BYTES) });
    let big = rpc("SendMessage", json!({ "message": big }));
    for req in [
        text("hi"),
        rpc("GetTask", json!({ "id": "x" })),
        call("nope", json!({})),
        notification,
        big,
    ] {
        assert!(REGISTRY.target(&req).is_none());
    }
}

/// Review 19b M1 for A2A: a repeated key counts once, with its last value,
/// in the dispatcher, the report and `target` alike.
#[test]
fn a_repeated_key_names_the_skill_that_runs() {
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"SendMessage","params":{"message":{"messageId":"m","role":"ROLE_USER","parts":[{"data":{"skill":"list_tags","skill":"save_item","input":{"id":7,"slug":"p","title":"P","tags":[]}}}]}}}"#;
    let req = common::a2a::raw(body).with_header("A2A-Version", "1.0");
    assert_eq!(REGISTRY.target(&req).map(|t| t.name), Some("save_item"));
    let host = Host::allowed();
    let answer = host.send(&req);
    assert_eq!(answer.report, report("save_item", "ok"));
    assert!(host.backend.items.borrow().iter().any(|i| i.id == 7));
}

const MARK: &str = "… [cut]";

fn message(req: &agent_surface::Request) -> String {
    let (_, v, _) = Host::allowed().mcp(req);
    v["error"]["message"].as_str().unwrap().to_owned()
}

fn assert_cut(message: &str, sent: &str) {
    let kept: String = sent.chars().take(100).collect();
    let more: String = sent.chars().take(101).collect();
    assert!(message.contains(&format!("{kept}{MARK}")), "{message}");
    assert!(!message.contains(&more), "{message}");
}

#[test]
fn caller_text_in_errors_is_cut() {
    let name = "日".repeat(500);
    assert_cut(&message(&call(&name, json!({}))), &name);
    let method = "m".repeat(500);
    assert_cut(&message(&rpc(&method, json!({}))), &method);
    let key = "k".repeat(500);
    let part = json!({ "data": { "skill": "list_tags", key.clone(): 1 } });
    assert_cut(&message(&send_parts(json!([part]))), &key);
    let version = "9".repeat(500);
    let mut req = rpc("ListTasks", json!({}));
    req.headers.retain(|(k, _)| k != "A2A-Version");
    assert_cut(
        &message(&req.with_header("A2A-Version", &version)),
        &version,
    );
    let media = "x".repeat(500);
    let part = json!({ "data": { "skill": "list_tags" }, "mediaType": media.clone() });
    assert_cut(&message(&send_parts(json!([part]))), &media);
    // A value of the input is cut in the serde message too.
    let (_, v, _) = Host::allowed().mcp(&call("get_item", json!({ "id": "A".repeat(60_000) })));
    let detail: &Value = &v["error"]["data"][0]["fieldViolations"][0]["description"];
    assert!(detail.as_str().unwrap().len() < 300, "{detail}");
}
