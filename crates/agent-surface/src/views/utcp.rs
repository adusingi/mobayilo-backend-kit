//! The UTCP manual, UTCP 1.x as the python-utcp (utcp 1.2, utcp-http 1.1)
//! and typescript-utcp clients read it.
//!
//! Every tool's `tool_call_template` is `http` and points at its REST route
//! on the origin that the manual was fetched from, so a UTCP agent calls the
//! REST API directly:
//!
//! - `{name}` path segments are filled from the argument of the same name
//!   (the clients substitute `{name}` in the URL and URL-encode it).
//! - `GET` and `DELETE` tools: the other arguments are query parameters.
//! - Body tools: the argument `body` (`body_field`) is the JSON body; its
//!   schema is the tool's input without the path parameters.
//! - Every call sends `X-Agent-Surface: utcp`, so that the usage report can
//!   tell UTCP calls from other REST calls.
//! - Token tools declare `api_key` auth in the `Authorization` header with
//!   the value `Bearer ${VARIABLE}`: the client fills in its variable
//!   ([`TokenHelp::variable`](crate::TokenHelp::variable); python-utcp
//!   namespaces it by manual name). Public tools need no variable.
//!
//! `outputs` is the REST success envelope `{ "success": true, "data": … }`.
//! The TypeScript client refuses unknown keys and `null` values, so the
//! manual has only fields that both clients know and leaves out empty ones.

use serde_json::{Map, Value, json};

use super::{body_schema_root, param_schema};
use crate::binding::{Access, Param, ParamKind, RestInput};
use crate::http::SURFACE_HEADER;
use crate::registry::Registry;
use crate::schema::nest_schema;
use crate::tool::ToolDef;

/// The UTCP specification version that the manual follows.
pub const UTCP_VERSION: &str = "1.0.0";
/// The call-template argument that carries a JSON body.
const BODY_FIELD: &str = "body";

pub(super) fn manual<B: ?Sized>(registry: &Registry<B>, origin: &str) -> Value {
    let tools: Vec<Value> = registry
        .tools
        .iter()
        .map(|t| tool(registry, t, origin))
        .collect();
    json!({
        "utcp_version": UTCP_VERSION,
        "manual_version": registry.service.version,
        "tools": tools,
    })
}

fn tool<B: ?Sized>(registry: &Registry<B>, t: &ToolDef<B>, origin: &str) -> Value {
    let mut template = json!({
        "call_template_type": "http",
        "name": registry.service.name,
        "url": format!("{origin}{}", t.rest.path),
        "http_method": t.rest.method.as_str(),
        "headers": { SURFACE_HEADER: "utcp" },
    });
    if t.access == Access::Token {
        template["auth"] = json!({
            "auth_type": "api_key",
            "api_key": format!("Bearer ${{{}}}", registry.service.token.variable),
            "var_name": "Authorization",
            "location": "header",
        });
    }
    let mut properties = Map::new();
    let mut required: Vec<&str> = Vec::new();
    for p in t.rest.path_params {
        properties.insert(p.name.into(), param(p));
        required.push(p.name);
    }
    let inputs = match t.rest.input {
        RestInput::Query(params) => {
            for p in params {
                properties.insert(p.name.into(), param(p));
                if p.required {
                    required.push(p.name);
                }
            }
            object(properties, &required)
        }
        RestInput::JsonBody => {
            template["content_type"] = json!("application/json");
            template["body_field"] = json!(BODY_FIELD);
            required.push(BODY_FIELD);
            nest_schema(&body_schema_root(t), |body| {
                properties.insert(BODY_FIELD.into(), body);
                object(properties, &required)
            })
        }
    };
    let outputs = nest_schema(t.output_schema().as_value(), |data| {
        json!({
            "type": "object",
            "properties": { "success": { "const": true }, "data": data },
            "required": ["success", "data"],
        })
    });
    json!({
        "name": t.name,
        "description": t.description,
        "inputs": inputs,
        "outputs": outputs,
        "tags": t.tags,
        "tool_call_template": template,
    })
}

fn object(properties: Map<String, Value>, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

/// A path or query parameter as an input property (the same type, text and
/// example as in OpenAPI).
fn param(p: &Param) -> Value {
    let mut schema = param_schema(p.kind);
    schema["description"] = json!(p.description);
    let example = match p.kind {
        ParamKind::Integer => p
            .example
            .parse::<u64>()
            .map_or_else(|_| json!(p.example), |n| json!(n)),
        ParamKind::Text | ParamKind::IdOrSlug => json!(p.example),
    };
    schema["examples"] = json!([example]);
    schema
}
