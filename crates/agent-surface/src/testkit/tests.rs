//! Mutation tests of the checker: each view, with one tool left out or one
//! rule broken, is reported.
#![allow(clippy::unwrap_used)]

// The in-memory backend of the registry is for the integration tests.
#[allow(dead_code)]
#[path = "../../tests/common/registry.rs"]
mod registry;
#[path = "../../tests/common/types.rs"]
mod types;

use serde_json::json;

use super::views::{self, Documents};
use super::{check, rules};
use crate::{Registry, ToolDef};
use registry::{Catalog, GetItem, ListItems, REGISTRY, SaveItem};

/// The backend; `dyn Catalog + 'static`, as in the registry.
type B = dyn Catalog;

fn problems(docs: &Documents) -> Vec<String> {
    let mut out = Vec::new();
    views::check(&REGISTRY, docs, &mut out);
    out
}

fn docs() -> Documents {
    Documents::of(&REGISTRY, "https://registry.test")
}

#[test]
fn the_unchanged_views_pass() {
    assert_eq!(problems(&docs()), Vec::<String>::new());
    assert_eq!(check(&REGISTRY), Ok(()));
}

#[test]
fn a_view_that_leaves_out_a_tool_fails() {
    let mut d = docs();
    d.mcp.pop();
    assert!(
        problems(&d)[0].starts_with("MCP tools/list lists"),
        "{:?}",
        problems(&d)
    );

    let mut d = docs();
    d.utcp["tools"].as_array_mut().unwrap().remove(2);
    assert!(problems(&d)[0].starts_with("the UTCP manual lists"));

    let mut d = docs();
    d.card["skills"].as_array_mut().unwrap().remove(0);
    assert!(problems(&d)[0].starts_with("the A2A card lists"));

    let mut d = docs();
    d.openapi["paths"]
        .as_object_mut()
        .unwrap()
        .remove("/api/v1/tags");
    assert!(problems(&d)[0].starts_with("OpenAPI has"));

    let mut d = docs();
    d.llms = d.llms.replace("### list_tags\n", "");
    assert_eq!(problems(&d), ["llms.txt has no section for list_tags"]);
}

#[test]
fn a_view_with_another_schema_or_token_rule_fails() {
    let mut d = docs();
    d.mcp[0]["inputSchema"]["properties"]["limit"] = json!({ "type": "string" });
    assert_eq!(problems(&d), ["list_items: the MCP input schema differs"]);

    let mut d = docs();
    let props = &mut d.utcp["tools"][0]["inputs"]["properties"];
    props["limit"]["description"] = json!("Something else.");
    assert_eq!(
        problems(&d),
        ["list_items: the UTCP argument limit differs from OpenAPI"]
    );

    let mut d = docs();
    let save = &mut d.utcp["tools"][4]["tool_call_template"];
    save.as_object_mut().unwrap().remove("auth");
    assert_eq!(
        problems(&d),
        ["save_item: UTCP does not declare the token rule"]
    );

    let mut d = docs();
    d.card["skills"][0]["securityRequirements"] = json!([]);
    assert_eq!(
        problems(&d),
        ["list_items: the A2A card does not declare the token rule"]
    );

    let mut d = docs();
    d.openapi["paths"]["/api/v1/items"]["get"]["parameters"][0]["schema"] =
        json!({ "$ref": "#/nope" });
    let found = problems(&d);
    assert!(
        found.contains(&"OpenAPI has a dangling #/nope".to_owned()),
        "{found:?}"
    );
}

static TWICE: [ToolDef<B>; 2] = [ToolDef::of::<GetItem>(), ToolDef::of::<GetItem>()];

#[test]
fn duplicate_names_and_routes_fail() {
    let twice = Registry::new(REGISTRY.service, &TWICE);
    let mut found = Vec::new();
    rules(&twice, &mut found);
    assert_eq!(
        found,
        [
            "get_item: the name is not unique",
            "get_item: GET /api/v1/items/{id} is not unique"
        ]
    );
}

/// `list_items` with an example that is not a valid input.
struct BadExample;

impl crate::Tool<B> for BadExample {
    const NAME: &'static str = "bad_example";
    const TITLE: &'static str = "Bad example";
    const DESCRIPTION: &'static str = "A tool whose example does not parse.";
    const ACCESS: crate::Access = crate::Access::Public;
    const REST: crate::Rest = crate::Rest::get("/api/v1/bad", &[], &[]);
    const EFFECTS: crate::Effects = crate::Effects::READ;
    const TAGS: &'static [&'static str] = &["test"];
    const EXAMPLE: &'static str = r#"{"limit":"many"}"#;
    type Input = <ListItems as crate::Tool<B>>::Input;
    type Output = <ListItems as crate::Tool<B>>::Output;

    async fn call(backend: &B, input: Self::Input) -> Result<Self::Output, crate::ToolError> {
        ListItems::call(backend, input).await
    }
}

static BAD: [ToolDef<B>; 2] = [ToolDef::of::<BadExample>(), ToolDef::of::<SaveItem>()];

#[test]
fn an_invalid_example_fails() {
    let bad = Registry::new(REGISTRY.service, &BAD);
    let found = check(&bad).unwrap_err();
    assert!(
        found[0].starts_with("bad_example: the example is not a valid input"),
        "{found:?}"
    );
    assert_eq!(found.len(), 2, "{found:?}");
}

/// Review 19b L8: the output schema of every view and the UTCP call
/// template are compared with the registry.
#[test]
fn a_view_with_another_output_schema_fails() {
    let mut d = docs();
    let ok = &mut d.openapi["paths"]["/api/v1/items"]["get"]["responses"]["200"];
    ok["content"]["application/json"]["schema"]["properties"]["data"] = json!({ "type": "string" });
    assert_eq!(
        problems(&d),
        ["list_items: the OpenAPI output schema differs"]
    );

    let mut d = docs();
    let created = &mut d.openapi["paths"]["/api/v1/items"]["post"]["responses"]["201"];
    created["content"]["application/json"]["schema"]["properties"]["data"] =
        json!({ "type": "object" });
    assert_eq!(
        problems(&d),
        ["save_item: the OpenAPI output schema differs"]
    );

    let mut d = docs();
    d.mcp[2]["outputSchema"] = json!({ "type": "object" });
    assert_eq!(problems(&d), ["get_item: the MCP output schema differs"]);

    let mut d = docs();
    d.utcp["tools"][3]["outputs"]["properties"]["data"] = json!({ "type": "object" });
    assert_eq!(problems(&d), ["list_tags: the UTCP output schema differs"]);
}

#[test]
fn a_utcp_template_off_the_rest_binding_fails() {
    let mut d = docs();
    d.utcp["tools"][5]["tool_call_template"]["http_method"] = json!("POST");
    assert_eq!(
        problems(&d),
        [
            "rename_item: the UTCP call is POST https://registry.test/api/v1/items/{id}, not PATCH https://registry.test/api/v1/items/{id}"
        ]
    );

    let mut d = docs();
    d.utcp["tools"][0]["tool_call_template"]["url"] = json!("https://registry.test/api/v1/item");
    assert_eq!(
        problems(&d),
        [
            "list_items: the UTCP call is GET https://registry.test/api/v1/item, not GET https://registry.test/api/v1/items"
        ]
    );
}
