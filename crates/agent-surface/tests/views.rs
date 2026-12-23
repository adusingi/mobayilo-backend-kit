//! The shape of the documents: the UTCP manual, the A2A card, OpenAPI and
//! `llms.txt`, and how they are served.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use agent_surface::Admission;
use common::{Host, ORIGIN, REGISTRY, body};
use serde_json::{Value, json};

fn named<'a>(items: &'a Value, key: &str, name: &str) -> &'a Value {
    items
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t[key] == name)
        .unwrap()
}

#[test]
fn utcp_manual_shape() {
    let m = REGISTRY.utcp_manual(ORIGIN);
    assert_eq!(m["utcp_version"], "1.0.0");
    assert_eq!(m["manual_version"], "1.0.0");
    assert_eq!(
        m.as_object().map(serde_json::Map::len),
        Some(3),
        "strict top level"
    );

    let search = named(&m["tools"], "name", "search_items");
    let tpl = &search["tool_call_template"];
    assert_eq!(tpl["call_template_type"], "http");
    assert_eq!(tpl["name"], "catalog");
    assert_eq!(tpl["url"], "https://catalog.test/api/v1/search");
    assert_eq!(tpl["http_method"], "GET");
    assert_eq!(tpl["headers"]["X-Agent-Surface"], "utcp");
    assert!(tpl.get("auth").is_none() && tpl.get("body_field").is_none());
    assert_eq!(search["inputs"]["required"], json!(["q"]));
    assert_eq!(search["outputs"]["properties"]["success"]["const"], true);
    let list = named(&m["tools"], "name", "list_items");
    assert_eq!(list["inputs"]["properties"]["limit"]["type"], "integer");
    assert_eq!(
        list["inputs"]["properties"]["limit"]["examples"],
        json!([2])
    );

    let save = named(&m["tools"], "name", "save_item");
    let tpl = &save["tool_call_template"];
    assert_eq!(
        (&tpl["http_method"], &tpl["body_field"]),
        (&json!("POST"), &json!("body"))
    );
    assert_eq!(tpl["auth"]["auth_type"], "api_key");
    assert_eq!(tpl["auth"]["var_name"], "Authorization");
    assert_eq!(tpl["auth"]["api_key"], "Bearer ${CATALOG_TOKEN}");
    assert_eq!(save["inputs"]["required"], json!(["body"]));

    let rename = named(&m["tools"], "name", "rename_item");
    let tpl = &rename["tool_call_template"];
    assert_eq!(tpl["url"], "https://catalog.test/api/v1/items/{id}");
    assert_eq!(rename["inputs"]["required"], json!(["id", "body"]));
    assert!(
        rename["inputs"]["properties"]["body"]["properties"]
            .get("id")
            .is_none()
    );
    // Output references point into the outer root.
    let get = named(&m["tools"], "name", "get_item");
    assert!(get["outputs"]["properties"]["data"].is_object());

    // No nulls (the TypeScript client refuses them); `$` only in the auth
    // variable of token tools and in schema keywords.
    let text = m.to_string();
    assert!(!text.contains("null"), "{text}");
}

#[test]
fn agent_card_shape() {
    let card = REGISTRY.agent_card(ORIGIN);
    assert_eq!(card["name"], "Catalog");
    assert_eq!(
        card["supportedInterfaces"][0]["url"],
        "https://catalog.test/a2a"
    );
    assert_eq!(card["documentationUrl"], "https://catalog.test/llms.txt");
    assert_eq!(
        card["provider"],
        json!({ "organization": "Example", "url": "https://example.com" })
    );
    let ext = card["capabilities"]["extensions"].as_array().unwrap();
    assert_eq!(ext.len(), 4);
    assert_eq!(ext[0]["params"]["url"], "https://catalog.test/mcp");
    assert_eq!(ext[0]["params"]["protocolVersions"][0], "2026-07-28");
    assert_eq!(ext[1]["params"]["url"], "https://catalog.test/utcp");
    assert!(ext.iter().all(|e| e["required"] == false));
    assert_eq!(
        card["securitySchemes"]["bearer"]["httpAuthSecurityScheme"]["scheme"],
        "Bearer"
    );
    let save = named(&card["skills"], "id", "save_item");
    assert_eq!(
        save["securityRequirements"],
        json!([{ "schemes": { "bearer": { "list": [] } } }])
    );
    let get = named(&card["skills"], "id", "get_item");
    assert!(get.get("securityRequirements").is_none());
    assert_eq!(
        get["examples"],
        json!([r#"{"skill":"get_item","input":{"id":1}}"#])
    );
}

#[test]
fn openapi_shape() {
    let doc = REGISTRY.openapi(ORIGIN);
    assert_eq!(doc["openapi"], "3.1.0");
    assert_eq!(doc["servers"][0]["url"], ORIGIN);
    let get = &doc["paths"]["/api/v1/items/{id}"]["get"];
    assert_eq!(get["operationId"], "get_item");
    assert_eq!(get["parameters"][0]["in"], "path");
    assert!(get.get("security").is_none());
    assert!(get["responses"].get("401").is_none());
    let save = &doc["paths"]["/api/v1/items"]["post"];
    assert_eq!(save["security"], json!([{ "bearer": [] }]));
    assert!(save["responses"].get("201").is_some());
    assert!(save["responses"].get("413").is_some());
    let rename = &doc["paths"]["/api/v1/items/{id}"]["patch"];
    let schema = &rename["requestBody"]["content"]["application/json"]["schema"];
    assert!(
        schema["properties"].get("id").is_none(),
        "the path parameter is not in the body"
    );
    assert_eq!(
        doc["components"]["securitySchemes"]["bearer"]["scheme"],
        "bearer"
    );
    assert!(doc["components"]["schemas"].get("ErrorEnvelope").is_some());
}

#[test]
fn llms_txt_shape() {
    let text = REGISTRY.llms_txt(ORIGIN);
    assert!(text.starts_with("# Catalog\n\n> A catalog of items for agents.\n"));
    assert!(text.contains("claude mcp add --transport http 'catalog' 'https://catalog.test/mcp'"));
    assert!(text.contains("curl -s 'https://catalog.test/api/v1/items?limit=2&tag=tools'"));
    assert!(text.contains("curl -s -X PATCH 'https://catalog.test/api/v1/items/1' -H \"Authorization: Bearer ${CATALOG_TOKEN}\""));
    assert!(text.contains("## Tokens\n\nSome tools need a token: Make one at /tokens."));
    assert!(text.contains("- [Guide](https://example.com/guide)"));
}

#[test]
fn documents_are_served_on_the_request_origin() {
    let host = Host::anonymous();
    for (path, kind, want) in [
        (
            "/utcp",
            "application/json",
            Some(REGISTRY.utcp_manual(ORIGIN)),
        ),
        (
            "/.well-known/agent-card.json",
            "application/json",
            Some(REGISTRY.agent_card(ORIGIN)),
        ),
        (
            "/api/v1/openapi.json",
            "application/json",
            Some(REGISTRY.openapi(ORIGIN)),
        ),
        ("/llms.txt", "text/plain; charset=utf-8", None),
    ] {
        let answer = host.call("GET", path);
        let res = &answer.response;
        assert_eq!(res.status, 200, "{path}");
        assert_eq!(res.header_value("content-type"), Some(kind));
        assert_eq!(res.header_value("access-control-allow-origin"), Some("*"));
        assert_eq!(
            res.header_value("cache-control"),
            Some("public, max-age=3600")
        );
        if let Some(want) = want {
            assert_eq!(body(&answer), want, "{path}");
        }
        assert!(answer.report.is_none());
        let head = host.call("HEAD", path).response;
        assert_eq!((head.status, head.body.is_empty()), (200, true));
        assert_eq!(host.call("OPTIONS", path).response.status, 204);
        assert_eq!(host.call("POST", path).response.status, 405);
    }
    let text = String::from_utf8(host.call("GET", "/llms.txt").response.body).unwrap();
    assert_eq!(text, REGISTRY.llms_txt(ORIGIN));
    let limited = Host::refused(Admission::RateLimited {
        retry_after_secs: 9,
    });
    assert_eq!(limited.call("GET", "/utcp").response.status, 429);
    let bad_token = Host::refused(Admission::Unauthorized {
        challenge: "Bearer".into(),
    });
    assert_eq!(
        bad_token.call("GET", "/utcp").response.status,
        200,
        "documents need no credential"
    );
}
