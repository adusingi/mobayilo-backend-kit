//! Mutation tests of the check of `Paths`: a path used twice, and a path
//! that hides the REST route of a tool, are reported.

use crate::fixtures::registry;

use crate::Registry;
use registry::{Catalog, REGISTRY};

fn problems(change: impl FnOnce(&mut crate::Paths)) -> Vec<String> {
    let mut changed: Registry<dyn Catalog> = Registry {
        service: REGISTRY.service,
        tools: REGISTRY.tools,
    };
    change(&mut changed.service.paths);
    let mut out = Vec::new();
    super::paths::check(&changed, &mut out);
    out
}

#[test]
fn the_default_paths_pass() {
    assert_eq!(problems(|_| {}), Vec::<String>::new());
}

#[test]
fn a_path_used_twice_fails() {
    assert_eq!(
        problems(|p| p.a2a = "/mcp"),
        ["Paths: mcp and a2a are both /mcp"]
    );
    assert_eq!(
        problems(|p| p.a2a = "/.well-known/agent-card.json"),
        ["Paths: a2a and agent_card are both /.well-known/agent-card.json"]
    );
}

#[test]
fn a_path_that_hides_a_tool_route_fails() {
    assert_eq!(
        problems(|p| p.a2a = "/api/v1/tags"),
        ["list_tags: GET /api/v1/tags is also the a2a path /api/v1/tags, which hides the tool"]
    );
    assert_eq!(
        problems(|p| p.llms = "/api/v1/items/llms.txt"),
        [
            "get_item: GET /api/v1/items/{id} is also the llms path /api/v1/items/llms.txt, which hides the tool",
            "rename_item: PATCH /api/v1/items/{id} is also the llms path /api/v1/items/llms.txt, which hides the tool",
        ]
    );
}
