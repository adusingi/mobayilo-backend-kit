//! REST input rules: an `IdOrSlug` path value is the only id or slug of a
//! body tool (review 19b M4), the all-digits rule of `IdOrSlug` (G29) and
//! the body bound of a query tool (G17).
#![allow(clippy::unwrap_used, missing_docs)]

mod common;

use agent_surface::{
    Access, Admission, Context, Effects, Method, Param, ParamKind, Registry, Rest, Tool, ToolDef,
    ToolError,
};
use common::registry::{Catalog, Memory};
use common::{Host, ORIGIN, REGISTRY, block_on, body, json_request};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

type B = dyn Catalog;

/// Input of `edit_note`: the path gives `id` or `slug`.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoteInput {
    /// The numeric id (from the path).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u64>,
    /// The slug (from the path).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slug: Option<String>,
    /// The note.
    pub note: String,
}

/// A body tool with an `IdOrSlug` path parameter; it echoes its input.
pub struct EditNote;
impl Tool<B> for EditNote {
    const NAME: &'static str = "edit_note";
    const TITLE: &'static str = "Edit a note";
    const DESCRIPTION: &'static str = "Edit the note of an item by id or slug.";
    const ACCESS: Access = Access::Public;
    const REST: Rest = Rest::body(Method::Patch, "/api/v1/notes/{id}", &[REF]);
    const EFFECTS: Effects = Effects::WRITE;
    const TAGS: &'static [&'static str] = &["notes"];
    const EXAMPLE: &'static str = r#"{"id":1,"note":"x"}"#;
    type Input = NoteInput;
    type Output = NoteInput;
    async fn call(_: &B, input: NoteInput) -> Result<NoteInput, ToolError> {
        Ok(input)
    }
}

const REF: Param = Param {
    name: "id",
    description: "A numeric id or a slug.",
    required: true,
    kind: ParamKind::IdOrSlug,
    example: "1",
};

static NOTES: [ToolDef<B>; 1] = [ToolDef::of::<EditNote>()];
static NOTE_REGISTRY: Registry<B> = Registry::new(REGISTRY.service, &NOTES);

fn edit(target: &str, input: &serde_json::Value) -> (u16, serde_json::Value) {
    let memory = Memory::new(5);
    let backend: &B = &memory;
    let cx = Context {
        backend,
        admission: &Admission::Anonymous,
        allowed_origins: &[],
    };
    let req = json_request("PATCH", target, input);
    let answer = block_on(NOTE_REGISTRY.handle(&req, &cx)).unwrap();
    (answer.response.status, body(&answer))
}

#[test]
fn an_id_or_slug_in_the_body_of_an_id_or_slug_route_is_refused() {
    agent_surface::testkit::check(&NOTE_REGISTRY).unwrap();
    let (status, v) = edit("/api/v1/notes/hammer", &json!({ "note": "x" }));
    assert_eq!(
        (status, &v["data"]),
        (200, &json!({ "slug": "hammer", "note": "x" }))
    );
    for (target, input) in [
        ("/api/v1/notes/hammer", json!({ "id": 2, "note": "x" })),
        (
            "/api/v1/notes/hammer",
            json!({ "slug": "hammer", "note": "x" }),
        ),
        ("/api/v1/notes/2", json!({ "slug": "saw", "note": "x" })),
        ("/api/v1/notes/2", json!({ "id": 2, "note": "x" })),
    ] {
        let (status, v) = edit(target, &input);
        assert_eq!(status, 400, "{target} {input}");
        assert_eq!(v["error"]["code"], "invalid_request");
        let message = v["error"]["message"].as_str().unwrap();
        assert!(message.contains("comes from the path"), "{message}");
    }
}

#[test]
fn only_all_digits_is_an_id() {
    let host = Host::anonymous();
    for path in [
        "/api/v1/items/%2B1",
        "/api/v1/items/+1",
        "/api/v1/items/%201",
    ] {
        let answer = host.call("GET", path);
        assert_eq!(answer.response.status, 404, "{path} is a slug, not item 1");
        assert_eq!(body(&answer)["error"]["code"], "not_found");
    }
    assert_eq!(host.call("GET", "/api/v1/items/01").response.status, 200);
}

#[test]
fn a_query_tool_refuses_a_body_above_the_bound() {
    let host = Host::anonymous();
    let mut req = agent_surface::Request::new("GET", ORIGIN, "/api/v1/tags");
    req.body = vec![b' '; agent_surface::MAX_BODY_BYTES];
    assert_eq!(host.send(&req).response.status, 200);
    req.body.push(b' ');
    let answer = host.send(&req);
    assert_eq!(answer.response.status, 413);
    assert_eq!(body(&answer)["error"]["code"], "payload_too_large");
}
