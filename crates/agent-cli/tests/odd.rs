//! Tools that a command line cannot call completely, and what the effects of a
//! tool change.
#![allow(clippy::unwrap_used)]

mod common;

use agent_cli::testkit::check;
use agent_cli::{ToolCommand, add_tools};
use cli_base::Program;
use cli_base::testkit::Fake;
use common::{Server, TOKEN, app, json, odd, run, with_token};
use serde_json::json;

fn program(server: &str, commands: &[ToolCommand]) -> Program {
    add_tools(Program::new(app(server)), &odd::REGISTRY, commands)
}

#[test]
fn a_tool_that_a_command_cannot_call_completely_has_no_command() {
    let program = program("https://files.example.com", &[]);
    let problems = check(&program, &odd::REGISTRY, &[]).unwrap_err();
    let mut lines: Vec<&str> = problems.lines().collect();
    lines.sort_unstable();
    assert_eq!(
        lines,
        [
            "export_note: a command cannot give every input: no flag gives the field `address`",
            "export_note: a command cannot give every input: no flag gives the field `kind`",
            "export_note: a command cannot give every input: the input is one of several forms \
             (oneOf)",
            "label_note: a command cannot give every input: it takes fields with any name",
            "seek_note: a command cannot give every input: no flag gives the field `any`",
        ]
    );
    let words: Vec<String> = program.entries().map(|e| e.words().join(" ")).collect();
    assert_eq!(
        words[..5],
        [
            "set-note",
            "replace-note",
            "give-note",
            "wipe-note",
            "login"
        ]
    );
}

#[test]
fn the_description_says_what_a_tool_does_to_the_data() {
    let program = program("https://files.example.com", &[]);
    let all = json(&run(&Fake::new(), &program, "files commands --json").stdout);
    for (i, removes) in [(0, false), (1, true), (2, false)] {
        let one = &all["commands"][i];
        assert_eq!(one["changes"], true, "{one}");
        assert_eq!(one["removes"], removes, "{one}");
    }
}

#[test]
fn a_required_field_that_can_be_null_can_get_null() {
    let server = Server::raw("null");
    let program = program(&server.address, &[]);
    let fake = with_token(&server, TOKEN);
    let result = run(&fake, &program, "files give-note --name x --clear-owner");
    assert_eq!(result.exit, 0, "{result:?}");
    assert_eq!(server.last_body(), json!({ "name": "x", "owner": null }));
    // A list with `null` in it is JSON text, because a flag cannot say null.
    let line = "files give-note --name x --owner Ana --tags '[\"a\",null]'";
    assert_eq!(run(&fake, &program, line).exit, 0);
    assert_eq!(server.last_body()["tags"], json!(["a", null]));
}

#[test]
fn only_a_change_that_can_repeat_gets_try_again() {
    let server = Server::closing();
    let program = program(&server.address, &[]);
    let fake = with_token(&server, TOKEN);
    for (line, code) in [
        ("files set-note --name x --json", "network_error"),
        ("files replace-note --name x --yes --json", "answer_lost"),
        ("files give-note --name x --owner y --json", "answer_lost"),
    ] {
        let result = run(&fake, &program, line);
        assert_eq!(result.exit, 7);
        assert_eq!(json(&result.stderr)["error"]["code"], code, "{line}");
    }
    let notes = common::notes(&server.address, &[]);
    let result = run(&fake, &notes, "files list-notes --json");
    assert_eq!(json(&result.stderr)["error"]["code"], "network_error");
}

#[test]
fn a_question_comes_after_the_check_of_the_token() {
    let server = Server::raw("null");
    let question = [ToolCommand::new("replace_note").question("Replace {name} in {state}?")];
    let program = program(&server.address, &question);
    let line = "files replace-note --name x";
    let fake = Fake::new().terminal(80).stdin("y\n");
    let result = run(&fake, &program, line);
    assert_eq!(result.exit, 3);
    assert!(!result.stderr.contains("[y/N]"), "{result:?}");
    // A field that was not given is not an empty place in the question.
    let result = run(&fake.token(&server.address, TOKEN), &program, line);
    let start = "Replace x in (not given)? [y/N] ";
    assert!(result.stderr.starts_with(start), "{result:?}");
    assert_eq!(result.exit, 0);
    // A public tool asks too, and needs no token.
    let result = run(&Fake::new(), &program, "files wipe-note --name x --yes");
    assert_eq!(result.exit, 0, "{result:?}");
}

#[test]
fn json_text_arrives_as_it_was_written() {
    let server = Server::raw("null");
    let program = program(&server.address, &[]);
    let fake = with_token(&server, TOKEN);
    for text in [
        "[1, -2, 1.50, 1e3, 0.1, -0, 18446744073709551615]",
        "{\"a\": {\"b\": \"1e999 12345678901234567890123\"}, \"c\": {\"b\": 1}}",
        "1E+22",
        "0.30000000000000004",
    ] {
        let line = format!("files set-note --name x --any '{text}'");
        assert_eq!(run(&fake, &program, &line).exit, 0, "{text}");
        assert_eq!(server.last_body()["any"], json(text));
    }
    let sent = server.requests().len();
    for (text, want) in [
        ("12345678901234567890123", "12345678901234567890123"),
        (
            "{\"a\": [0.12345678901234567890]}",
            "0.12345678901234567890",
        ),
        ("1e999", "not valid JSON"),
        ("{\"a\": 1, \"b\": {\"a\": 1, \"a\": 2}}", "two times"),
    ] {
        let line = format!("files set-note --name x --any '{text}'");
        let result = run(&fake, &program, &line);
        assert_eq!(result.exit, 2, "{text}");
        assert!(result.stderr.contains(want), "{text}: {result:?}");
    }
    assert_eq!(server.requests().len(), sent, "nothing was sent");
}
