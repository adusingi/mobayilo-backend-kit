//! A check of any registry, for the product's own tests (feature `testkit`).
//!
//! ```ignore
//! #[test]
//! fn the_registry_has_no_drift() {
//!     agent_surface::testkit::check(&REGISTRY).unwrap();
//! }
//! ```

mod a2a;
mod llms;
mod outputs;
mod paths;
mod schemas;
mod views;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_a2a;
#[cfg(test)]
mod tests_paths;

use std::collections::BTreeSet;

use crate::registry::Registry;
use crate::tool::ToolDef;
use views::Documents;

/// Check `registry`; every problem found, in plain words, or `Ok`.
///
/// - Names are unique, 1 to 64 characters of `a-z`, `0-9` and `_`; every
///   method and path pair is unique; every path is under the API prefix.
/// - Every path of [`Paths`](crate::Paths) is different, and no endpoint or
///   document has the path of a tool route (it would hide the tool).
/// - When a tool needs a token, [`TokenHelp::variable`](crate::TokenHelp)
///   is a shell variable name.
/// - Every example is a JSON object that parses as the tool input, and the
///   REST router turns the `curl` line of `llms.txt` back into the same
///   input.
/// - Every input and output schema is a self-contained object schema.
/// - No drift between the views: OpenAPI, MCP `tools/list`, the UTCP
///   manual, the A2A card and `llms.txt` list the same tools in the same
///   order, with the same input schemas once `$ref`s are resolved, and
///   declare a token on the same tools.
/// - The A2A view: the card lists the A2A endpoint as its one interface;
///   its `skill-call` extension holds the MCP input schema of every tool;
///   the example of every skill, and the A2A example of `llms.txt`, are
///   read by the code of the endpoint as a call of the tool with its
///   example input.
///
/// # Errors
/// The list of problems.
pub fn check<B: ?Sized>(registry: &Registry<B>) -> Result<(), Vec<String>> {
    let mut problems = Vec::new();
    rules(registry, &mut problems);
    paths::check(registry, &mut problems);
    let docs = Documents::of(registry, "https://registry.test");
    for tool in registry.tools {
        if example(tool, &mut problems) {
            llms::check(registry, tool, &docs, &mut problems);
        }
        schemas::check_tool(tool, &mut problems);
    }
    views::check(registry, &docs, &mut problems);
    a2a::check(registry, &docs, &mut problems);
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
    let variable = registry.service.token.variable;
    if registry.has_token_tools() && !is_shell_name(variable) {
        problems.push(format!(
            "the token variable {variable:?} is not a shell variable name \
             (a-z, A-Z, 0-9 and _, not a digit first)"
        ));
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

/// The example parses as the input; false when it is not a JSON object.
fn example<B: ?Sized>(t: &ToolDef<B>, problems: &mut Vec<String>) -> bool {
    let example = t.example_input();
    if !example.is_object() {
        problems.push(format!("{}: the example is not a JSON object", t.name));
        return false;
    }
    if let Err(e) = t.parse(example) {
        problems.push(format!("{}: the example is not a valid input: {e}", t.name));
    }
    true
}

/// A POSIX shell name: ASCII letters, digits and `_`, not a digit first.
fn is_shell_name(name: &str) -> bool {
    name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && name.bytes().next().is_some_and(|b| !b.is_ascii_digit())
}
