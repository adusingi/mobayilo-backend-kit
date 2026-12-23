//! The views of the registry besides REST dispatch: the OpenAPI document,
//! the MCP tool definitions, the UTCP manual, the A2A agent card and
//! `llms.txt`. Each is a pure function of the registry and the origin that
//! it is served on; none describes a tool by hand.

mod card;
mod llms;
mod openapi;
mod utcp;

pub use utcp::UTCP_VERSION;

#[cfg(feature = "testkit")]
pub(crate) use card::{EXTENSION_BASE, SKILL_CALL};
#[cfg(feature = "testkit")]
pub(crate) use llms::A2A_EXAMPLE;

use serde_json::{Value, json};

use crate::binding::{Param, ParamKind};
use crate::registry::Registry;
use crate::tool::ToolDef;

/// One tool as an MCP `Tool` (`tools/list`): input and output schemas
/// (JSON Schema 2020-12, self-contained) and the behaviour hints.
#[must_use]
pub fn mcp_tool<B: ?Sized>(t: &ToolDef<B>) -> Value {
    json!({
        "name": t.name,
        "title": t.title,
        "description": t.description,
        "inputSchema": t.input_schema(),
        "outputSchema": t.output_schema(),
        "annotations": {
            "title": t.title,
            "readOnlyHint": t.effects.read_only,
            "destructiveHint": t.effects.destructive,
            "idempotentHint": t.effects.idempotent,
            "openWorldHint": t.effects.open_world,
        },
    })
}

impl<B: ?Sized> Registry<B> {
    /// The MCP `tools/list` entries, in registry order.
    #[must_use]
    pub fn mcp_tools(&self) -> Vec<Value> {
        self.tools.iter().map(mcp_tool).collect()
    }

    /// The OpenAPI 3.1 document, with `origin` as the server URL.
    #[must_use]
    pub fn openapi(&self, origin: &str) -> Value {
        openapi::document(self, origin)
    }

    /// The UTCP 1.0 manual, with tool URLs on `origin`.
    #[must_use]
    pub fn utcp_manual(&self, origin: &str) -> Value {
        utcp::manual(self, origin)
    }

    /// The A2A 1.0 agent card, with links on `origin`.
    #[must_use]
    pub fn agent_card(&self, origin: &str) -> Value {
        card::card(self, origin)
    }

    /// The `llms.txt` guide, with URLs on `origin`.
    #[must_use]
    pub fn llms_txt(&self, origin: &str) -> String {
        llms::guide(self, origin)
    }
}

/// The schema of a path or query parameter.
pub(crate) fn param_schema(kind: ParamKind) -> Value {
    match kind {
        ParamKind::Text | ParamKind::IdOrSlug => json!({ "type": "string" }),
        ParamKind::Integer => json!({ "type": "integer", "minimum": 0 }),
    }
}

/// The tool's input schema without the fields that its path parameters
/// fill ([`Param::keys`](crate::Param)): a self-contained root schema
/// (`$defs` inside, no `$schema`). The REST request body.
pub(crate) fn body_schema_root<B: ?Sized>(tool: &ToolDef<B>) -> Value {
    let mut schema = tool.input_schema().to_value();
    if let Some(obj) = schema.as_object_mut() {
        obj.remove("$schema");
        for key in tool.rest.path_params.iter().flat_map(Param::keys) {
            if let Some(props) = obj.get_mut("properties").and_then(Value::as_object_mut) {
                props.remove(*key);
            }
            if let Some(required) = obj.get_mut("required").and_then(Value::as_array_mut) {
                required.retain(|r| r != key);
            }
        }
    }
    schema
}
