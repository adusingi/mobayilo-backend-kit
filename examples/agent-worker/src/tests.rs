//! What can be tested without a Worker; the rest is in `scripts/e2e.py`.
#![allow(clippy::unwrap_used)]

use crate::access::permission_of;
use crate::tools::REGISTRY;
use agent_surface::{Access, testkit};

#[test]
fn the_registry_has_no_drift() {
    testkit::check(&REGISTRY).unwrap();
}

#[test]
fn every_token_tool_has_a_permission() {
    for tool in REGISTRY.tools {
        let public = tool.access == Access::Public;
        assert!(public || permission_of(tool.name).is_some());
    }
}

#[test]
fn the_migration_is_the_schema_of_the_crate() {
    let migration = include_str!("../migrations/0001_api_tokens.sql");
    assert!(migration.ends_with(api_tokens::sql::SCHEMA.trim_start()));
}

#[test]
fn the_readme_of_worker_host_shows_this_worker() {
    let source = include_str!("lib.rs");
    let begin = "// README use: begin\n";
    let start = source.find(begin).unwrap() + begin.len();
    let stop = source.find("// README use: end\n").unwrap();
    // The README has no route of the test.
    let (before, rest) = source[start..stop]
        .split_once("    if req.path().starts_with(\"/checks/\")")
        .unwrap();
    let (_, after) = rest.split_once("    }\n").unwrap();
    let readme = include_str!("../../../crates/worker-host/README.md");
    let code = format!("```rust\n{before}{after}```\n");
    assert!(readme.contains(&code), "the README differs");
}
