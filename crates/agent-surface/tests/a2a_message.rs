//! The rules of an A2A message: exactly one data part with `skill` and
//! `input` and no other key, the media types, the required fields, and the
//! fields that ask for something that the server does not keep (a task, a
//! push notification).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use agent_surface::Request;
use common::Host;
use common::a2a::{code, message, rpc, save_input, send_parts, skill_part};
use serde_json::{Value, json};

/// The JSON-RPC error code and message of `req` for an allowed caller, and
/// a check that `save_item` did not run.
fn refused(req: &Request) -> (Value, String) {
    let host = Host::allowed();
    let (status, v, _) = host.mcp(req);
    assert_eq!(status, 200, "{v}");
    assert!(
        !host.backend.items.borrow().iter().any(|i| i.id == 7),
        "save_item ran: {v}"
    );
    let msg = v["error"]["message"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    (code(&v), msg)
}

fn save_part() -> Value {
    skill_part("save_item", save_input())
}

#[test]
fn another_key_in_the_data_part_is_refused() {
    let part = json!({ "data": { "skill": "save_item", "input": save_input(), "id": 7 } });
    let (code, msg) = refused(&send_parts(json!([part])));
    assert_eq!(code, json!(-32602));
    assert!(msg.contains("id"), "{msg}");
    // An argument in the wrong place, not a call without it.
    let part = json!({ "data": { "skill": "get_item", "id": 1 } });
    assert_eq!(refused(&send_parts(json!([part]))).0, json!(-32602));
}

#[test]
fn the_data_part_holds_a_skill_text_and_an_input_object() {
    for data in [
        json!("save_item"),
        json!({ "input": save_input() }),
        json!({ "skill": 5, "input": save_input() }),
        json!({ "skill": "save_item", "input": "x" }),
        json!({ "skill": "save_item", "input": [1] }),
        // A sequence that serde would read as the fields of the struct.
        json!({ "skill": "save_item", "input": [7, "plane", "Plane", []] }),
    ] {
        let (code, _) = refused(&send_parts(json!([{ "data": data }])));
        assert_eq!(code, json!(-32602), "{data}");
    }
    // An absent input is `{}`.
    let (_, v, _) =
        Host::anonymous().mcp(&send_parts(json!([{ "data": { "skill": "list_tags" } }])));
    assert_eq!(
        v["result"]["task"]["status"]["state"],
        "TASK_STATE_COMPLETED"
    );
}

#[test]
fn a_text_part_holds_a_text() {
    for text in [json!(5), json!({ "skill": "save_item" }), json!(["hi"])] {
        let parts = json!([{ "text": text }, save_part()]);
        assert_eq!(refused(&send_parts(parts)).0, json!(-32602), "{text}");
        let (code, _) = refused(&send_parts(json!([{ "text": text }])));
        assert_eq!(code, json!(-32602), "{text}");
    }
}

#[test]
fn two_data_parts_are_invalid_params() {
    let parts = json!([save_part(), skill_part("list_tags", json!({}))]);
    let (code, msg) = refused(&send_parts(parts));
    assert_eq!(code, json!(-32602));
    assert!(msg.contains("one data part"), "{msg}");
}

#[test]
fn raw_and_url_parts_and_other_media_types_are_content_type_errors() {
    for extra in [
        json!({ "raw": "aGVsbG8=", "mediaType": "text/plain" }),
        json!({ "url": "https://example.com/a.pdf" }),
        json!({ "text": "hi", "mediaType": "text/markdown" }),
    ] {
        let (code, _) = refused(&send_parts(json!([save_part(), extra])));
        assert_eq!(code, json!(-32005), "{extra}");
    }
    for media in [
        "application/xml",
        "application/vnd.example.save.v1+json",
        "text/plain",
    ] {
        let mut part = save_part();
        part["mediaType"] = json!(media);
        assert_eq!(
            refused(&send_parts(json!([part]))).0,
            json!(-32005),
            "{media}"
        );
    }
    let mut part = save_part();
    part["mediaType"] = json!("application/json");
    let (_, v, _) = Host::allowed().mcp(&send_parts(json!([part])));
    assert_eq!(
        v["result"]["task"]["status"]["state"], "TASK_STATE_COMPLETED",
        "{v}"
    );
    let (_, v, _) = Host::allowed().mcp(&send_parts(json!([{ "raw": "aGk=" }])));
    assert_eq!(code(&v), json!(-32005), "a raw part alone too");
}

#[test]
fn a_part_with_no_content_or_two_contents_is_invalid() {
    for part in [json!({}), json!({ "text": "a", "data": {} }), json!("text")] {
        let (code, _) = refused(&send_parts(json!([save_part(), part])));
        assert_eq!(code, json!(-32602), "{part}");
    }
}

#[test]
fn message_id_role_and_parts_are_required() {
    let mut cases = Vec::new();
    for key in ["messageId", "role", "parts"] {
        let mut msg = message(json!([save_part()]));
        msg.as_object_mut().unwrap().remove(key);
        cases.push(msg);
    }
    let mut msg = message(json!([save_part()]));
    msg["role"] = json!("ROLE_AGENT");
    cases.push(msg);
    let mut msg = message(json!([save_part()]));
    msg["messageId"] = json!("");
    cases.push(msg);
    cases.push(message(json!([])));
    cases.push(json!("hello"));
    for msg in cases {
        let (code, _) = refused(&rpc("SendMessage", json!({ "message": msg })));
        assert_eq!(code, json!(-32602), "{msg}");
    }
    let (code, _) = refused(&rpc("SendMessage", json!({})));
    assert_eq!(code, json!(-32602), "no message");
}

#[test]
fn unknown_fields_of_the_message_and_the_request_are_ignored() {
    let mut msg = message(json!([save_part()]));
    msg["metadata"] = json!({ "a": 1 });
    msg["extensions"] = json!(["https://example.com/ext/v1"]);
    msg["somethingNew"] = json!(true);
    let params = json!({ "message": msg, "metadata": { "b": 2 }, "later": 1,
                         "configuration": { "returnImmediately": true, "historyLength": 0 } });
    let (_, v, _) = Host::allowed().mcp(&rpc("SendMessage", params));
    assert_eq!(
        v["result"]["task"]["status"]["state"], "TASK_STATE_COMPLETED",
        "{v}"
    );
}

#[test]
fn a_task_id_is_task_not_found() {
    let mut msg = message(json!([save_part()]));
    msg["taskId"] = json!("an-old-task");
    let (code, msg) = refused(&rpc("SendMessage", json!({ "message": msg })));
    assert_eq!(code, json!(-32001));
    assert!(!msg.contains("an-old-task"), "no input in errors: {msg}");
    // An empty text is no task (proto3: the default value is unset).
    let mut msg = message(json!([skill_part("list_tags", json!({}))]));
    msg["taskId"] = json!("");
    let (_, v, _) = Host::allowed().mcp(&rpc("SendMessage", json!({ "message": msg })));
    assert_eq!(
        v["result"]["task"]["status"]["state"],
        "TASK_STATE_COMPLETED"
    );
}

#[test]
fn a_push_notification_configuration_is_not_supported() {
    let params = json!({
        "message": message(json!([save_part()])),
        "configuration": { "taskPushNotificationConfig": { "url": "https://hook.example" } },
    });
    let (code, _) = refused(&rpc("SendMessage", params));
    assert_eq!(code, json!(-32003));
}

#[test]
fn a2a_errors_carry_an_error_info() {
    let mut msg = message(json!([save_part()]));
    msg["taskId"] = json!("t");
    let (_, v, _) = Host::allowed().mcp(&rpc("SendMessage", json!({ "message": msg })));
    assert_eq!(
        v["error"]["data"],
        json!([{
            "@type": "type.googleapis.com/google.rpc.ErrorInfo",
            "reason": "TASK_NOT_FOUND",
            "domain": "a2a-protocol.org",
        }])
    );
}

/// A protobuf client sends the data part as a `google.protobuf.Value`, so
/// every number is a double (`2.0`). An exact integer (below 2^53) is read
/// as an integer, in nested values too; any other number stays as it is.
#[test]
fn integral_doubles_of_a_protobuf_client_are_integers() {
    let host = Host::allowed();
    let state = |req: &Request| host.mcp(req).1["result"]["task"]["status"]["state"].clone();
    assert_eq!(
        state(&common::a2a::call("get_item", json!({ "id": 2.0 }))),
        "TASK_STATE_COMPLETED"
    );
    let save = json!({ "id": 7.0, "slug": "plane", "title": "Plane", "tags": [] });
    let (_, v, _) = host.mcp(&common::a2a::call("save_item", save));
    let item = &v["result"]["task"]["artifacts"][0]["parts"][0]["data"]["item"];
    assert_eq!(item["id"], json!(7), "{v}");
    for id in [json!(2.5), json!(9_007_199_254_740_992.0_f64), json!(-1.0)] {
        let (_, v, _) = host.mcp(&common::a2a::call("get_item", json!({ "id": id })));
        assert_eq!(code(&v), json!(-32602), "{id}");
    }
    // REST and MCP read their JSON as it is.
    let (_, v, _) = host.mcp(&common::call("get_item", json!({ "id": 2.0 })));
    assert_eq!(v["result"]["isError"], true);
}
