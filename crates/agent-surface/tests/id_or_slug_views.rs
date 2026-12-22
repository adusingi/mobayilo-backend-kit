//! Review 19c L1: the views of a body tool with an `IdOrSlug` path
//! parameter offer neither `id` nor `slug` in the body, and the `llms.txt`
//! request is the one that the router turns back into the example.
#![allow(clippy::unwrap_used, missing_docs)]

mod common;

use agent_surface::{
    Access, Admission, Context, Effects, Method, Param, ParamKind, Registry, Rest, Tool, ToolDef,
    ToolError,
};
use common::registry::{Catalog, Memory};
use common::{ORIGIN, REGISTRY, block_on, body, json_request};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

type B = dyn Catalog;

/// Input of `edit_note`, as in the review: `id` and `slug` are optional.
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

/// Input of `rename`: the `slug` is required.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenameInput {
    /// The slug (from the path).
    pub slug: String,
    /// The new title.
    pub title: String,
}

pub struct EditNote;
impl Tool<B> for EditNote {
    const NAME: &'static str = "edit_note";
    const TITLE: &'static str = "Edit a note";
    const DESCRIPTION: &'static str = "Edit the note of an item by id or slug.";
    const ACCESS: Access = Access::Public;
    const REST: Rest = Rest::body(Method::Patch, "/api/v1/notes/{id}", &[param("id")]);
    const EFFECTS: Effects = Effects::WRITE;
    const TAGS: &'static [&'static str] = &["notes"];
    const EXAMPLE: &'static str = r#"{"slug":"hammer","note":"x"}"#;
    type Input = NoteInput;
    type Output = NoteInput;
    async fn call(_: &B, input: NoteInput) -> Result<NoteInput, ToolError> {
        Ok(input)
    }
}

pub struct Rename;
impl Tool<B> for Rename {
    const NAME: &'static str = "rename";
    const TITLE: &'static str = "Rename an item";
    const DESCRIPTION: &'static str = "Give an item a new title.";
    const ACCESS: Access = Access::Public;
    const REST: Rest = Rest::body(Method::Put, "/api/v1/names/{ref}", &[param("ref")]);
    const EFFECTS: Effects = Effects::WRITE;
    const TAGS: &'static [&'static str] = &["notes"];
    const EXAMPLE: &'static str = r#"{"slug":"saw","title":"Saw"}"#;
    type Input = RenameInput;
    type Output = RenameInput;
    async fn call(_: &B, input: RenameInput) -> Result<RenameInput, ToolError> {
        Ok(input)
    }
}

const fn param(name: &'static str) -> Param {
    Param {
        name,
        description: "A numeric id or a slug.",
        required: true,
        kind: ParamKind::IdOrSlug,
        example: "1",
    }
}

static TOOLS: [ToolDef<B>; 2] = [ToolDef::of::<EditNote>(), ToolDef::of::<Rename>()];
static NOTES: Registry<B> = Registry::new(REGISTRY.service, &TOOLS);

fn send(method: &str, target: &str, input: &Value) -> (u16, Value) {
    let memory = Memory::new(5);
    let backend: &B = &memory;
    let cx = Context {
        backend,
        admission: &Admission::Anonymous,
        allowed_origins: &[],
    };
    let answer = block_on(NOTES.handle(&json_request(method, target, input), &cx)).unwrap();
    (answer.response.status, body(&answer))
}

#[test]
fn llms_txt_shows_the_slug_in_the_path_only() {
    agent_surface::testkit::check(&NOTES).unwrap();
    let llms = NOTES.llms_txt(ORIGIN);
    let line = format!(
        "curl -s -X PATCH '{ORIGIN}/api/v1/notes/hammer' \
         -H 'content-type: application/json' -d '{{\"note\":\"x\"}}'"
    );
    assert!(llms.contains(&line), "{llms}");
    let (status, v) = send("PATCH", "/api/v1/notes/hammer", &json!({ "note": "x" }));
    assert_eq!(
        (status, &v["data"]),
        (200, &json!({"slug":"hammer","note":"x"}))
    );
}

#[test]
fn the_body_schemas_leave_out_id_and_slug() {
    let openapi = NOTES.openapi(ORIGIN);
    let utcp = NOTES.utcp_manual(ORIGIN);
    for (i, (path, method, field)) in [
        ("/api/v1/notes/{id}", "patch", "note"),
        ("/api/v1/names/{ref}", "put", "title"),
    ]
    .into_iter()
    .enumerate()
    {
        let op = &openapi["paths"][path][method];
        let utcp_body = &utcp["tools"][i]["inputs"]["properties"]["body"];
        for schema in [
            &op["requestBody"]["content"]["application/json"]["schema"],
            utcp_body,
        ] {
            let keys: Vec<&String> = schema["properties"].as_object().unwrap().keys().collect();
            assert_eq!(keys, [field], "{schema}");
            assert_eq!(schema["required"], json!([field]), "{schema}");
        }
    }
}
