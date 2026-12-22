//! Drift between the views: every view lists the registry's tools, in the
//! same order, with the same input schema and the same token rule.

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};

use super::schemas::{dangling, resolve};
use crate::binding::{Access, Param, RestInput};
use crate::registry::Registry;

/// The views of one registry, as the crate serves them.
pub(super) struct Documents {
    /// The origin that the views were made for.
    pub origin: String,
    pub openapi: Value,
    pub mcp: Vec<Value>,
    pub utcp: Value,
    pub card: Value,
    pub llms: String,
}

impl Documents {
    pub fn of<B: ?Sized>(registry: &Registry<B>, origin: &str) -> Self {
        Self {
            origin: origin.to_owned(),
            openapi: registry.openapi(origin),
            mcp: registry.mcp_tools(),
            utcp: registry.utcp_manual(origin),
            card: registry.agent_card(origin),
            llms: registry.llms_txt(origin),
        }
    }
}

fn names(items: &Value, key: &str) -> Vec<String> {
    let none = Vec::new();
    let items = items.as_array().unwrap_or(&none);
    items
        .iter()
        .map(|t| t[key].as_str().unwrap_or_default().to_owned())
        .collect()
}

pub(super) fn check<B: ?Sized>(registry: &Registry<B>, d: &Documents, problems: &mut Vec<String>) {
    let want: Vec<String> = registry.tools.iter().map(|t| t.name.to_owned()).collect();
    let mut same = |view: &str, got: Vec<String>| {
        if got != want {
            problems.push(format!("{view} lists {got:?}, the registry {want:?}"));
        }
    };
    same(
        "MCP tools/list",
        names(&Value::Array(d.mcp.clone()), "name"),
    );
    same("the UTCP manual", names(&d.utcp["tools"], "name"));
    same("the A2A card", names(&d.card["skills"], "id"));
    let mut ops = BTreeSet::new();
    for (path, item) in d.openapi["paths"].as_object().into_iter().flatten() {
        for (method, op) in item.as_object().into_iter().flatten() {
            let id = op["operationId"].as_str().unwrap_or_default();
            ops.insert((method.to_ascii_uppercase(), path.clone(), id.to_owned()));
        }
    }
    let routes: BTreeSet<_> = registry
        .tools
        .iter()
        .map(|t| {
            (
                t.rest.method.as_str().to_owned(),
                t.rest.path.to_owned(),
                t.name.to_owned(),
            )
        })
        .collect();
    if ops != routes {
        problems.push(format!("OpenAPI has {ops:?}, the registry {routes:?}"));
    }
    for r in dangling(&d.openapi, &d.openapi) {
        problems.push(format!("OpenAPI has a dangling {r}"));
    }
    for name in &want {
        if !d.llms.contains(&format!("### {name}\n")) {
            problems.push(format!("llms.txt has no section for {name}"));
        }
    }
    if problems.is_empty() {
        for (i, t) in registry.tools.iter().enumerate() {
            tool(registry, d, i, problems);
            super::outputs::check(t, d, i, problems);
        }
    }
}

/// One tool in every view: the same input schema and the same token rule.
fn tool<B: ?Sized>(registry: &Registry<B>, d: &Documents, i: usize, problems: &mut Vec<String>) {
    let t = &registry.tools[i];
    let n = t.name;
    let root = t.input_schema().to_value();
    let input = resolve(&root, &root);
    let mcp = &d.mcp[i];
    if resolve(&mcp["inputSchema"], &mcp["inputSchema"]) != input {
        problems.push(format!("{n}: the MCP input schema differs"));
    }
    let op = &d.openapi["paths"][t.rest.path][t.rest.method.as_str().to_ascii_lowercase()];
    let params = op["parameters"].as_array().cloned().unwrap_or_default();
    let inputs = &d.utcp["tools"][i]["inputs"];
    let empty = Map::new();
    let props = inputs["properties"].as_object().unwrap_or(&empty);
    let required = inputs["required"].as_array().cloned().unwrap_or_default();
    for p in &params {
        let name = p["name"].as_str().unwrap_or_default();
        let arg = props.get(name).unwrap_or(&Value::Null);
        let same = arg["type"] == p["schema"]["type"] && arg["description"] == p["description"];
        if !same || json!(required.contains(&p["name"])) != p["required"] {
            problems.push(format!(
                "{n}: the UTCP argument {name} differs from OpenAPI"
            ));
        }
        let mut declared = t.rest.path_params.iter().chain(query_params(t.rest.input));
        let keys = declared
            .find(|x| x.name == name)
            .map_or(&[][..], Param::keys);
        if !keys.iter().any(|k| input["properties"].get(*k).is_some()) {
            problems.push(format!("{n}: the parameter {name} is not an input field"));
        }
    }
    match t.rest.input {
        RestInput::JsonBody => {
            let body = &op["requestBody"]["content"]["application/json"]["schema"];
            let body = resolve(body, &d.openapi);
            if resolve(props.get("body").unwrap_or(&Value::Null), inputs) != body {
                problems.push(format!("{n}: the UTCP body differs from the OpenAPI body"));
            }
            // The body holds every input field that no path parameter fills.
            let filled: BTreeSet<&str> = t
                .rest
                .path_params
                .iter()
                .flat_map(Param::keys)
                .copied()
                .collect();
            let fields = |schema: &Value| -> BTreeSet<String> {
                schema["properties"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(k, _)| k.clone())
                    .filter(|k| !filled.contains(k.as_str()))
                    .collect()
            };
            let in_body: BTreeSet<&String> = body["properties"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(k, _)| k)
                .collect();
            let want = fields(&input);
            if in_body != want.iter().collect() || props.len() != params.len() + 1 {
                problems.push(format!("{n}: body and path parameters are not the input"));
            }
        }
        RestInput::Query(query) => {
            if props.len() != params.len() {
                problems.push(format!("{n}: UTCP and OpenAPI have other parameters"));
            }
            for field in input["properties"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(k, _)| k)
            {
                let reached = query
                    .iter()
                    .chain(t.rest.path_params)
                    .any(|p| p.keys().contains(&field.as_str()));
                if !reached {
                    problems.push(format!(
                        "{n}: the input field {field} has no REST parameter"
                    ));
                }
            }
        }
    }
    let token = t.access == Access::Token;
    let declared = [
        (
            "UTCP",
            d.utcp["tools"][i]["tool_call_template"]
                .get("auth")
                .is_some(),
        ),
        (
            "the A2A card",
            d.card["skills"][i].get("securityRequirements").is_some(),
        ),
        ("OpenAPI", op.get("security").is_some()),
    ];
    for (view, has) in declared {
        if has != token {
            problems.push(format!("{n}: {view} does not declare the token rule"));
        }
    }
}

/// The query parameters of a query tool; none for a body tool.
fn query_params(input: RestInput) -> &'static [Param] {
    match input {
        RestInput::Query(params) => params,
        RestInput::JsonBody => &[],
    }
}
