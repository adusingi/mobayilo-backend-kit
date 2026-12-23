//! The A2A endpoint in the other views: the card lists it as its one
//! interface and declares the skill-call extension with the MCP input
//! schemas; `llms.txt` names it with one example that runs.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use agent_surface::Paths;
use agent_surface::testkit::check;
use common::{Host, ORIGIN, REGISTRY};
use serde_json::{Value, json};

const SKILL_CALL: &str =
    "https://github.com/adusingi/mobayilo-backend-kit/agent-surface/extensions/skill-call/v1";

#[test]
fn the_default_paths_serve_a2a_at_slash_a2a() {
    assert_eq!(Paths::DEFAULT.a2a, "/a2a");
    assert!(
        Host::anonymous()
            .try_send(&common::a2a::text("hi"))
            .is_some()
    );
}

#[test]
fn the_card_lists_the_endpoint_as_its_one_interface() {
    let card = REGISTRY.agent_card(ORIGIN);
    assert_eq!(
        card["supportedInterfaces"],
        json!([{
            "url": "https://catalog.test/a2a",
            "protocolBinding": "JSONRPC",
            "protocolVersion": "1.0",
        }])
    );
}

#[test]
fn the_skill_call_extension_has_the_mcp_input_schemas() {
    let card = REGISTRY.agent_card(ORIGIN);
    let ext = card["capabilities"]["extensions"].as_array().unwrap();
    assert_eq!(ext.len(), 4);
    let call = ext.iter().find(|e| e["uri"] == SKILL_CALL).unwrap();
    assert_eq!(call["required"], false);
    let schemas = call["params"]["inputSchemas"].as_object().unwrap();
    assert_eq!(schemas.len(), REGISTRY.tools.len());
    for tool in REGISTRY.mcp_tools() {
        let name = tool["name"].as_str().unwrap();
        assert_eq!(schemas[name], tool["inputSchema"], "{name}");
    }
    let description = call["description"].as_str().unwrap();
    assert!(
        description.contains(r#"{"skill": <skill id>, "input": <object>}"#),
        "{description}"
    );
}

#[test]
fn each_skill_example_is_the_data_part_ready_to_send() {
    let card = REGISTRY.agent_card(ORIGIN);
    let get = card["skills"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "get_item")
        .unwrap();
    assert_eq!(
        get["examples"],
        json!([r#"{"skill":"get_item","input":{"id":1}}"#])
    );
    for skill in card["skills"].as_array().unwrap() {
        let data: Value = serde_json::from_str(skill["examples"][0].as_str().unwrap()).unwrap();
        let (_, v, _) = Host::allowed().mcp(&common::a2a::send_parts(json!([{ "data": data }])));
        assert_eq!(
            v["result"]["task"]["status"]["state"], "TASK_STATE_COMPLETED",
            "{skill} {v}"
        );
    }
}

#[test]
fn llms_txt_names_the_endpoint_with_one_example() {
    let text = REGISTRY.llms_txt(ORIGIN);
    assert!(
        text.contains("- [A2A endpoint](https://catalog.test/a2a): JSON-RPC 2.0, A2A 1.0"),
        "{text}"
    );
    let block = text.split_once("Call a tool over A2A").unwrap().1;
    let line = block
        .split_once("```sh\n")
        .unwrap()
        .1
        .split_once("\n```")
        .unwrap()
        .0;
    assert!(
        line.starts_with("curl -s 'https://catalog.test/a2a' -H 'A2A-Version: 1.0'"),
        "{line}"
    );
    assert!(
        line.contains(
            r#""parts":[{"data":{"skill":"list_items","input":{"limit":2,"tag":"tools"}}}]"#
        ),
        "{line}"
    );
    assert_eq!(
        text.matches("```sh\ncurl -s 'https://catalog.test/a2a'")
            .count(),
        1
    );
    check(&REGISTRY).unwrap();
}
