//! The OpenAPI 3.1 document of the REST routes, generated from the registry.

use schemars::SchemaGenerator;
use schemars::generate::SchemaSettings;
use serde_json::{Map, Value, json};

use super::{body_schema_root, param_schema};
use crate::binding::{Access, RestInput, RestOutput};
use crate::error::ErrorBody;
use crate::registry::Registry;
use crate::schema::schema_settings;
use crate::tool::ToolDef;

/// The name of the bearer security scheme of token tools.
pub(crate) const SCHEME: &str = "bearer";

/// The OpenAPI 3.1 document, with `origin` as the server URL.
pub(super) fn document<B: ?Sized>(registry: &Registry<B>, origin: &str) -> Value {
    let settings = schema_settings(SchemaSettings::draft2020_12()).with(|s| {
        s.definitions_path = "/components/schemas".into();
        s.meta_schema = None;
    });
    let mut generator = SchemaGenerator::new(settings);
    let mut paths = Map::new();
    for tool in registry.tools {
        let method = tool.rest.method.as_str().to_ascii_lowercase();
        let op = operation(tool, &mut generator);
        let entry = paths
            .entry(tool.rest.path.to_owned())
            .or_insert_with(|| json!({}));
        entry[method] = op;
    }
    let error_body = generator.subschema_for::<ErrorBody>();
    let mut schemas = generator.take_definitions(true);
    schemas.insert(
        "ErrorEnvelope".into(),
        json!({
            "type": "object",
            "required": ["success", "error"],
            "properties": { "success": { "const": false }, "error": error_body },
        }),
    );
    let service = &registry.service;
    let mut components = json!({
        "schemas": schemas,
        "responses": { "Error": error_response() },
    });
    if registry.has_token_tools() {
        components["securitySchemes"] = json!({
            SCHEME: { "type": "http", "scheme": "bearer", "description": service.token.how },
        });
    }
    json!({
        "openapi": "3.1.0",
        "info": {
            "title": service.title,
            "version": service.version,
            "description": service.instructions,
        },
        "servers": [{ "url": origin }],
        "paths": paths,
        "components": components,
    })
}

fn operation<B: ?Sized>(tool: &ToolDef<B>, generator: &mut SchemaGenerator) -> Value {
    let output = tool.output_schema_in(generator);
    let success = json!({
        "description": "Success.",
        "content": { "application/json": { "schema": {
            "type": "object",
            "required": ["success", "data"],
            "properties": { "success": { "const": true }, "data": output },
        } } },
    });
    let error = json!({ "$ref": "#/components/responses/Error" });
    let mut responses = json!({ "200": success });
    if tool.rest.output == RestOutput::JsonCreated {
        responses["201"] = responses["200"].clone();
    }
    let mut codes = vec!["400", "404", "429", "500"];
    if tool.access == Access::Token {
        codes.extend(["401", "403"]);
    }
    if !tool.effects.read_only {
        codes.push("409");
    }
    if matches!(tool.rest.input, RestInput::JsonBody) {
        codes.push("413");
    }
    for code in codes {
        responses[code] = error.clone();
    }
    let mut op = json!({
        "operationId": tool.name,
        "summary": tool.title,
        "description": tool.description,
        "tags": [tool.tags.first().copied().unwrap_or("tools")],
        "x-access": tool.access.as_str(),
        "responses": responses,
    });
    if tool.access == Access::Token {
        op["security"] = json!([{ SCHEME: [] }]);
    }
    let mut params: Vec<Value> = tool
        .rest
        .path_params
        .iter()
        .map(|p| {
            json!({ "name": p.name, "in": "path", "required": true, "description": p.description,
                    "schema": param_schema(p.kind), "example": p.example })
        })
        .collect();
    match tool.rest.input {
        RestInput::JsonBody => {
            op["requestBody"] = json!({
                "required": true,
                "content": { "application/json": { "schema": body_schema(tool, generator) } },
            });
        }
        RestInput::Query(query) => params.extend(query.iter().map(|p| {
            json!({ "name": p.name, "in": "query", "required": p.required,
                    "description": p.description, "schema": param_schema(p.kind),
                    "example": p.example })
        })),
    }
    if !params.is_empty() {
        op["parameters"] = Value::Array(params);
    }
    op
}

/// The request body schema. Path parameters come from the path, so they are
/// taken out of the body schema, which is inlined for that. An inlined body
/// must have no `$defs` (its `#/$defs/…` references would point into the
/// OpenAPI document); `testkit::check` refuses one.
fn body_schema<B: ?Sized>(tool: &ToolDef<B>, generator: &mut SchemaGenerator) -> Value {
    if tool.rest.path_params.is_empty() {
        return tool.input_schema_in(generator).to_value();
    }
    body_schema_root(tool)
}

fn error_response() -> Value {
    json!({
        "description": "Failure. error.code is stable: invalid_json, invalid_request (and the \
            codes of the tools), unauthorized, forbidden, not_found, conflict, \
            method_not_allowed, payload_too_large, rate_limited or internal_error.",
        "content": { "application/json": { "schema": { "$ref": "#/components/schemas/ErrorEnvelope" } } },
    })
}
