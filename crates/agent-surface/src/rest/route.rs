//! REST routing over the registry: match a method and path to a tool and
//! build the tool's input JSON from path parameters, query and body.

use percent_encoding::percent_decode_str;
use serde_json::{Map, Value};

use crate::binding::{Method, Param, ParamKind, RestInput};
use crate::error::{ErrorKind, ToolError};
use crate::http::MAX_BODY_BYTES;
use crate::text::cut;
use crate::tool::ToolDef;

/// Where a request goes.
#[derive(Debug)]
pub enum Route<B: ?Sized + 'static> {
    /// A tool, with the decoded values of its path parameters.
    Tool(&'static ToolDef<B>, Vec<(&'static Param, String)>),
    /// The path exists, but not for this method; the allowed methods.
    MethodNotAllowed(Vec<Method>),
    /// No tool has this path.
    NotFound,
}

/// Match `method` (an HTTP method name) and `path` to one of `tools`.
#[must_use]
pub fn route<B: ?Sized>(tools: &'static [ToolDef<B>], method: &str, path: &str) -> Route<B> {
    let mut allowed = Vec::new();
    for tool in tools {
        let Some(params) = match_path(tool.rest.path, tool.rest.path_params, path) else {
            continue;
        };
        if tool.rest.method.as_str() == method {
            return Route::Tool(tool, params);
        }
        allowed.push(tool.rest.method);
    }
    if allowed.is_empty() {
        Route::NotFound
    } else {
        Route::MethodNotAllowed(allowed)
    }
}

/// The values of the `{name}` segments when `path` matches `template`.
fn match_path(
    template: &str,
    params: &'static [Param],
    path: &str,
) -> Option<Vec<(&'static Param, String)>> {
    let want: Vec<&str> = template.split('/').collect();
    let got: Vec<&str> = path.split('/').collect();
    if want.len() != got.len() {
        return None;
    }
    let mut values = Vec::new();
    for (w, g) in want.iter().zip(&got) {
        match w.strip_prefix('{').and_then(|n| n.strip_suffix('}')) {
            Some(name) => {
                if g.is_empty() {
                    return None;
                }
                let param = params.iter().find(|p| p.name == name)?;
                let decoded = percent_decode_str(g).decode_utf8().ok()?.into_owned();
                values.push((param, decoded));
            }
            None if w != g => return None,
            None => {}
        }
    }
    Some(values)
}

/// Puts the text `raw` of `param` in `input`, as the field and the type that
/// the tool gets.
pub(super) fn insert(
    input: &mut Map<String, Value>,
    param: &Param,
    raw: &str,
) -> Result<(), ToolError> {
    let (key, value) = match param.kind {
        ParamKind::Text => (param.name, Value::String(raw.to_owned())),
        ParamKind::Integer => {
            let n: u64 = raw.parse().map_err(|_| {
                ToolError::invalid(format!(
                    "{} must be a whole number, got {:?}",
                    param.name,
                    cut(raw)
                ))
            })?;
            (param.name, Value::from(n))
        }
        ParamKind::IdOrSlug => {
            // The path names the record: an `id` or `slug` from the body
            // could name another one.
            if let Some(key) = param.keys().iter().find(|k| input.contains_key(**k)) {
                return Err(ToolError::invalid(format!(
                    "{key} comes from the path; leave id and slug out of the body"
                )));
            }
            match raw.parse::<u64>() {
                Ok(n) if raw.bytes().all(|b| b.is_ascii_digit()) => ("id", Value::from(n)),
                _ => ("slug", Value::String(raw.to_owned())),
            }
        }
    };
    if input.get(key).is_some_and(|old| old != &value) {
        return Err(ToolError::invalid(format!(
            "{key} in the body does not match the path"
        )));
    }
    input.insert(key.to_owned(), value);
    Ok(())
}

/// Build the tool input JSON of a REST call.
///
/// `query` is the decoded query string; `body` the raw request body (read
/// only for [`RestInput::JsonBody`] tools). Query parameters that the tool
/// does not declare are ignored.
///
/// # Errors
/// 413 `payload_too_large`, 400 `invalid_json` (the body is not a JSON
/// object), 400 `invalid_request` (a parameter has the wrong type or is missing).
pub fn build_input<B: ?Sized>(
    tool: &ToolDef<B>,
    path_params: &[(&'static Param, String)],
    query: &[(String, String)],
    body: &[u8],
) -> Result<Value, ToolError> {
    let mut input = Map::new();
    match tool.rest.input {
        RestInput::JsonBody => {
            if body.len() > MAX_BODY_BYTES {
                return Err(too_large());
            }
            let value: Value = serde_json::from_slice(body).map_err(|e| {
                ToolError::new(
                    ErrorKind::InvalidInput,
                    "invalid_json",
                    format!("Body is not valid JSON: {}", cut(&e.to_string())),
                )
            })?;
            let Value::Object(map) = value else {
                return Err(ToolError::new(
                    ErrorKind::InvalidInput,
                    "invalid_json",
                    "Body must be a JSON object",
                ));
            };
            input = map;
        }
        RestInput::Query(params) => {
            for param in params {
                match query.iter().find(|(k, _)| k == param.name) {
                    Some((_, raw)) => insert(&mut input, param, raw)?,
                    None if param.required => {
                        return Err(ToolError::invalid(format!(
                            "Query parameter {} is required",
                            param.name
                        )));
                    }
                    None => {}
                }
            }
        }
    }
    for (param, raw) in path_params {
        insert(&mut input, param, raw)?;
    }
    Ok(Value::Object(input))
}

/// 413 `payload_too_large`.
pub(crate) fn too_large() -> ToolError {
    ToolError::new(
        ErrorKind::TooLarge,
        "payload_too_large",
        format!("Body is larger than {MAX_BODY_BYTES} bytes"),
    )
}
