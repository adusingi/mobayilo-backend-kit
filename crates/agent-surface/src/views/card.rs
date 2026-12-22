//! The A2A agent card, A2A 1.0 (`a2a.proto`, JSON field names in
//! lowerCamelCase).
//!
//! Skills are the registry tools. The service speaks REST, UTCP and MCP,
//! not the A2A message protocol, so `supportedInterfaces` is empty (it may
//! list only real A2A endpoints) and the other interfaces are optional card
//! extensions, the hook that A2A gives for this. Token skills name the
//! bearer scheme in their `securityRequirements`; public skills need nothing.

use serde_json::{Value, json};

use crate::binding::Access;
use crate::mcp::PROTOCOL_VERSIONS;
use crate::registry::Registry;
use crate::tool::ToolDef;
use crate::views::UTCP_VERSION;

/// Base of the extension URIs that the card declares: stable identifiers,
/// the same on every origin. The README of the crate describes them.
pub const EXTENSION_BASE: &str =
    "https://github.com/adusingi/mobayilo-backend-kit/agent-surface/extensions";

/// The name of the bearer security scheme of token skills.
const SCHEME: &str = "bearer";

pub(super) fn card<B: ?Sized>(registry: &Registry<B>, origin: &str) -> Value {
    let s = &registry.service;
    let paths = &s.paths;
    let skills: Vec<Value> = registry.tools.iter().map(skill).collect();
    let mut card = json!({
        "name": s.title,
        "description": s.instructions,
        "supportedInterfaces": [],
        "version": s.version,
        "documentationUrl": format!("{origin}{}", paths.llms),
        "capabilities": {
            "streaming": false,
            "pushNotifications": false,
            "extensions": [
                extension("mcp", "The skills as MCP tools (Streamable HTTP, stateless).", json!({
                    "url": format!("{origin}{}", paths.mcp),
                    "protocolVersions": PROTOCOL_VERSIONS,
                })),
                extension("utcp", "The skills as a UTCP manual of HTTP call templates.", json!({
                    "url": format!("{origin}{}", paths.utcp),
                    "utcpVersion": UTCP_VERSION,
                })),
                extension("openapi", "The skills as a REST API, described by OpenAPI 3.1.", json!({
                    "url": format!("{origin}{}", paths.openapi),
                })),
            ],
        },
        "defaultInputModes": ["application/json"],
        "defaultOutputModes": ["application/json"],
        "skills": skills,
    });
    if let Some(provider) = s.provider {
        card["provider"] = json!({ "organization": provider.title, "url": provider.url });
    }
    if registry.has_token_tools() {
        card["securitySchemes"] = json!({
            SCHEME: { "httpAuthSecurityScheme": { "description": s.token.how, "scheme": "Bearer" } },
        });
    }
    card
}

fn skill<B: ?Sized>(t: &ToolDef<B>) -> Value {
    let mut skill = json!({
        "id": t.name,
        "name": t.title,
        "description": t.description,
        "tags": t.tags,
        "examples": [format!("{} {}", t.name, t.example_input())],
        "inputModes": ["application/json"],
        "outputModes": ["application/json"],
    });
    if t.access == Access::Token {
        skill["securityRequirements"] = json!([{ "schemes": { SCHEME: { "list": [] } } }]);
    }
    skill
}

fn extension(name: &str, description: &str, params: Value) -> Value {
    json!({
        "uri": format!("{EXTENSION_BASE}/{name}/v1"),
        "description": description,
        "required": false,
        "params": params,
    })
}
