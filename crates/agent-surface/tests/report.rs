//! The usage report: one per tool call or MCP `initialize`, with the call,
//! the interface, the outcome and the client name, and nothing else.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use agent_surface::{Admission, Interface, Report, Request};
use common::{Host, ORIGIN, call, json_request, legacy, modern, post};
use serde_json::json;

fn report(
    call: &'static str,
    interface: Interface,
    outcome: &'static str,
    client: Option<&str>,
) -> Report {
    Report {
        call,
        interface,
        outcome,
        client: client.map(str::to_owned),
    }
}

#[test]
fn rest_and_utcp_calls() {
    let host = Host::anonymous();
    let answer = host.call("GET", "/api/v1/items/2?secret=alice");
    assert_eq!(
        answer.report,
        Some(report("get_item", Interface::Rest, "ok", None))
    );
    let utcp =
        Request::new("GET", ORIGIN, "/api/v1/items/99").with_header("x-agent-surface", "UTCP");
    assert_eq!(
        host.send(&utcp).report,
        Some(report("get_item", Interface::Utcp, "not_found", None))
    );
    let cli = Request::new("GET", ORIGIN, "/api/v1/tags").with_header("X-Agent-Surface", "cli");
    assert_eq!(
        host.send(&cli).report,
        Some(report("list_tags", Interface::Cli, "ok", None))
    );
    let answer = host.send(&json_request(
        "POST",
        "/api/v1/items",
        &json!({ "title": "Alice's notes" }),
    ));
    assert_eq!(
        answer.report,
        Some(report("save_item", Interface::Rest, "unauthorized", None))
    );
    let limited = Host::refused(Admission::RateLimited {
        retry_after_secs: 1,
    });
    assert_eq!(
        limited.call("GET", "/api/v1/tags").report,
        Some(report("list_tags", Interface::Rest, "rate_limited", None))
    );
    // Not calls: unknown routes, preflights, documents.
    for (method, path) in [
        ("GET", "/api/v1/nope"),
        ("OPTIONS", "/api/v1/tags"),
        ("GET", "/utcp"),
    ] {
        assert!(host.call(method, path).report.is_none(), "{method} {path}");
    }
}

#[test]
fn mcp_calls() {
    let host = Host::anonymous();
    let init = legacy(
        "initialize",
        json!({ "clientInfo": { "name": "claude-code\u{7}\u{e9}", "version": "2" } }),
    );
    assert_eq!(
        host.send(&init).report,
        Some(report(
            "initialize",
            Interface::Mcp,
            "ok",
            Some("claude-code")
        ))
    );
    let req = modern(
        "tools/call",
        json!({ "name": "get_item", "arguments": { "id": 2 } }),
    );
    assert_eq!(
        host.send(&req).report,
        Some(report(
            "get_item",
            Interface::Mcp,
            "ok",
            Some("test-client")
        ))
    );
    let answer = host.send(&call("get_item", json!({ "id": 99 })));
    assert_eq!(
        answer.report,
        Some(report("get_item", Interface::Mcp, "not_found", None))
    );
    let answer = host.send(&call("alice@example.com", json!({})));
    assert_eq!(
        answer.report,
        Some(report("unknown", Interface::Mcp, "invalid_params", None))
    );
    let answer = host.send(&call("save_item", json!({})));
    assert_eq!(
        answer.report,
        Some(report("save_item", Interface::Mcp, "unauthorized", None))
    );
    let long = "x".repeat(300);
    let init = legacy("initialize", json!({ "clientInfo": { "name": long } }));
    assert_eq!(host.send(&init).report.unwrap().client.unwrap().len(), 64);
    // Other methods and notifications are not calls.
    for req in [
        legacy("tools/list", json!({})),
        post(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#),
    ] {
        assert!(host.send(&req).report.is_none());
    }
    let limited = Host::refused(Admission::RateLimited {
        retry_after_secs: 1,
    });
    let answer = limited.send(&call("list_tags", json!({})));
    assert_eq!(
        answer.report,
        Some(report("list_tags", Interface::Mcp, "rate_limited", None))
    );
}

#[test]
fn target_names_the_tool_before_dispatch() {
    let registry = &common::REGISTRY;
    let rest = Request::new("PATCH", ORIGIN, "/api/v1/items/1");
    assert_eq!(registry.target(&rest).map(|t| t.name), Some("rename_item"));
    assert_eq!(
        registry
            .target(&call("save_item", json!({})))
            .map(|t| t.name),
        Some("save_item")
    );
    assert!(registry.target(&legacy("tools/list", json!({}))).is_none());
    assert!(
        registry
            .target(&Request::new("GET", ORIGIN, "/utcp"))
            .is_none()
    );
}

/// Review 19b M1: the report names what the dispatcher ran, even when a
/// key is repeated (the last one counts, as in the dispatcher).
#[test]
fn the_report_names_the_call_that_ran() {
    let save = r#"{"id":7,"slug":"plane","title":"Plane","tags":[]}"#;
    for body in [
        format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"ping","method":"tools/call","params":{{"name":"save_item","arguments":{save}}}}}"#
        ),
        format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{}},"params":{{"name":"save_item","arguments":{save}}}}}"#
        ),
        format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"list_tags","name":"save_item","arguments":{save}}}}}"#
        ),
    ] {
        let host = Host::allowed();
        let answer = host.send(&post(&body));
        assert_eq!(answer.response.status, 200, "{body}");
        assert!(
            host.backend.items.borrow().iter().any(|i| i.id == 7),
            "{body}"
        );
        assert_eq!(
            answer.report,
            Some(report("save_item", Interface::Mcp, "ok", None)),
            "{body}"
        );
    }
}

/// Review 19b M1: a notification runs nothing, so it gives no report, with
/// any admission.
#[test]
fn a_notification_gives_no_report() {
    let body = r#"{"jsonrpc":"2.0","method":"tools/call","params":{"name":"save_item","arguments":{"id":7,"slug":"plane","title":"Plane","tags":[]}}}"#;
    for host in [
        Host::allowed(),
        Host::refused(Admission::Unauthorized {
            challenge: "Bearer".into(),
        }),
    ] {
        let answer = host.send(&post(body));
        assert_eq!(answer.response.status, 202);
        assert_eq!(answer.report, None);
        assert!(!host.backend.items.borrow().iter().any(|i| i.id == 7));
    }
}

/// Review 19b G31: only a `tools/call` request names a tool; another method
/// with `params.name`, or a notification, names none.
#[test]
fn target_names_no_tool_for_other_methods_or_notifications() {
    let registry = &common::REGISTRY;
    for body in [
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{"name":"save_item"}}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":"prompts/get","params":{"name":"save_item"}}"#,
        r#"{"jsonrpc":"2.0","method":"tools/call","params":{"name":"save_item"}}"#,
    ] {
        assert!(registry.target(&post(body)).is_none(), "{body}");
    }
}
