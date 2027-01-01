//! Each kind of field: what the person gives, what is sent, what the help
//! shows.
#![allow(clippy::unwrap_used)]

mod common;

use agent_cli::ToolCommand;
use agent_cli::testkit::check;
use cli_base::testkit::Fake;
use common::{Server, TOKEN, json, notes, run, with_token};
use serde_json::{Value, json};

const SERVER: &str = "https://files.example.com";

const COMMANDS: &[ToolCommand] = &[
    ToolCommand::new("write_note").clear(&["state", "pages"]),
    ToolCommand::new("update_note")
        .words("notes update")
        .positional(&["id"])
        .clear(&["text"]),
];

#[test]
fn each_kind_of_field_is_sent_with_its_type() {
    let server = Server::notes("");
    let program = notes(&server.address, COMMANDS);
    let fake = with_token(&server, TOKEN);
    let start = "files write-note --title t --tags a";
    for (more, field, want) in [
        ("--title=-x", "title", json!("-x")),
        ("--level high", "level", json!("high")),
        ("--state done", "state", json!("done")),
        ("--clear-state", "state", Value::Null),
        ("--rank -3", "rank", json!(-3)),
        ("--size 4", "size", json!(4)),
        ("--weight -1.5", "weight", json!(-1.5)),
        ("--weight=+0.10", "weight", json!(0.1)),
        ("--weight 1e3", "weight", json!(1000.0)),
        ("--pinned", "pinned", json!(true)),
        ("--pinned=true", "pinned", json!(true)),
        ("--pinned=false", "pinned", json!(false)),
        ("--pages 1 --pages -2", "pages", json!([1, -2])),
        ("--clear-pages", "pages", json!([])),
        (
            "--states open --states done",
            "states",
            json!(["open", "done"]),
        ),
        ("--more '{\"a\": \"b\"}'", "more", json!({ "a": "b" })),
    ] {
        let start = if field == "title" {
            "files write-note --tags a"
        } else {
            start
        };
        let result = run(&fake, &program, &format!("{start} {more}"));
        assert_eq!(result.exit, 0, "{more}: {}", result.stderr);
        let mut all = json!({ "title": "t", "tags": ["a"] });
        all[field] = want;
        assert_eq!(server.last_body(), all, "{more}");
    }
    run(&fake, &program, "files write-note --title t --clear-tags");
    assert_eq!(server.last_body(), json!({ "title": "t", "tags": [] }));
}

#[test]
fn a_wrong_value_sends_nothing() {
    let server = Server::notes("");
    let program = notes(&server.address, COMMANDS);
    let fake = with_token(&server, TOKEN);
    for more in [
        "--level middle",
        "--rank 1.5",
        "--size -1",
        "--weight NaN",
        "--weight inf",
        "--weight 9007199254740993",
        "--weight 0.12345678901234567890",
        "--pinned=maybe",
        "--pages x",
        "--states closed",
        "--more '{a}'",
        "--state open --clear-state",
        "--tags a --clear-tags",
        "--nothing",
    ] {
        let line = format!("files write-note --title t --tags a {more}");
        assert_eq!(run(&fake, &program, &line).exit, 2, "{more}");
    }
    assert_eq!(server.requests().len(), 0);
}

#[test]
fn not_given_and_empty_and_null_are_three_things() {
    let server = Server::notes("");
    let program = notes(&server.address, COMMANDS);
    let fake = with_token(&server, TOKEN);
    for (more, body, change) in [
        ("", json!({}), "None"),
        (" --text ''", json!({ "text": "" }), "Some(Some(\"\"))"),
        (" --clear-text", json!({ "text": null }), "Some(None)"),
    ] {
        let result = run(&fake, &program, &format!("files notes update 3{more}"));
        assert_eq!(server.last_body(), body);
        assert_eq!(result.stdout, format!("id: 3\nchange: {change}\n"));
    }
    run(&fake, &program, "files list-notes");
    assert_eq!(server.last_target(), "/api/v1/notes");
    run(&fake, &program, "files list-notes --query ''");
    assert_eq!(server.last_target(), "/api/v1/notes?query=");
}

#[test]
fn a_default_is_shown_and_not_sent() {
    let server = Server::notes("");
    let program = notes(&server.address, COMMANDS);
    let help = run(&Fake::new(), &program, "files list-notes --help").stdout;
    assert!(help.contains("[default: 20]"), "{help}");
    let help = run(&Fake::new(), &program, "files write-note --help").stdout;
    assert!(help.contains("[default: low]"), "{help}");
    assert!(help.contains("[possible values: open, done]"), "{help}");

    let all = run(&Fake::new(), &program, "files commands --json").stdout;
    let all = json(&all);
    let commands = all["commands"].as_array().unwrap();
    let write = commands
        .iter()
        .find(|c| c["command"] == "write-note")
        .unwrap();
    let args = write["arguments"].as_array().unwrap();
    let arg = |name: &str| args.iter().find(|a| a["name"] == name).unwrap();
    assert_eq!(arg("--level")["default"], "low");
    assert_eq!(arg("--level")["choices"], json!(["low", "high"]));
    assert_eq!(arg("--pinned")["type"], "boolean");
    assert_eq!(arg("--rank")["type"], "integer");
    assert_eq!(arg("--weight")["type"], "number");
    assert_eq!(arg("--tags")["repeats"], true);
    assert_eq!(arg("--tags")["required"], true);
    assert_eq!(arg("--tags")["instead"], json!(["--clear-tags"]));
    assert_eq!(arg("--more")["type"], "json");
    for (name, form) in [
        ("--pinned", "--pinned[=true|false]"),
        ("--level", "--level <low|high>"),
        ("--tags", "--tags <string> [--tags <string>]..."),
        ("--more", "--more <json>"),
    ] {
        assert_eq!(arg(name)["form"], form);
    }
    let form = write["form"].as_str().unwrap();
    let start = "files write-note --title <string> (--tags <string> [--tags <string>]... | \
                 --clear-tags) [--level <low|high>] ";
    assert!(form.starts_with(start), "{form}");
    assert!(form.ends_with(" [--dry-run]"), "{form}");
    assert_eq!(write["needs_token"], true);
    assert_eq!(write["changes"], true);
    assert_eq!(write["output"]["properties"]["title"]["type"], "string");
    let list = commands.iter().find(|c| c["command"] == "list-notes");
    assert_eq!(list.unwrap()["changes"], false);

    // The default of the server can change, so it is not in the request.
    run(&Fake::new(), &program, "files list-notes");
    assert_eq!(server.last_target(), "/api/v1/notes");
    run(&Fake::new(), &program, "files list-notes --limit 20");
    assert_eq!(server.last_target(), "/api/v1/notes?limit=20");
}

#[test]
fn the_help_has_the_names_of_the_commands() {
    let program = notes(SERVER, COMMANDS);
    let help = run(&Fake::new(), &program, "files write-note --help").stdout;
    let words = help.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(words.contains("See also files get-note."), "{help}");
    assert!(words.contains("Read it back with files get-note"), "{help}");
    assert!(words.contains("It needs a token: files login"), "{help}");
    let help = run(&Fake::new(), &program, "files list-notes --help").stdout;
    for tool in common::notes::TOOLS {
        assert!(!help.contains(tool.name), "{help}");
    }
    let order = ["--title", "--tags", "--level"].map(|flag| words.find(&format!("{flag} <")));
    assert!(order.is_sorted() && order[0].is_some(), "{help}");
}

#[test]
fn the_commands_are_correct() {
    check(&notes(SERVER, COMMANDS), &common::notes::REGISTRY, COMMANDS).unwrap();
}
