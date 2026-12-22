//! REST dispatch: routing, path and query mapping, the envelope, access,
//! CORS and limits.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use agent_surface::rest::{Route, build_input, route};
use agent_surface::{Admission, Request};
use common::registry::TOOLS;
use common::{Host, ORIGIN, body, json_request};
use serde_json::json;

#[test]
fn routing() {
    assert!(
        matches!(route(&TOOLS, "PUT", "/api/v1/items"), Route::MethodNotAllowed(m) if m.len() == 2)
    );
    assert!(matches!(
        route(&TOOLS, "GET", "/api/v1/nope"),
        Route::NotFound
    ));
    assert!(matches!(
        route(&TOOLS, "GET", "/api/v1/items/"),
        Route::NotFound
    ));
    let Route::Tool(t, params) = route(&TOOLS, "GET", "/api/v1/items/hammer") else {
        panic!()
    };
    assert_eq!(
        build_input(t, &params, &[], b"").unwrap(),
        json!({ "slug": "hammer" })
    );
    let Route::Tool(t, params) = route(&TOOLS, "GET", "/api/v1/items/%E6%97%A5-1") else {
        panic!()
    };
    assert_eq!(
        build_input(t, &params, &[], b"").unwrap(),
        json!({ "slug": "日-1" })
    );
    let Route::Tool(t, params) = route(&TOOLS, "GET", "/api/v1/items/42") else {
        panic!()
    };
    assert_eq!(
        build_input(t, &params, &[], b"").unwrap(),
        json!({ "id": 42 })
    );
}

#[test]
fn input_mapping_errors() {
    let Route::Tool(t, _) = route(&TOOLS, "GET", "/api/v1/items") else {
        panic!()
    };
    let bad = [("limit".to_owned(), "ten".to_owned())];
    assert_eq!(
        build_input(t, &[], &bad, b"").unwrap_err().code,
        "invalid_request"
    );
    let Route::Tool(t, params) = route(&TOOLS, "PATCH", "/api/v1/items/7") else {
        panic!()
    };
    assert_eq!(
        build_input(t, &params, &[], br#"{"id":8}"#)
            .unwrap_err()
            .code,
        "invalid_request"
    );
    assert_eq!(
        build_input(t, &params, &[], b"[1]").unwrap_err().code,
        "invalid_json"
    );
    assert_eq!(
        build_input(t, &params, &[], b"{").unwrap_err().code,
        "invalid_json"
    );
    let Route::Tool(t, _) = route(&TOOLS, "GET", "/api/v1/search") else {
        panic!()
    };
    assert_eq!(
        build_input(t, &[], &[], b"").unwrap_err().code,
        "invalid_request"
    );
}

#[test]
fn public_reads_answer_the_envelope_with_open_cors() {
    let host = Host::anonymous();
    let answer = host.call("GET", "/api/v1/items?limit=2&tag=tools&unknown=1");
    let res = &answer.response;
    assert_eq!(res.status, 200);
    assert_eq!(res.header_value("content-type"), Some("application/json"));
    assert_eq!(res.header_value("access-control-allow-origin"), Some("*"));
    let v = body(&answer);
    assert_eq!(v["success"], true);
    assert_eq!(v["data"]["items"].as_array().unwrap().len(), 2);
    let v = body(&host.call("GET", "/api/v1/items/saw"));
    assert_eq!(v["data"]["id"], 2);
    let answer = host.call("GET", "/api/v1/items/99");
    assert_eq!(answer.response.status, 404);
    assert_eq!(
        body(&answer),
        json!({ "success": false, "error": { "code": "not_found", "message": "No such item" } })
    );
    assert_eq!(
        answer.response.header_value("access-control-allow-origin"),
        Some("*")
    );
    // The caller's backend sets the cap.
    assert_eq!(
        body(&host.call("GET", "/api/v1/items?limit=50"))["data"]["limit"],
        5
    );
    assert_eq!(
        body(&Host::allowed().call("GET", "/api/v1/items?limit=50"))["data"]["limit"],
        50
    );
}

#[test]
fn unknown_routes_and_methods() {
    let host = Host::anonymous();
    let answer = host.call("GET", "/api/v1/nope");
    assert_eq!(answer.response.status, 404);
    assert!(
        body(&answer)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("/api/v1/openapi.json")
    );
    assert!(answer.report.is_none());
    let answer = host.call("PUT", "/api/v1/items");
    assert_eq!(answer.response.status, 405);
    assert_eq!(answer.response.header_value("allow"), Some("GET, POST"));
    assert!(
        host.try_send(&Request::new("GET", ORIGIN, "/")).is_none(),
        "not a surface path"
    );
    assert!(
        host.try_send(&Request::new("GET", ORIGIN, "/api/v10"))
            .is_none()
    );
}

#[test]
fn token_tools_need_an_allowed_caller() {
    let item = json!({ "id": 7, "slug": "plane", "title": "Plane", "tags": [] });
    let anonymous = Host::anonymous();
    let answer = anonymous.send(&json_request("POST", "/api/v1/items", &item));
    let res = &answer.response;
    assert_eq!(res.status, 401);
    assert_eq!(
        res.header_value("www-authenticate"),
        Some("Bearer realm=\"catalog\"")
    );
    assert!(
        res.header_value("access-control-allow-origin").is_none(),
        "no CORS on token tools"
    );
    assert_eq!(body(&answer)["error"]["code"], "unauthorized");

    let host = Host::allowed();
    let answer = host.send(&json_request("POST", "/api/v1/items", &item));
    assert_eq!(answer.response.status, 201, "a new item");
    assert!(
        answer
            .response
            .header_value("access-control-allow-origin")
            .is_none()
    );
    assert_eq!(body(&answer)["data"]["created"], true);
    let answer = host.send(&json_request("POST", "/api/v1/items", &item));
    assert_eq!(answer.response.status, 200, "the same item again");
    let answer = host.send(&json_request(
        "PATCH",
        "/api/v1/items/1",
        &json!({ "title": "Mallet" }),
    ));
    assert_eq!(body(&answer)["data"]["title"], "Mallet");
    let answer = host.send(&json_request(
        "PATCH",
        "/api/v1/items/1",
        &json!({ "title": "A", "tittle": "B" }),
    ));
    assert_eq!(answer.response.status, 400);
    assert!(
        body(&answer)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("tittle")
    );
}

#[test]
fn refusals_of_the_host() {
    let host = Host::refused(Admission::Forbidden);
    let answer = host.send(&json_request("POST", "/api/v1/items", &json!({})));
    assert_eq!(
        (
            answer.response.status,
            body(&answer)["error"]["code"].clone()
        ),
        (403, json!("forbidden"))
    );
    let host = Host::refused(Admission::Unauthorized {
        challenge: "Bearer error=\"invalid_token\"".into(),
    });
    let answer = host.call("GET", "/api/v1/tags");
    assert_eq!(answer.response.status, 401, "public tools too");
    assert_eq!(
        answer.response.header_value("www-authenticate"),
        Some("Bearer error=\"invalid_token\"")
    );
    let host = Host::refused(Admission::RateLimited {
        retry_after_secs: 60,
    });
    for target in ["/api/v1/tags", "/api/v1/nope"] {
        let answer = host.call("GET", target);
        assert_eq!(answer.response.status, 429, "{target}");
        assert_eq!(answer.response.header_value("retry-after"), Some("60"));
        assert_eq!(body(&answer)["error"]["code"], "rate_limited");
    }
}

#[test]
fn preflights_and_limits() {
    let host = Host::refused(Admission::RateLimited {
        retry_after_secs: 60,
    });
    let pre = host.call("OPTIONS", "/api/v1/items").response;
    assert_eq!(pre.status, 204, "a preflight is never refused");
    assert_eq!(
        pre.header_value("access-control-allow-methods"),
        Some("GET, OPTIONS")
    );
    assert!(
        pre.header_value("access-control-allow-headers")
            .unwrap()
            .contains("X-Agent-Surface")
    );
    let pre = host.call("OPTIONS", "/api/v1/items/1").response;
    assert_eq!(
        pre.header_value("access-control-allow-methods"),
        Some("GET, OPTIONS")
    );
    let host = Host::allowed();
    let big = Request::new("POST", ORIGIN, "/api/v1/items").with_body(vec![b' '; 64 * 1024 + 1]);
    let answer = host.send(&big);
    assert_eq!(
        (
            answer.response.status,
            body(&answer)["error"]["code"].clone()
        ),
        (413, json!("payload_too_large"))
    );
}
