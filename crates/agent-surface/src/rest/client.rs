//! The REST request that carries a tool input: what a client sends, what
//! `llms.txt` shows and what `testkit::check` puts through the router.

use serde_json::Value;

use crate::binding::{Param, RestInput};
use crate::error::ToolError;
use crate::text::path_segment;
use crate::tool::ToolDef;

/// The REST request of one tool call, the opposite of
/// [`build_input`](crate::rest::build_input).
#[derive(Debug, Clone, PartialEq)]
pub struct ClientRequest {
    /// The path, with every path parameter filled and percent-encoded.
    pub path: String,
    /// The query pairs (a query tool), not encoded.
    pub query: Vec<(&'static str, String)>,
    /// The JSON body (a body tool): the input without the fields that the
    /// path parameters fill. `None` for a query tool.
    pub body: Option<Value>,
}

impl ClientRequest {
    /// The path and the encoded query, for example `/api/v1/items?limit=5`.
    #[must_use]
    pub fn target(&self) -> String {
        if self.query.is_empty() {
            return self.path.clone();
        }
        let query = form_urlencoded::Serializer::new(String::new())
            .extend_pairs(&self.query)
            .finish();
        format!("{}?{query}", self.path)
    }
}

/// The REST request that calls `tool` with `input`, for a client that calls
/// a tool of its own registry, such as a command line.
///
/// # Errors
/// 400 `invalid_request` when a path parameter has no value, or a value
/// that is not one path segment for every HTTP client (empty, `.` or `..`).
pub fn client_request<B: ?Sized>(
    tool: &ToolDef<B>,
    input: &Value,
) -> Result<ClientRequest, ToolError> {
    for param in tool.rest.path_params {
        let value = value_of(param, input).unwrap_or_default();
        if matches!(value.as_str(), "" | "." | "..") {
            return Err(ToolError::invalid(format!(
                "{} needs a value that is not empty, \".\" or \"..\"",
                param.name
            )));
        }
    }
    Ok(example_request(tool, input))
}

/// The request whose path, query and body the router turns into `example`.
///
/// A path parameter takes the first of its fields ([`Param::keys`]) that
/// the example holds, else its own example value; the body loses every
/// field that a path parameter fills.
pub(crate) fn example_request<B: ?Sized>(tool: &ToolDef<B>, example: &Value) -> ClientRequest {
    let mut path = tool.rest.path.to_owned();
    for p in tool.rest.path_params {
        let value = value_of(p, example).unwrap_or_else(|| p.example.to_owned());
        path = path.replace(&format!("{{{}}}", p.name), &path_segment(&value));
    }
    let (query, body) = match tool.rest.input {
        RestInput::Query(params) => {
            let pairs = params
                .iter()
                .filter_map(|p| value_of(p, example).map(|v| (p.name, v)));
            (pairs.collect(), None)
        }
        RestInput::JsonBody => {
            let mut body = example.clone();
            if let Some(obj) = body.as_object_mut() {
                for key in tool.rest.path_params.iter().flat_map(|p| p.keys()) {
                    obj.remove(*key);
                }
            }
            (Vec::new(), Some(body))
        }
    };
    ClientRequest { path, query, body }
}

/// The value that `example` gives to parameter `p`, as plain text. `null` is
/// no value: a path and a query can only say it as the text "null".
fn value_of(p: &Param, example: &Value) -> Option<String> {
    p.keys()
        .iter()
        .find_map(|k| example.get(*k).filter(|v| !v.is_null()))
        .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
}
