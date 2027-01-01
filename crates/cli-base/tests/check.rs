//! `testkit::check` finds each problem.
#![allow(clippy::unwrap_used)]

mod common;

use cli_base::clap::{Arg, ArgAction};
use cli_base::testkit::{check, example_args};
use cli_base::{App, Entry, Program};
use common::{app, program, with_app};

const SERVER: &str = "https://files.example.com";

fn entry(words: &str) -> Entry {
    Entry::new(words, "Do it", |_, _| Ok(()))
        .reads()
        .needs_token(false)
        .output(serde_json::json!({}))
}

#[test]
fn a_command_says_what_an_agent_must_know() {
    let silent = Entry::new("go", "Do it", |_, _| Ok(())).example("files go");
    let program = program(SERVER).command(silent);
    for want in [
        "go: it does not say if it changes data",
        "go: it does not say if it needs a token",
        "go: it does not say what it prints",
    ] {
        problem(&program, want);
    }
}

fn problem(program: &Program, want: &str) {
    let problems = check(program).unwrap_err();
    assert!(problems.contains(want), "{want}: {problems}");
}

#[test]
fn each_problem_of_a_command_is_found() {
    for (entry, want) in [
        (entry("go"), "go: no example"),
        (entry("go").example("files list"), "is the command list"),
        (entry("go").example("files go --fast"), "does not parse"),
        (entry("go").example("other go"), "does not have the program"),
        (
            entry("list").example("files list"),
            "two commands have these words",
        ),
        (
            entry("login").example("files login"),
            "two commands have these words",
        ),
        (entry("list all").example("files list all"), "also a group"),
        (
            entry("tags list").example("files tags list"),
            "tags: the group has no line",
        ),
        (
            Entry::new("go", "", |_, _| Ok(())).example("files go"),
            "no line of help",
        ),
    ] {
        problem(&program(SERVER).command(entry), want);
    }
}

#[test]
fn an_argument_takes_no_secret() {
    for name in ["token", "api-key", "api_key", "client-secret", "password"] {
        let arg = Arg::new(name.to_owned()).long(name.to_owned());
        let go = entry("go").arg(arg).example("files go");
        problem(&program(SERVER).command(go), "takes a secret");
    }
    for arg in [
        Arg::new("token-id"),
        Arg::new("with-token")
            .long("with-token")
            .action(ArgAction::SetTrue),
    ] {
        let go = entry("go").arg(arg).example("files go");
        check(&program(SERVER).command(go)).unwrap();
    }
    let go = entry("go").arg(Arg::new("server")).example("files go");
    problem(&program(SERVER).command(go), "is a flag of every command");
}

#[test]
fn the_data_of_the_program_is_complete() {
    let good = app(SERVER);
    for (app, want) in [
        (
            App {
                token_prefix: "",
                ..good
            },
            "token_prefix",
        ),
        (
            App {
                token_page: "tokens",
                ..good
            },
            "token_page",
        ),
        (
            App {
                token_route: Some("token"),
                ..good
            },
            "token_route",
        ),
        (
            App {
                server: "http://files.example.com",
                ..good
            },
            "App::server",
        ),
    ] {
        problem(&with_app(app), want);
    }
}

#[test]
fn an_example_is_read_as_a_shell_does() {
    for (line, want) in [
        ("files go", Some(vec!["files", "go"])),
        (
            "files go 'a b' \"c \\\" d\" e\\ f",
            Some(vec!["files", "go", "a b", "c \" d", "e f"]),
        ),
        (
            "cat a.txt | files go - > b.txt",
            Some(vec!["files", "go", "-"]),
        ),
        (
            "files go --with-token < token.txt",
            Some(vec!["files", "go", "--with-token"]),
        ),
        ("files go \"\"", Some(vec!["files", "go", ""])),
        ("files go 'open", None),
        ("other go", None),
    ] {
        let want = want.map(|args| args.iter().map(|a| (*a).to_owned()).collect());
        assert_eq!(example_args("files", line), want, "{line}");
    }
}
