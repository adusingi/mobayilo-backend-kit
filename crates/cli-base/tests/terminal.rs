//! The input and the two outputs are three things: each one can be a terminal
//! alone.
#![allow(clippy::unwrap_used)]

mod common;

use cli_base::testkit::Fake;
use common::{Server, TOKEN, good, json, run};

const SERVER: &str = "https://files.example.com";

#[test]
fn a_question_needs_a_terminal_at_both_ends() {
    let server = Server::new(vec![good("{}")]);
    let all = Fake::new()
        .variable("FILES_TOKEN", TOKEN)
        .stdin("y\n")
        .terminal(80);
    let delete = |fake: &Fake| run(fake, &server.address, "files sites delete").exit;
    assert_eq!(delete(&all.clone().stdin_terminal(false)), 2);
    assert_eq!(delete(&all.clone().stderr_terminal(None)), 2);
    assert!(server.requests().is_empty());
    // `files sites delete | other` can ask: the question is not in the pipe.
    assert_eq!(delete(&all.stdout_terminal(None)), 0);
}

#[test]
fn a_table_has_the_width_of_the_standard_output() {
    let title = "t".repeat(60);
    let server = Server::new(vec![good(&format!(
        r#"{{"files":[{{"id":"1","title":"{title}","link":"x"}}],"total":1}}"#
    ))]);
    let wide = Fake::new().terminal(200);
    for (fake, cut) in [
        (wide.clone().stderr_terminal(Some(30)), false),
        (wide.clone().stderr_terminal(None), false),
        (wide.clone().stdout_terminal(None), false),
        (wide.stdout_terminal(Some(30)), true),
    ] {
        let result = run(&fake, &server.address, "files list");
        assert_eq!(result.stdout.contains('…'), cut, "{result:?}");
    }
}

#[test]
fn each_output_has_its_own_colour() {
    let all = Fake::new().terminal(80);
    for (fake, help, error) in [
        (all.clone().stdout_terminal(None), false, true),
        (all.stderr_terminal(None), true, false),
    ] {
        let result = run(&fake, SERVER, "files nothing");
        assert_eq!(result.stderr.contains('\x1b'), error);
        let result = run(&fake, SERVER, "files --help");
        assert_eq!(result.stdout.contains('\x1b'), help);
    }
}

#[test]
fn login_never_waits_for_a_token_that_the_terminal_shows() {
    let server = Server::new(vec![good("{}")]);
    let fake = Fake::new().terminal(80).stdin(TOKEN);
    let asked = fake.clone().hidden_answer(TOKEN);
    let result = run(&asked, &server.address, "files login --with-token");
    assert_eq!(result.exit, 0, "{result:?}");
    // The question was asked: the token of the standard input was not read.
    let result = run(&fake, &server.address, "files login --with-token");
    assert!(result.stderr.contains("(input_error)"), "{result:?}");
    let line = "files login --with-token --no-input";
    assert_eq!(run(&asked, &server.address, line).exit, 2);
}

#[test]
fn login_says_that_the_variable_is_used_first() {
    let server = Server::new(vec![good("{}")]);
    let fake = Fake::new().stdin(TOKEN);
    let line = "files login --with-token";
    let alone = run(&fake, &server.address, line);
    assert_eq!((alone.exit, &*alone.stderr), (0, ""));
    let both = run(&fake.variable("FILES_TOKEN", TOKEN), &server.address, line);
    let want = "The variable FILES_TOKEN is set, and it is used before the keychain\n";
    assert_eq!(both.stderr, want);
}

#[test]
fn doctor_does_not_say_ok_for_a_token_that_nobody_checked() {
    let server = Server::new(vec![good("{}")]);
    let fake = Fake::new().variable("FILES_TOKEN", TOKEN);
    let mut app = common::app(&server.address);
    app.token_route = None;
    let program = common::with_app(app);
    let text = fake.run(&program, ["files", "doctor"]);
    assert_eq!(text.exit, 0);
    let last = text.stdout.lines().last().unwrap();
    assert!(last.starts_with("unknown token: files_Ab12…"), "{last}");
    let data = json(&fake.run(&program, ["files", "doctor", "--json"]).stdout);
    assert_eq!(data["ok"], serde_json::Value::Null);
    assert_eq!(data["checks"][2]["ok"], serde_json::Value::Null);
    assert_eq!(data["checks"][0]["ok"], true);
}
