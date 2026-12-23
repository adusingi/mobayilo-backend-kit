//! The check of `Paths`: every endpoint and document has its own path, and
//! none of them hides the REST route of a tool (`Registry::handle` serves
//! the endpoints and documents before the REST routes).

use crate::registry::{Paths, Registry};
use crate::rest::{Route, route};

/// The paths of `Paths` with their field names, the API prefix first.
fn named(p: &Paths) -> [(&'static str, &'static str); 7] {
    [
        ("api", p.api),
        ("openapi", p.openapi),
        ("mcp", p.mcp),
        ("a2a", p.a2a),
        ("utcp", p.utcp),
        ("agent_card", p.agent_card),
        ("llms", p.llms),
    ]
}

/// Report two equal paths, and a path of an endpoint or document that is
/// also the route of a tool.
pub(super) fn check<B: ?Sized>(registry: &Registry<B>, problems: &mut Vec<String>) {
    let all = named(&registry.service.paths);
    for (i, (name, path)) in all.iter().enumerate() {
        if let Some((other, _)) = all[..i].iter().find(|(_, p)| p == path) {
            problems.push(format!("Paths: {other} and {name} are both {path}"));
        }
    }
    for (name, path) in &all[1..] {
        for t in registry.tools {
            if let Route::Tool(hidden, _) = route(registry.tools, t.rest.method.as_str(), path)
                && hidden.name == t.name
            {
                problems.push(format!(
                    "{}: {} {} is also the {name} path {path}, which hides the tool",
                    t.name,
                    t.rest.method.as_str(),
                    t.rest.path
                ));
            }
        }
    }
}
