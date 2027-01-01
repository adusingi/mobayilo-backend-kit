//! The A2A endpoint follows the rules of `/mcp`: the browser origin rule,
//! 64 KiB, the host's decision about the caller, and the token rule. Each
//! `Admission` is tried on a public skill, a token skill, a text message
//! and `GetTask`.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use agent_surface::{Admission, Request};
use common::a2a::{call, code, raw, rpc, save_input, text};
use common::{Host, ORIGIN};
use serde_json::{Value, json};

/// What each request gives: a completed task, a failed one, a message, or
/// the HTTP status and JSON-RPC code of an error.
#[derive(Debug, PartialEq)]
enum Got {
    Task,
    Message,
    Error(u16, i64),
}

fn got(host: &Host, req: &Request) -> Got {
    let (status, v, _) = host.mcp(req);
    if v["result"]["task"]["status"]["state"] == "TASK_STATE_COMPLETED" {
        Got::Task
    } else if v["result"].get("message").is_some() {
        Got::Message
    } else {
        Got::Error(status, v["error"]["code"].as_i64().unwrap_or(0))
    }
}

fn requests() -> [Request; 4] {
    [
        call("list_tags", json!({})),
        call("save_item", save_input()),
        text("hello"),
        rpc("GetTask", json!({ "id": "t" })),
    ]
}

fn saved(host: &Host) -> bool {
    host.backend.items.borrow().iter().any(|i| i.id == 7)
}

#[test]
fn each_admission_against_each_kind_of_request() {
    use Got::{Error, Message, Task};
    let not_found = Error(200, -32001);
    let cases: [(Host, [Got; 4]); 5] = [
        (
            Host::anonymous(),
            [Task, Error(401, -31401), Message, not_found],
        ),
        (Host::allowed(), [Task, Task, Message, Error(200, -32001)]),
        (
            Host::refused(Admission::Unauthorized {
                challenge: "Bearer error=\"invalid_token\"".into(),
            }),
            [
                Error(401, -31401),
                Error(401, -31401),
                Error(401, -31401),
                Error(401, -31401),
            ],
        ),
        (
            Host::refused(Admission::Forbidden),
            [
                Error(403, -31403),
                Error(403, -31403),
                Error(403, -31403),
                Error(403, -31403),
            ],
        ),
        (
            Host::refused(Admission::RateLimited {
                retry_after_secs: 9,
            }),
            [
                Error(429, -31429),
                Error(429, -31429),
                Error(429, -31429),
                Error(429, -31429),
            ],
        ),
    ];
    for (host, want) in cases {
        let found: Vec<Got> = requests().iter().map(|r| got(&host, r)).collect();
        assert_eq!(found, want, "{:?}", host.admission);
        assert_eq!(
            saved(&host),
            host.admission == Admission::Allowed,
            "{:?}",
            host.admission
        );
    }
}

#[test]
fn refusals_carry_their_headers() {
    let (_, v, answer) = Host::anonymous().mcp(&call("save_item", save_input()));
    assert_eq!(
        answer.response.header_value("www-authenticate"),
        Some("Bearer realm=\"catalog\"")
    );
    assert!(
        v["error"]["message"].as_str().unwrap().contains("/tokens"),
        "{v}"
    );
    assert_eq!(
        answer
            .response
            .header_value("access-control-expose-headers"),
        Some("WWW-Authenticate")
    );
    let host = Host::refused(Admission::Unauthorized {
        challenge: "Bearer error=\"invalid_token\"".into(),
    });
    let (_, _, answer) = host.mcp(&call("list_tags", json!({})));
    assert_eq!(
        answer.response.header_value("www-authenticate"),
        Some("Bearer error=\"invalid_token\"")
    );
    let host = Host::refused(Admission::RateLimited {
        retry_after_secs: 9,
    });
    let (_, v, answer) = host.mcp(&call("list_tags", json!({})));
    assert_eq!(answer.response.header_value("retry-after"), Some("9"));
    assert_eq!(v["id"], Value::Null);
    let report = answer.report.unwrap();
    assert_eq!((report.call, report.outcome), ("list_tags", "rate_limited"));
}

#[test]
fn browser_origins_follow_the_mcp_rule() {
    let mut host = Host::allowed();
    let evil = call("save_item", save_input()).with_header("origin", "https://evil.example");
    let (status, v, answer) = host.mcp(&evil);
    assert_eq!((status, code(&v)), (403, json!(-32600)));
    assert!(
        answer
            .response
            .header_value("access-control-allow-origin")
            .is_none()
    );
    assert!(!saved(&host));
    for ok in [ORIGIN, "http://localhost:5173", "http://[::1]:3000"] {
        let (status, _, answer) = host.mcp(&call("list_tags", json!({})).with_header("origin", ok));
        assert_eq!(status, 200, "{ok}");
        assert_eq!(
            answer.response.header_value("access-control-allow-origin"),
            Some(ok)
        );
        assert_eq!(answer.response.header_value("vary"), Some("Origin"));
    }
    host.origins = vec!["https://evil.example"];
    assert_eq!(host.mcp(&evil).0, 200, "listed by the host");
    let (_, _, answer) = Host::anonymous().mcp(&call("list_tags", json!({})));
    assert_eq!(
        answer.response.header_value("access-control-allow-origin"),
        Some("*")
    );
}

#[test]
fn a_large_body_is_refused_before_it_is_read() {
    let host = Host::allowed();
    let mut big = call("save_item", save_input());
    big.body.resize(64 * 1024 + 1, b' ');
    let (status, v, answer) = host.mcp(&big);
    assert_eq!((status, code(&v)), (413, json!(-32600)));
    assert!(answer.report.is_none() && !saved(&host));
    let mut fits = call("save_item", save_input());
    fits.body.resize(64 * 1024, b' ');
    assert_eq!(host.mcp(&fits).0, 200);
}

#[test]
fn cors_preflight_and_methods() {
    let host = Host::anonymous();
    let pre = host.send(
        &Request::new("OPTIONS", ORIGIN, "/a2a").with_header("origin", "http://localhost:5173"),
    );
    assert_eq!(pre.response.status, 204);
    assert_eq!(
        pre.response.header_value("access-control-allow-headers"),
        Some("Content-Type, Accept, Authorization, A2A-Version, A2A-Extensions")
    );
    assert_eq!(
        pre.response.header_value("access-control-allow-methods"),
        Some("POST, OPTIONS")
    );
    let limited = Host::refused(Admission::RateLimited {
        retry_after_secs: 1,
    });
    assert_eq!(
        limited.call("OPTIONS", "/a2a").response.status,
        204,
        "never refused"
    );
    for method in ["GET", "PUT", "DELETE"] {
        let res = host.call(method, "/a2a").response;
        assert_eq!(res.status, 405, "{method}");
        assert_eq!(res.header_value("allow"), Some("POST, OPTIONS"));
    }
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
        let (status, v, answer) = Host::refused(admission).mcp(&raw(""));
        assert_eq!(
            (status, v["error"]["code"].as_i64()),
            (expected.0, Some(expected.1))
        );
        assert_eq!(v.get("id"), Some(&Value::Null), "an id that is not known");
        let challenge = answer.response.header_value("www-authenticate");
        assert_eq!(challenge.is_some(), status == 401);
    }
    let (status, v, _) = Host::allowed().mcp(&raw(""));
    assert_eq!((status, code(&v)), (200, json!(-32700)));
}
