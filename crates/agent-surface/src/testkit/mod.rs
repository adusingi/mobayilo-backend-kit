//! A check of any registry, for the product's own tests (feature `testkit`).
//!
//! ```ignore
//! #[test]
//! fn the_registry_has_no_drift() {
//!     agent_surface::testkit::check(&REGISTRY).unwrap();
//! }
//! ```

mod schemas;
mod views;

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use serde_json::Value;

use crate::binding::{ParamKind, RestInput};
use crate::registry::Registry;
use crate::rest::{Route, build_input, route};
use crate::tool::ToolDef;
use views::Documents;

/// Check `registry`; every problem found, in plain words, or `Ok`.
///
/// - Names are unique, 1 to 64 characters of `a-z`, `0-9` and `_`; every
///   method and path pair is unique; every path is under the API prefix.
/// - Every example is a JSON object that parses as the tool input, and the
///   REST router turns it back into the same input.
/// - Every input and output schema is a self-contained object schema.
/// - No drift between the views: OpenAPI, MCP `tools/list`, the UTCP
///   manual, the A2A card and `llms.txt` list the same tools in the same
///   order, with the same input schemas once `$ref`s are resolved, and
///   declare a token on the same tools.
///
/// # Errors
/// The list of problems.
pub fn check<B: ?Sized>(registry: &Registry<B>) -> Result<(), Vec<String>> {
    let mut problems = Vec::new();
    rules(registry, &mut problems);
    for tool in registry.tools {
        example(registry, tool, &mut problems);
        schemas::check_tool(tool, &mut problems);
    }
    let docs = Documents::of(registry, "https://registry.test");
    views::check(registry, &docs, &mut problems);
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems)
    }
}

fn rules<B: ?Sized>(registry: &Registry<B>, problems: &mut Vec<String>) {
    let mut names = BTreeSet::new();
    let mut routes = BTreeSet::new();
    let prefix = format!("{}/", registry.service.paths.api);
    if registry.tools.is_empty() {
        problems.push("the registry has no tool".into());
    }
    for t in registry.tools {
        let well_formed = (1..=64).contains(&t.name.len())
            && t.name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
        if !well_formed {
            problems.push(format!("{}: a name is 1 to 64 of a-z, 0-9 and _", t.name));
        }
        if !names.insert(t.name) {
            problems.push(format!("{}: the name is not unique", t.name));
        }
        if !routes.insert((t.rest.method.as_str(), t.rest.path)) {
            problems.push(format!(
                "{}: {} {} is not unique",
                t.name,
                t.rest.method.as_str(),
                t.rest.path
            ));
        }
        if !t.rest.path.starts_with(&prefix) {
            problems.push(format!("{}: {} is not under {prefix}", t.name, t.rest.path));
        }
        if t.description.trim().is_empty() || t.title.trim().is_empty() {
            problems.push(format!(
                "{}: title and description must not be empty",
                t.name
            ));
        }
        for p in t.rest.path_params {
            if !t.rest.path.contains(&format!("{{{}}}", p.name)) {
                problems.push(format!(
                    "{}: path parameter {} is not in the path",
                    t.name, p.name
                ));
            }
        }
    }
}

/// The example parses as the input, and the router maps it back to itself.
fn example<B: ?Sized>(registry: &Registry<B>, t: &'static ToolDef<B>, problems: &mut Vec<String>) {
    let example = t.example_input();
    if !example.is_object() {
        problems.push(format!("{}: the example is not a JSON object", t.name));
        return;
    }
    if let Err(e) = t.parse(example.clone()) {
        problems.push(format!("{}: the example is not a valid input: {e}", t.name));
    }
    let mut path = t.rest.path.to_owned();
    let mut body = example.clone();
    for p in t.rest.path_params {
        let keys: &[&str] = match p.kind {
            ParamKind::IdOrSlug => &["id", "slug"],
            _ => std::slice::from_ref(&p.name),
        };
        let value = keys
            .iter()
            .find_map(|k| example.get(*k).map(|v| (*k, plain(v))));
        let (key, value) = value.unwrap_or((p.name, p.example.to_owned()));
        let segment =
            percent_encoding::utf8_percent_encode(&value, percent_encoding::NON_ALPHANUMERIC);
        path = path.replace(&format!("{{{}}}", p.name), &segment.to_string());
        if let Some(obj) = body.as_object_mut() {
            obj.remove(key);
        }
    }
    let Route::Tool(found, params) = route(registry.tools, t.rest.method.as_str(), &path) else {
        problems.push(format!(
            "{}: {} {path} reaches no tool",
            t.name,
            t.rest.method.as_str()
        ));
        return;
    };
    if found.name != t.name {
        problems.push(format!("{}: {path} reaches {}", t.name, found.name));
        return;
    }
    let query: Vec<(String, String)> = match t.rest.input {
        RestInput::Query(ps) => ps
            .iter()
            .filter_map(|p| example.get(p.name).map(|v| (p.name.to_owned(), plain(v))))
            .collect(),
        RestInput::JsonBody => Vec::new(),
    };
    match build_input(found, &params, &query, body.to_string().as_bytes()) {
        Ok(input) if input == example => {}
        Ok(input) => problems.push(format!("{}: REST builds {input}, not the example", t.name)),
        Err(e) => problems.push(format!(
            "{}: REST refuses the example: {}",
            t.name, e.message
        )),
    }
}

/// A JSON scalar as plain text (strings without quotes).
fn plain(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_owned)
}
