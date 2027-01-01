//! `rest::client_request`: the request of a client is the one that the
//! router turns back into the same input.
#![allow(clippy::unwrap_used, clippy::panic, missing_docs)]

mod common;

use agent_surface::rest::{Route, build_input, client_request, route};
use common::registry::REGISTRY;
use serde_json::{Value, json};

fn there_and_back(tool: &str, input: &Value) -> Value {
    let tool = REGISTRY.tool(tool).unwrap();
    let request = client_request(tool, input).unwrap();
    let target = request.target();
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let Route::Tool(found, params) = route(REGISTRY.tools, tool.rest.method.as_str(), path) else {
        panic!("{target} is not a route");
    };
    assert_eq!(found.name, tool.name);
    let query: Vec<_> = form_urlencoded::parse(query.as_bytes())
        .into_owned()
        .collect();
    let body = request.body.map(|b| b.to_string()).unwrap_or_default();
    build_input(found, &params, &query, body.as_bytes()).unwrap()
}

#[test]
fn the_router_reads_back_the_input() {
    for (tool, input) in [
        ("list_items", json!({})),
        ("list_items", json!({"limit": 2, "tag": "a&b=c d/é?#%"})),
        ("search_items", json!({"q": "東京 100%"})),
        ("get_item", json!({"id": 7})),
        ("get_item", json!({"slug": "a/b?c#d é"})),
        ("rename_item", json!({"id": 1, "title": "Big \"hammer\""})),
    ] {
        assert_eq!(there_and_back(tool, &input), input, "{tool}");
    }
}

#[test]
fn null_is_no_value_outside_a_body() {
    for (tool, input, want) in [
        ("list_items", json!({"limit": null, "tag": null}), json!({})),
        (
            "get_item",
            json!({"id": null, "slug": "saw"}),
            json!({"slug": "saw"}),
        ),
    ] {
        assert_eq!(there_and_back(tool, &input), want, "{tool}");
    }
    let tool = REGISTRY.tool("get_item").unwrap();
    client_request(tool, &json!({"id": null})).unwrap_err();
}

#[test]
fn a_path_value_that_changes_the_route_is_refused() {
    let tool = REGISTRY.tool("get_item").unwrap();
    for input in [
        json!({}),
        json!({"slug": ""}),
        json!({"slug": "."}),
        json!({"slug": ".."}),
    ] {
        let err = client_request(tool, &input).unwrap_err();
        assert_eq!(err.code, "invalid_request", "{input}");
    }
}

#[test]
fn an_input_that_the_router_reads_as_another_one_is_refused() {
    for (tool, input, want) in [
        ("get_item", json!({"slug": "42"}), "{\"id\":42}"),
        ("get_item", json!({"slug": "007"}), "{\"id\":7}"),
        ("get_item", json!({"id": "saw"}), "{\"slug\":\"saw\"}"),
        ("get_item", json!({"id": 7, "slug": "saw"}), "not both"),
        ("list_items", json!({"limti": 5}), "no field \"limti\""),
        ("list_items", json!({"limit": "x"}), "whole number"),
        ("get_item", json!({"id": 7, "more": 1}), "no field \"more\""),
    ] {
        let tool = REGISTRY.tool(tool).unwrap();
        let err = client_request(tool, &input).unwrap_err();
        assert_eq!(err.code, "invalid_request", "{input}");
        assert!(err.message.contains(want), "{input}: {}", err.message);
    }
    // A number that is too large for an id is a slug for the router too.
    let large = json!({"slug": "99999999999999999999999"});
    assert_eq!(there_and_back("get_item", &large), large);
}
