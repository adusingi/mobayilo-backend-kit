//! Mutation tests of the A2A checks: each drift of the card or of the
//! `llms.txt` example from the registry and the endpoint is reported.
#![allow(clippy::unwrap_used)]

use crate::fixtures::registry;

use serde_json::{Value, json};

use super::views::Documents;
use registry::REGISTRY;

fn docs() -> Documents {
    Documents::of(&REGISTRY, "https://registry.test")
}

fn problems(d: &Documents) -> Vec<String> {
    let mut out = Vec::new();
    super::a2a::check(&REGISTRY, d, &mut out);
    out
}

/// The skill-call extension of the card.
fn skill_call(d: &mut Documents) -> &mut Value {
    let extensions = d.card["capabilities"]["extensions"].as_array_mut().unwrap();
    extensions
        .iter_mut()
        .find(|e| e["uri"].as_str().unwrap().ends_with("/skill-call/v1"))
        .unwrap()
}

#[test]
fn the_unchanged_a2a_view_passes() {
    assert_eq!(problems(&docs()), Vec::<String>::new());
}

#[test]
fn a_card_without_the_endpoint_fails() {
    let want =
        ["the A2A card does not list https://registry.test/a2a (JSONRPC 1.0) as its one interface"];
    for change in [
        json!([]),
        json!([{ "url": "https://registry.test/mcp", "protocolBinding": "JSONRPC", "protocolVersion": "1.0" }]),
        json!([{ "url": "https://registry.test/a2a", "protocolBinding": "HTTP+JSON", "protocolVersion": "1.0" }]),
        json!([{ "url": "https://registry.test/a2a", "protocolBinding": "JSONRPC", "protocolVersion": "0.3" }]),
    ] {
        let mut d = docs();
        d.card["supportedInterfaces"] = change;
        assert_eq!(problems(&d), want);
    }
}

#[test]
fn a_skill_call_extension_that_drifts_fails() {
    let mut d = docs();
    skill_call(&mut d)["uri"] = json!("https://example.com/skill-call/v2");
    assert_eq!(
        problems(&d),
        [
            "the A2A card does not declare the extension https://github.com/adusingi/mobayilo-backend-kit/agent-surface/extensions/skill-call/v1"
        ]
    );
    let mut d = docs();
    skill_call(&mut d)["params"]["inputSchemas"]["get_item"]["properties"]["id"] =
        json!({ "type": "string" });
    assert_eq!(
        problems(&d),
        ["get_item: the skill-call input schema differs from MCP"]
    );
    let mut d = docs();
    let schemas = skill_call(&mut d)["params"]["inputSchemas"]
        .as_object_mut()
        .unwrap();
    schemas.remove("rename_item");
    assert!(
        problems(&d)[0].starts_with("the skill-call extension has schemas for"),
        "{:?}",
        problems(&d)
    );
}

#[test]
fn a_skill_example_that_the_endpoint_reads_otherwise_fails() {
    let changed = |example: Value| {
        let mut d = docs();
        d.card["skills"][2]["examples"] = example;
        problems(&d)
    };
    assert_eq!(
        changed(json!([r#"{"skill":"get_item","input":{"id":2}}"#])),
        [
            r#"get_item: the A2A example {"skill":"get_item","input":{"id":2}} calls get_item with {"id":2}, not get_item with {"id":1}"#
        ]
    );
    assert_eq!(
        changed(json!([r#"{"skill":"get_item","id":1}"#])),
        [
            r#"get_item: the A2A example {"skill":"get_item","id":1} is refused: message.parts[0].data holds only skill and input, not "id": the arguments go in input"#
        ]
    );
    assert_eq!(
        changed(json!(["get_item {\"id\":1}"])),
        ["get_item: the A2A example is not JSON: get_item {\"id\":1}"]
    );
    assert_eq!(
        changed(json!([])),
        ["get_item: the A2A skill needs exactly one example"]
    );
}

#[test]
fn an_llms_example_that_drifts_fails() {
    let changed = |from: &str, to: &str| {
        let mut d = docs();
        assert!(d.llms.contains(from), "{from}");
        d.llms = d.llms.replacen(from, to, 1);
        problems(&d)
    };
    let not_a_call = [
        "the llms.txt A2A example is not a call of https://registry.test/a2a with A2A-Version: 1.0",
    ];
    assert_eq!(
        changed("-H 'A2A-Version: 1.0'", "-H 'A2A-Version: 0.3'"),
        not_a_call
    );
    assert_eq!(
        changed("'https://registry.test/a2a'", "'https://registry.test/mcp'"),
        not_a_call
    );
    assert_eq!(
        changed(r#""skill":"list_items""#, r#""skill":"list_tags""#),
        [
            r#"the llms.txt A2A example calls list_tags with {"limit":2,"tag":"tools"}, not list_items with {"limit":2,"tag":"tools"}"#
        ]
    );
    assert_eq!(
        changed(r#""role":"ROLE_USER""#, r#""role":"ROLE_AGENT""#),
        ["the llms.txt A2A example is refused: message.role must be ROLE_USER"]
    );
    assert_eq!(
        changed(r#""method":"SendMessage""#, r#""method":"message/send""#),
        ["the llms.txt A2A example is not a JSON-RPC SendMessage request"]
    );
    assert_eq!(
        changed("Call a tool over A2A", "Call a tool"),
        ["llms.txt has no A2A example that the shell reads"]
    );
}
