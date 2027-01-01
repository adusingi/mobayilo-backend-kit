//! What can be tested without a Worker; the rest is in `scripts/e2e.py`.
#![allow(clippy::unwrap_used)]

use crate::access::permission_of;
use crate::activity::action;
use crate::tools::REGISTRY;
use agent_activity::Effect;
use agent_surface::{Access, Interface, Report, testkit};
use api_tokens::TokenFormat;
use api_tokens::sql::{ActiveToken, FoundRow, Value, find_active};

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
fn the_migrations_are_the_schemas_of_the_crates() {
    let migration = include_str!("../migrations/0001_api_tokens.sql");
    assert!(migration.ends_with(api_tokens::sql::SCHEMA.trim_start()));
    let migration = include_str!("../migrations/0003_agent_activity.sql");
    assert!(migration.ends_with(agent_activity::sql::SCHEMA.trim_start()));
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

/// An active token of `ana` with the id 7 and the name `Laptop`.
fn token() -> ActiveToken {
    let format = TokenFormat::new("notes_").unwrap();
    let presented = format.parse(&format!("notes_{}", "A".repeat(32))).unwrap();
    let find = find_active("notes", &presented).unwrap();
    let statement = find.statement();
    let Value::Blob(digest) = statement.params()[1] else {
        panic!("?2 is the digest");
    };
    let row = FoundRow {
        id: 7,
        principal: "ana".to_owned(),
        name: "Laptop".to_owned(),
        digest: digest.to_vec(),
        last_used_at: None,
        permissions: "write".to_owned(),
    };
    find.accepted(row).unwrap()
}

fn report(call: &'static str, interface: Interface, outcome: &'static str) -> Report {
    Report {
        call,
        interface,
        outcome,
        client: Some("a-client".to_owned()),
    }
}

#[test]
fn a_report_and_a_token_become_a_record() {
    let token = token();
    for (call, interface, outcome, effect) in [
        ("save_note", Interface::Mcp, "ok", Effect::Change),
        ("publish_note", Interface::A2a, "forbidden", Effect::Publish),
    ] {
        let report = report(call, interface, outcome);
        let record = action(&token, &report, Some("note:1"), 1_798_800_000).unwrap();
        assert_eq!((record.app, record.principal), ("notes", "ana"));
        assert_eq!((record.token_id, record.token_name), (7, "Laptop"));
        assert_eq!((record.at, record.effect), (1_798_800_000, effect));
        assert_eq!((record.tool, record.outcome), (call, outcome));
        assert_eq!(record.interface, interface.as_str());
        assert_eq!(record.target, Some("note:1"));
    }
}

#[test]
fn a_read_and_a_call_of_no_tool_are_not_kept() {
    let token = token();
    for call in ["list_notes", "initialize", "unknown"] {
        let report = report(call, Interface::Mcp, "ok");
        assert!(action(&token, &report, None, 1).is_none(), "{call}");
    }
}

#[test]
fn the_readme_of_agent_activity_shows_this_code() {
    let source = include_str!("activity.rs");
    let readme = include_str!("../../../crates/agent-activity/README.md");
    for name in ["use", "batch"] {
        let begin = format!("// README {name}: begin\n");
        let start = source.find(&begin).unwrap() + begin.len();
        let stop = source.find(&format!("// README {name}: end\n")).unwrap();
        let code = source[start..stop].lines();
        // The batch is inside a function: 4 spaces of indentation.
        let indent = if name == "batch" { "    " } else { "" };
        let code: String = code
            .map(|line| line.strip_prefix(indent).unwrap_or(line))
            .map(|line| line.trim_end().to_owned() + "\n")
            .collect();
        let code = format!("```rust\n{}```\n", code.trim_end_matches("    "));
        assert!(readme.contains(&code), "the block {name} differs");
    }
}
