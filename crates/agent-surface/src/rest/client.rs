//! The REST request that carries a tool input: what a client sends, what
//! `llms.txt` shows and what `testkit::check` puts through the router.

use serde_json::{Map, Value};

use crate::binding::{Param, RestInput};
use crate::error::ToolError;
use crate::rest::route::insert;
use crate::text::{cut, path_segment};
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
/// The router reads the same input back from the request. An input for which
/// that is not true is refused, because the call could change another record.
///
/// # Errors
/// 400 `invalid_request` when
/// - a path parameter has no value, or a value that is not one path segment
///   for every HTTP client (empty, `.` or `..`);
/// - `id` and `slug` both have a value: they can name two records;
/// - the router would read a path or query value as another value, for example
///   the slug `42` as the id 42;
/// - a tool without a JSON body does not have a field of the input. With a
///   JSON body the field is sent, and the server decides.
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
        comes_back(param, input)?;
    }
    if let RestInput::Query(params) = tool.rest.input {
        for param in params {
            comes_back(param, input)?;
        }
        let known = |name: &str| {
            let mut all = tool.rest.path_params.iter().chain(params);
            all.any(|p| p.keys().contains(&name))
        };
        let mut names = input
            .as_object()
            .into_iter()
            .flatten()
            .map(|(name, _)| name);
        if let Some(name) = names.find(|name| !known(name)) {
            return Err(ToolError::invalid(format!(
                "{} has no field {:?}",
                tool.name,
                cut(name)
            )));
        }
    }
    Ok(example_request(tool, input))
}

/// Refuses the value of `param` when the router would not read the same field
/// with the same value.
fn comes_back(param: &Param, input: &Value) -> Result<(), ToolError> {
    let given = |key: &&&str| input.get(**key).is_some_and(|v| !v.is_null());
    let mut keys = param.keys().iter().filter(given);
    let Some(key) = keys.next() else {
        return Ok(());
    };
    if let Some(other) = keys.next() {
        return Err(ToolError::invalid(format!(
            "{} can name two records: give {key} or {other}, not both",
            param.name
        )));
    }
    let raw = value_of(param, input).unwrap_or_default();
    let mut back = Map::new();
    insert(&mut back, param, &raw)?;
    if back.get(*key) == input.get(*key) {
        return Ok(());
    }
    let read = Value::Object(back).to_string();
    Err(ToolError::invalid(format!(
        "{} cannot carry this {key}: the server would read {}",
        param.name,
        cut(&read)
    )))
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
