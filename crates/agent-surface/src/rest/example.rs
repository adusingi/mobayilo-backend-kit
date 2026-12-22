//! The REST request that carries a tool's example input: the one rule that
//! `llms.txt` shows and that `testkit::check` sends through the router.

use serde_json::Value;

use crate::binding::{Param, RestInput};
use crate::text::path_segment;
use crate::tool::ToolDef;

/// A REST request built from an example input.
pub(crate) struct ExampleRequest {
    /// The path, with every path parameter filled and percent-encoded.
    pub path: String,
    /// The query pairs (a query tool), not encoded.
    pub query: Vec<(&'static str, String)>,
    /// The JSON body (a body tool): the example without the fields that
    /// the path parameters fill.
    pub body: Value,
}

/// The request whose path, query and body the router turns into `example`.
///
/// A path parameter takes the first of its fields ([`Param::keys`]) that
/// the example holds, else its own example value; the body loses every
/// field that a path parameter fills.
pub(crate) fn example_request<B: ?Sized>(tool: &ToolDef<B>, example: &Value) -> ExampleRequest {
    let mut path = tool.rest.path.to_owned();
    let mut body = example.clone();
    for p in tool.rest.path_params {
        let value = value_of(p, example).unwrap_or_else(|| p.example.to_owned());
        path = path.replace(&format!("{{{}}}", p.name), &path_segment(&value));
        if let Some(obj) = body.as_object_mut() {
            for key in p.keys() {
                obj.remove(*key);
            }
        }
    }
    let query = match tool.rest.input {
        RestInput::Query(params) => params
            .iter()
            .filter_map(|p| value_of(p, example).map(|v| (p.name, v)))
            .collect(),
        RestInput::JsonBody => Vec::new(),
    };
    ExampleRequest { path, query, body }
}

/// The value that `example` gives to parameter `p`, as plain text.
fn value_of(p: &Param, example: &Value) -> Option<String> {
    p.keys()
        .iter()
        .find_map(|k| example.get(*k))
        .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
}
