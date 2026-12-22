//! No drift: `testkit::check` passes on the neutral registry, the served
//! MCP `tools/list` is the registry view, and every REST route of the UTCP
//! manual answers.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use agent_surface::Request;
use agent_surface::testkit::check;
use common::{Host, ORIGIN, REGISTRY, legacy};
use serde_json::{Value, json};

#[test]
fn the_neutral_registry_passes_the_check() {
    check(&REGISTRY).unwrap();
}

#[test]
fn the_served_tools_list_is_the_registry_view() {
    let host = Host::anonymous();
    let (_, v, _) = host.mcp(&legacy("tools/list", json!({})));
    assert_eq!(v["result"]["tools"], Value::Array(REGISTRY.mcp_tools()));
}

#[test]
fn every_rest_route_of_the_utcp_manual_answers() {
    let host = Host::allowed();
    let utcp = REGISTRY.utcp_manual(ORIGIN);
    for (i, t) in REGISTRY.tools.iter().enumerate() {
        let tpl = &utcp["tools"][i]["tool_call_template"];
        let url = tpl["url"].as_str().unwrap();
        let path = url.strip_prefix(ORIGIN).unwrap().replace("{id}", "1");
        assert_eq!(tpl["http_method"], t.rest.method.as_str());
        let mut req = Request::new(t.rest.method.as_str(), ORIGIN, &path);
        for (k, v) in tpl["headers"].as_object().unwrap() {
            req = req.with_header(k, v.as_str().unwrap());
        }
        let answer = host.send(&req);
        // Routed (no 404 or 405), and JSON.
        assert!(
            ![404, 405].contains(&answer.response.status),
            "{} {path}: {}",
            t.name,
            answer.response.status
        );
        assert_eq!(
            answer.response.header_value("content-type"),
            Some("application/json")
        );
        assert_eq!(
            answer.report.unwrap().interface,
            agent_surface::Interface::Utcp
        );
    }
}
