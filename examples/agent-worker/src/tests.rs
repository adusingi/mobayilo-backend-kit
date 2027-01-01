//! What can be tested without a Worker; the rest is in `scripts/e2e.py`.
#![allow(clippy::unwrap_used)]

use crate::activity::action;
use crate::permission_of;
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

/// An open default here would open each new tool for every token.
#[test]
fn a_tool_that_nobody_named_has_no_permission() {
    for tool in ["a_new_tool", "list_notes", ""] {
        assert_eq!(permission_of(tool), None, "{tool}");
    }
}

#[test]
fn the_migrations_are_the_schemas_of_the_crates() {
    let migration = include_str!("../migrations/0001_api_tokens.sql");
    assert!(migration.ends_with(api_tokens::sql::SCHEMA.trim_start()));
    let migration = include_str!("../migrations/0003_agent_activity.sql");
    assert!(migration.ends_with(agent_activity::sql::SCHEMA.trim_start()));
}

/// The code between the marks of `name`, without the marks inside it and
/// without the indentation of its first line, as a block of a README.
fn block(source: &str, name: &str) -> String {
    let begin = format!("// README {name}: begin\n");
    let start = source.find(&begin).unwrap() + begin.len();
    let stop = source.find(&format!("// README {name}: end\n")).unwrap();
    let code = source[start..stop].trim_end();
    let indent = &code[..code.len() - code.trim_start().len()];
    let lines = code.lines();
    let lines = lines.filter(|line| !line.trim_start().starts_with("// README "));
    let lines = lines.map(|line| line.strip_prefix(indent).unwrap_or(line).to_owned() + "\n");
    format!("```rust\n{}```\n", lines.collect::<String>())
}

/// Whether `readme` has this block, alone or in a step of a list.
fn shows(readme: &str, block: &str) -> bool {
    let lines = block.lines();
    let in_list = lines.map(|line| format!("   {line}").trim_end().to_owned() + "\n");
    readme.contains(block) || readme.contains(&in_list.collect::<String>())
}

#[test]
fn the_readme_of_worker_host_shows_this_worker() {
    let readme = include_str!("../../../crates/worker-host/README.md");
    let handler = block(include_str!("lib.rs"), "use");
    // The README has no route of the test.
    let (before, rest) = handler
        .split_once("    if req.path().starts_with(\"/checks/\")")
        .unwrap();
    let (_, after) = rest.split_once("    }\n").unwrap();
    assert!(shows(readme, &format!("{before}{after}")), "the handler");
    for name in ["statements", "mail"] {
        assert!(
            shows(readme, &block(include_str!("steps.rs"), name)),
            "{name}"
        );
    }
}

#[test]
fn the_readme_of_agent_activity_shows_this_code() {
    let readme = include_str!("../../../crates/agent-activity/README.md");
    let activity = include_str!("activity.rs");
    for (source, name) in [
        (activity, "use"),
        (activity, "batch"),
        (include_str!("lib.rs"), "keep"),
        (include_str!("checks.rs"), "page"),
        (include_str!("steps.rs"), "prune"),
    ] {
        assert!(shows(readme, &block(source, name)), "{name}");
    }
}

/// A block of Rust that no test compares can stop to compile (review 31, S4).
#[test]
fn every_block_of_rust_in_the_two_readmes_is_compared() {
    let worker_host = include_str!("../../../crates/worker-host/README.md");
    let activity = include_str!("../../../crates/agent-activity/README.md");
    let blocks = |readme: &str| readme.matches("```rust\n").count();
    assert_eq!((blocks(worker_host), blocks(activity)), (3, 5));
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
