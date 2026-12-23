//! The A2A agent card, A2A 1.0 (`a2a.proto`, JSON field names in
//! lowerCamelCase).
//!
//! Skills are the registry tools. `supportedInterfaces` lists the one A2A
//! endpoint (JSON-RPC, 1.0). The other interfaces are optional card
//! extensions, the hook that A2A gives for this, and so is `skill-call`: how
//! a message names a skill and its input, which A2A 1.0 does not say, with
//! the input schema of each skill. Token skills name the bearer scheme in
//! their `securityRequirements`; public skills need nothing.

use serde_json::{Map, Value, json};

use crate::a2a::{PROTOCOL_BINDING, PROTOCOL_VERSION};
use crate::binding::Access;
use crate::mcp::PROTOCOL_VERSIONS;
use crate::registry::Registry;
use crate::tool::ToolDef;
use crate::views::UTCP_VERSION;

/// Base of the extension URIs that the card declares: stable identifiers,
/// the same on every origin. The README of the crate describes them.
pub const EXTENSION_BASE: &str =
    "https://github.com/adusingi/mobayilo-backend-kit/agent-surface/extensions";

/// The name of the extension that says how a message calls a skill.
pub(crate) const SKILL_CALL: &str = "skill-call";

/// How a message calls a skill: the description of the `skill-call`
/// extension.
const SKILL_CALL_HOW: &str = "Call a skill: send SendMessage with one data part \
    {\"skill\": <skill id>, \"input\": <object>} (mediaType application/json or none); \
    params.inputSchemas holds the input schema of each skill. Text parts are context and \
    are not read. The answer is a finished task: the output of the skill is the data part \
    of its artifact.";

/// The name of the bearer security scheme of token skills.
const SCHEME: &str = "bearer";

pub(super) fn card<B: ?Sized>(registry: &Registry<B>, origin: &str) -> Value {
    let s = &registry.service;
    let paths = &s.paths;
    let skills: Vec<Value> = registry.tools.iter().map(skill).collect();
    let schemas: Map<String, Value> = registry
        .tools
        .iter()
        .map(|t| (t.name.to_owned(), t.input_schema().to_value()))
        .collect();
    let mut card = json!({
        "name": s.title,
        "description": s.instructions,
        "supportedInterfaces": [{
            "url": format!("{origin}{}", paths.a2a),
            "protocolBinding": PROTOCOL_BINDING,
            "protocolVersion": PROTOCOL_VERSION,
        }],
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
                extension(SKILL_CALL, SKILL_CALL_HOW, json!({ "inputSchemas": schemas })),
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
        "examples": [example_part(t)],
        "inputModes": ["application/json"],
        "outputModes": ["application/json"],
    });
    if t.access == Access::Token {
        skill["securityRequirements"] = json!([{ "schemes": { SCHEME: { "list": [] } } }]);
    }
    skill
}

/// The data part that calls `t` with its example input, as JSON text:
/// `{"skill":"get_item","input":{"id":1}}`.
pub(crate) fn example_part<B: ?Sized>(t: &ToolDef<B>) -> String {
    format!(
        r#"{{"skill":{},"input":{}}}"#,
        Value::from(t.name),
        t.example_input()
    )
}

fn extension(name: &str, description: &str, params: Value) -> Value {
    json!({
        "uri": format!("{EXTENSION_BASE}/{name}/v1"),
        "description": description,
        "required": false,
        "params": params,
    })
}
