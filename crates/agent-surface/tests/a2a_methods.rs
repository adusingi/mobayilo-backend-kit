//! The A2A endpoint besides `SendMessage`: the other methods of A2A 1.0,
//! the JSON-RPC envelope and the `A2A-Version` rule.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use agent_surface::{Admission, Request};
use common::a2a::{call, code, post, raw, rpc};
use common::{Host, ORIGIN};
use serde_json::{Value, json};

fn answer(req: &Request) -> (u16, Value) {
    let (status, v, _) = Host::allowed().mcp(req);
    (status, v)
}

#[test]
fn no_task_is_kept() {
    for method in ["GetTask", "CancelTask"] {
        let (status, v) = answer(&rpc(method, json!({ "id": "some-task" })));
        assert_eq!((status, code(&v)), (200, json!(-32001)), "{method}");
        assert_eq!(v["error"]["data"][0]["reason"], "TASK_NOT_FOUND");
    }
    let (_, v) = answer(&rpc("ListTasks", json!({})));
    assert_eq!(
        v["result"],
        json!({ "tasks": [], "nextPageToken": "", "pageSize": 50, "totalSize": 0 })
    );
    let (_, v) = answer(&rpc("ListTasks", json!({ "pageSize": 7 })));
    assert_eq!(v["result"]["pageSize"], 7);
    for bad in [json!(0), json!(101), json!("5"), json!(1.5), json!(-1)] {
        let (_, v) = answer(&rpc("ListTasks", json!({ "pageSize": bad })));
        assert_eq!(code(&v), json!(-32602), "{bad}");
    }
}

#[test]
fn unsupported_capabilities_have_the_codes_of_the_standard() {
    for (method, want, reason) in [
        ("SendStreamingMessage", -32004, "UNSUPPORTED_OPERATION"),
        ("SubscribeToTask", -32004, "UNSUPPORTED_OPERATION"),
        ("GetExtendedAgentCard", -32004, "UNSUPPORTED_OPERATION"),
        (
            "CreateTaskPushNotificationConfig",
            -32003,
            "PUSH_NOTIFICATION_NOT_SUPPORTED",
        ),
        (
            "GetTaskPushNotificationConfig",
            -32003,
            "PUSH_NOTIFICATION_NOT_SUPPORTED",
        ),
        (
            "ListTaskPushNotificationConfigs",
            -32003,
            "PUSH_NOTIFICATION_NOT_SUPPORTED",
        ),
        (
            "DeleteTaskPushNotificationConfig",
            -32003,
            "PUSH_NOTIFICATION_NOT_SUPPORTED",
        ),
    ] {
        let (status, v) = answer(&rpc(method, json!({})));
        assert_eq!((status, code(&v)), (200, json!(want)), "{method}");
        assert_eq!(v["error"]["data"][0]["reason"], reason, "{method}");
    }
    for method in ["message/send", "tasks/get", "sendMessage", "tools/call"] {
        let (status, v) = answer(&rpc(method, json!({})));
        assert_eq!((status, code(&v)), (200, json!(-32601)), "{method}");
    }
}

#[test]
fn the_envelope_is_one_json_rpc_request_with_an_id() {
    let notification = json!({ "jsonrpc": "2.0", "method": "SendMessage",
        "params": { "message": common::a2a::message(json!([common::a2a::skill_part("save_item", common::a2a::save_input())])) } });
    let host = Host::allowed();
    let sent = host.send(&post(&notification));
    assert_eq!(sent.response.status, 202, "a notification runs nothing");
    assert!(sent.response.body.is_empty(), "and gets no reply");
    assert!(sent.report.is_none());
    assert!(host.backend.items.borrow().iter().all(|i| i.id != 7));
    // The rules before the parse still hold for a notification.
    let evil = post(&notification).with_header("origin", "https://evil.example");
    assert_eq!(host.send(&evil).response.status, 403);
    let mut big = post(&notification);
    big.body.resize(64 * 1024 + 1, b' ');
    assert_eq!(host.send(&big).response.status, 413);
    let limited = Host::refused(Admission::RateLimited {
        retry_after_secs: 9,
    });
    assert_eq!(limited.send(&post(&notification)).response.status, 429);
    for (body, want) in [
        ("{", -32700),
        ("[]", -32600),
        (r#"[{"jsonrpc":"2.0","id":1,"method":"ListTasks"}]"#, -32600),
        (r#"{"jsonrpc":"1.0","id":1,"method":"ListTasks"}"#, -32600),
        (
            r#"{"jsonrpc":"2.0","id":1,"method":"ListTasks","params":[]}"#,
            -32602,
        ),
    ] {
        let req = raw(body).with_header("A2A-Version", "1.0");
        let (status, v) = answer(&req);
        assert_eq!((status, code(&v)), (200, json!(want)), "{body}");
        assert!(
            v.get("id").is_some(),
            "JSON-RPC: id, null when unknown: {v}"
        );
    }
}

#[test]
fn the_version_is_1_0_from_the_header_or_the_query() {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "ListTasks" }).to_string();
    let with = |header: Option<&str>, target: &str| {
        let mut req = Request::new("POST", ORIGIN, target).with_body(body.clone().into_bytes());
        if let Some(h) = header {
            req = req.with_header("a2a-version", h);
        }
        answer(&req)
    };
    for ok in ["1.0", "1.0.1", " 1.0 ", "1.0.0"] {
        assert!(with(Some(ok), "/a2a").1.get("result").is_some(), "{ok}");
    }
    assert!(with(None, "/a2a?A2A-Version=1.0").1.get("result").is_some());
    assert!(
        with(None, "/a2a?A2A-Version=1.0.2")
            .1
            .get("result")
            .is_some()
    );
    for bad in [
        "", "0.3", "0.3.0", "2.0", "1.1", "1", "1.x", "v1.0", "1.0,0.3", "1.0.x",
    ] {
        let (status, v) = with(Some(bad), "/a2a");
        assert_eq!((status, code(&v)), (200, json!(-32009)), "{bad:?}");
        assert!(
            v["error"]["message"].as_str().unwrap().contains("1.0"),
            "{v}"
        );
        assert_eq!(v["error"]["data"][0]["reason"], "VERSION_NOT_SUPPORTED");
        assert_eq!(
            v["error"]["data"][0]["metadata"]["supportedVersions"],
            "1.0"
        );
    }
    // Absent means 0.3, as the standard says.
    assert_eq!(code(&with(None, "/a2a").1), json!(-32009));
    // The header counts before the query; a second copy is refused.
    assert_eq!(
        code(&with(Some("0.3"), "/a2a?A2A-Version=1.0").1),
        json!(-32009)
    );
    assert_eq!(
        code(&with(Some("1.0"), "/a2a?A2A-Version=0.3").1),
        json!(-32009)
    );
    assert_eq!(
        code(&with(None, "/a2a?A2A-Version=1.0&a2a-version=1.0").1),
        json!(-32009)
    );
    let twice = rpc("ListTasks", json!({})).with_header("a2a-version", "1.0");
    let (status, v) = answer(&twice);
    assert_eq!((status, code(&v)), (200, json!(-32009)), "{v}");
    assert!(
        v["error"]["message"].as_str().unwrap().contains("once"),
        "{v}"
    );
}

#[test]
fn a_wrong_version_runs_nothing() {
    let host = Host::allowed();
    let mut req = call("save_item", common::a2a::save_input());
    req.headers.retain(|(k, _)| k != "A2A-Version");
    let (_, v, answer) = host.mcp(&req.with_header("A2A-Version", "0.3"));
    assert_eq!(code(&v), json!(-32009));
    assert!(host.backend.items.borrow().iter().all(|i| i.id != 7));
    let report = answer.report.unwrap();
    assert_eq!(
        (report.call, report.outcome),
        ("save_item", "version_not_supported")
    );
}
