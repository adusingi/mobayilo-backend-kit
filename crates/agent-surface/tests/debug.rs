//! Review 19b M3: the `Debug` form of the public types shows no secret. A
//! host may log a request (`tracing::debug!(?request)`) or an answer.
#![allow(clippy::unwrap_used, missing_docs)]

mod common;

use agent_surface::{Request, Response};
use common::{Host, ORIGIN, call};
use serde_json::json;

const SECRET: &str = "app_SECRETSECRETSECRET";

#[test]
fn a_request_shows_header_and_query_names_only() {
    let req = Request::new(
        "POST",
        ORIGIN,
        &format!("/api/v1/items?{SECRET}&limit=2&access_token={SECRET}&a=1&{SECRET}"),
    )
    .with_header("Authorization", &format!("Bearer {SECRET}"))
    .with_header("X-API-Key", SECRET)
    .with_header("Cookie", &format!("session={SECRET}"))
    .with_body(format!(r#"{{"token":"{SECRET}"}}"#));
    // A query part without `=` can be a bare token (review 19c L2).
    let text = format!("{req:?}");
    assert!(!text.contains("SECRET"), "{text}");
    for shown in [
        "POST",
        ORIGIN,
        "/api/v1/items",
        "\"Authorization\"",
        "\"X-API-Key\"",
        "\"Cookie\"",
        "\"limit\"",
        "\"access_token\"",
        "body_len: 34",
    ] {
        assert!(text.contains(shown), "{shown} in {text}");
    }
    let pretty = format!("{req:#?}");
    assert!(!pretty.contains("SECRET"), "{pretty}");
}

#[test]
fn a_response_and_an_answer_show_the_body_length_only() {
    let res = Response::json(200, &json!({ "token": SECRET }));
    let text = format!("{res:?}");
    assert!(!text.contains("SECRET"), "{text}");
    assert!(text.contains("status: 200"), "{text}");
    assert!(text.contains("content-type"), "{text}");
    assert!(text.contains("body_len: 34"), "{text}");
    // A tool output can hold a secret (a tool that makes a token).
    let host = Host::allowed();
    let answer = host.send(&call(
        "save_item",
        json!({ "id": 7, "slug": "plane", "title": SECRET, "tags": [] }),
    ));
    assert_eq!(answer.response.status, 200);
    let text = format!("{answer:?}");
    assert!(!text.contains("SECRET"), "{text}");
    assert!(
        text.contains("save_item"),
        "the report stays visible: {text}"
    );
}
