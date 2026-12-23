//! `ListTasks` answers an empty page, because no task is kept, and still
//! checks every filter as the standard asks (A2A 1.0, 3.3.2): a bad filter
//! is an error of the client, not an empty list.
#![allow(clippy::unwrap_used, missing_docs)]

mod common;

use common::Host;
use common::a2a::{code, rpc};
use serde_json::{Value, json};

fn list(params: &Value) -> Value {
    let (status, v, _) = Host::anonymous().mcp(&rpc("ListTasks", params.clone()));
    assert_eq!(status, 200, "{v}");
    v
}

#[test]
fn valid_filters_give_an_empty_page() {
    for params in [
        json!({}),
        json!({ "status": "TASK_STATE_WORKING", "historyLength": 0 }),
        json!({ "status": "TASK_STATE_UNSPECIFIED", "pageToken": "" }),
        json!({ "contextId": "c", "tenant": "", "includeArtifacts": true }),
        json!({ "statusTimestampAfter": "2026-12-23T10:00:00Z", "historyLength": 3.0 }),
        json!({ "status": null, "historyLength": null, "pageToken": null }),
    ] {
        let v = list(&params);
        assert_eq!(v["result"]["tasks"], json!([]), "{params}");
        assert_eq!(v["result"]["pageSize"], 50, "{params}");
    }
}

#[test]
fn a_page_size_of_a_protobuf_client_is_read_as_an_integer() {
    assert_eq!(list(&json!({ "pageSize": 10.0 }))["result"]["pageSize"], 10);
    assert_eq!(list(&json!({ "pageSize": 100 }))["result"]["pageSize"], 100);
}

#[test]
fn a_bad_filter_is_invalid_params_with_its_field() {
    for (params, field) in [
        (json!({ "status": "UNRECOGNIZED" }), "status"),
        (json!({ "status": "completed" }), "status"),
        (json!({ "status": 3 }), "status"),
        (json!({ "historyLength": -5 }), "historyLength"),
        (json!({ "historyLength": 1.5 }), "historyLength"),
        (json!({ "historyLength": "2" }), "historyLength"),
        (json!({ "pageToken": "next" }), "pageToken"),
        (json!({ "pageToken": 5 }), "pageToken"),
        (json!({ "contextId": 5 }), "contextId"),
        (json!({ "tenant": [] }), "tenant"),
        (json!({ "statusTimestampAfter": 5 }), "statusTimestampAfter"),
        (json!({ "includeArtifacts": "yes" }), "includeArtifacts"),
    ] {
        let v = list(&params);
        assert_eq!(code(&v), json!(-32602), "{params}");
        let violation = &v["error"]["data"][0]["fieldViolations"][0];
        assert_eq!(violation["field"], field, "{params}");
    }
}
