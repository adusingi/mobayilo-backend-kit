//! The command line itself: help, errors of use, questions and the commands
//! that every program has.
#![allow(clippy::unwrap_used)]

mod common;

use cli_base::testkit::{Fake, check};
use common::{SHOWN, Server, TOKEN, good, json, program, refusal, run};

const SERVER: &str = "https://files.example.com";

#[test]
fn the_name_alone_and_a_group_alone_show_the_help() {
    for (line, want) in [("files", "files list"), ("files sites", "Delete a site")] {
        let result = run(&Fake::new(), SERVER, line);
        assert_eq!((result.exit, result.stderr.as_str()), (0, ""));
        assert!(result.stdout.contains(want), "{}", result.stdout);
        assert!(!result.stdout.contains("Exit codes"), "the short help");
    }
    let result = run(&Fake::new(), SERVER, "files --json");
    assert_eq!(result.exit, 2);
    assert_eq!(json(&result.stderr)["error"]["hint"], "See: files --help");
}

#[test]
fn the_long_help_has_all_that_a_person_needs() {
    let text = run(&Fake::new(), SERVER, "files --help").stdout;
    for want in [
        "files rename 1 --title \"A castle\"",
        "  3  no token, or the server refused the token",
        "FILES_TOKEN",
        "https://files.example.com/settings/tokens",
        "https://files.example.com/docs",
        "https://files.example.com/issues",
    ] {
        assert!(text.contains(want), "{want}: {text}");
    }
    let text = run(&Fake::new(), SERVER, "files rename --help").stdout;
    assert!(text.contains("Examples:\n  files rename 1"), "{text}");
    // The name is the one of the program, also when the file has another one.
    let other = Fake::new()
        .run(&program(SERVER), ["/tmp/other", "-h"])
        .stdout;
    assert!(other.contains("Usage: files "), "{other}");
    let version = run(&Fake::new(), SERVER, "files -V");
    assert_eq!(version.stdout, "files 1.2.3\n");
}

#[test]
fn an_error_of_use_has_the_next_command() {
    for (line, message, hint) in [
        (
            "files rename 1",
            "Missing: --title <title>",
            "Example: files rename 1 --title \"A castle\"",
        ),
        (
            "files lst",
            "Unrecognized subcommand 'lst'",
            "Did you mean: files list",
        ),
        (
            "files sites delte",
            "Unrecognized subcommand 'delte'",
            "Did you mean: files sites delete",
        ),
        (
            "files rename 1 --titel x",
            "Unexpected argument '--titel' found",
            "Did you mean: files rename 1 --title x",
        ),
        (
            "files completion fihs",
            "Invalid value 'fihs' for '<shell>'",
            "Did you mean: files completion fish",
        ),
        (
            "files list more",
            "Unexpected argument 'more' found",
            "See: files list --help",
        ),
    ] {
        let result = run(&Fake::new(), SERVER, line);
        assert_eq!((result.exit, result.stdout.as_str()), (2, ""), "{line}");
        assert!(
            result.stderr.starts_with(&format!("error: {message}")),
            "{}",
            result.stderr
        );
        assert!(
            result.stderr.ends_with(&format!("(usage_error)\n{hint}\n")),
            "{}",
            result.stderr
        );

        let result = run(&Fake::new(), SERVER, &format!("{line} --json"));
        assert_eq!((result.exit, result.stdout.as_str()), (2, ""));
        let error = &json(&result.stderr)["error"];
        assert_eq!(error["code"], "usage_error");
        // The command is the one of the person, so it keeps the flag.
        let more = if hint.starts_with("Did") {
            " --json"
        } else {
            ""
        };
        assert_eq!(error["hint"], format!("{hint}{more}"));
    }
}

#[test]
fn a_question_is_only_for_a_terminal() {
    let server = Server::new(vec![good("{}")]);
    let fake = Fake::new().variable("FILES_TOKEN", TOKEN);
    let terminal = fake.clone().terminal(80);
    for (fake, line) in [(&fake, ""), (&terminal, " --no-input")] {
        let fake = fake.clone().stdin("y\n");
        let result = run(&fake, &server.address, &format!("files sites delete{line}"));
        assert_eq!(result.exit, 2);
        assert!(result.stderr.ends_with("again with --yes\n"), "{result:?}");
    }
    for answer in ["", "\n", "n\n", "yess\n"] {
        let fake = terminal.clone().stdin(answer);
        let result = run(&fake, &server.address, "files sites delete");
        assert_eq!(result.exit, 1);
        assert!(result.stderr.contains("Delete the site blog? [y/N] "));
        assert!(result.stderr.contains("(cancelled)"));
    }
    assert!(server.requests().is_empty());

    let yes = terminal.stdin("Yes\n");
    assert_eq!(run(&yes, &server.address, "files sites delete").exit, 0);
    assert_eq!(
        run(&fake, &server.address, "files sites delete --yes").exit,
        0
    );
    assert_eq!(server.requests().len(), 2);
}

#[test]
fn a_dry_run_sends_nothing() {
    let server = Server::new(vec![good("{}")]);
    let fake = Fake::new().variable("FILES_TOKEN", TOKEN);
    let line = "files rename 1 --title x --dry-run";
    let text = run(&fake, &server.address, line);
    assert!(
        text.stdout
            .contains(&format!("Authorization: Bearer {SHOWN}\n"))
    );
    let data = json(&run(&fake, &server.address, &format!("{line} --json")).stdout);
    assert_eq!(data["method"], "PATCH");
    assert_eq!(data["body"]["title"], "x");
    assert_eq!(data["url"], format!("{}/api/v1/files/1", server.address));
    assert!(server.requests().is_empty());
}

#[test]
fn status_shows_the_facts() {
    let server = Server::new(vec![good(r#"{"scope":"write"}"#)]);
    let fake = Fake::new().variable("FILES_TOKEN", TOKEN);
    let result = run(&fake, &server.address, "files status --json");
    assert_eq!(result.exit, 0);
    let data = json(&result.stdout);
    assert_eq!(data["token"], SHOWN);
    assert_eq!(data["token_from"], "variable");
    assert_eq!(data["token_state"], "accepted");
    assert_eq!(data["info"]["scope"], "write");
    let none = run(&Fake::new(), &server.address, "files status");
    assert_eq!(none.exit, 0);
    assert!(none.stdout.ends_with("token: none\n"), "{none:?}");
}

#[test]
fn a_refused_token_is_exit_3_in_status_and_doctor() {
    let server = Server::new(vec![refusal(401, "unauthorized", "Unknown token")]);
    let fake = Fake::new().token(&server.address, TOKEN);
    for command in ["status", "doctor"] {
        let result = run(&fake, &server.address, &format!("files {command}"));
        assert_eq!(result.exit, 3, "{result:?}");
        assert!(result.stdout.contains("refused") || command == "doctor");
        assert!(
            result.stderr.ends_with("then run: files login\n"),
            "{result:?}"
        );
    }
}

#[test]
fn doctor_gives_a_repair_for_each_failure() {
    let server = Server::new(vec![good("{}")]);
    let good_run = run(
        &Fake::new().token(&server.address, TOKEN),
        &server.address,
        "files doctor",
    );
    assert_eq!(good_run.exit, 0, "{good_run:?}");
    assert_eq!(good_run.stdout.matches("ok  ").count(), 3);

    let no_token = Fake::new();
    let result = run(&no_token, &server.address, "files doctor --json");
    assert_eq!(result.exit, 3);
    let check = &json(&result.stdout)["checks"][2];
    assert_eq!(
        (&check["check"], &check["ok"]),
        (&"token".into(), &false.into())
    );
    assert!(check["repair"].as_str().unwrap().ends_with("files login"));

    let result = run(&no_token.no_keychain(), &server.address, "files doctor");
    assert_eq!(result.exit, 1);
    assert!(
        result
            .stdout
            .contains("repair: On a machine with no keychain, set")
    );
}

#[test]
fn commands_describes_the_whole_program() {
    let data = json(&run(&Fake::new(), SERVER, "files commands --json").stdout);
    let commands = data["commands"].as_array().unwrap();
    let names: Vec<_> = commands
        .iter()
        .map(|c| c["command"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "list",
            "rename",
            "sites delete",
            "login",
            "logout",
            "status",
            "doctor",
            "commands",
            "completion"
        ]
    );
    let args = &commands[1]["arguments"];
    assert_eq!(
        (&args[0]["name"], &args[0]["positional"]),
        (&"id".into(), &true.into())
    );
    assert_eq!(
        (&args[1]["name"], &args[1]["required"]),
        (&"--title".into(), &true.into())
    );
    assert_eq!(args[2]["type"], "switch");
    let form = "files rename <id:string> --title <string> [--dry-run]";
    assert_eq!(commands[1]["form"], form);
    for (name, changes, removes, token) in [
        ("list", false, false, false),
        ("rename", true, false, true),
        ("sites delete", true, true, true),
        ("login", true, false, false),
        ("logout", true, true, false),
        ("doctor", false, false, false),
    ] {
        let one = commands.iter().find(|c| c["command"] == name).unwrap();
        assert_eq!(one["changes"], changes, "{name}");
        assert_eq!(one["removes"], removes, "{name}");
        assert_eq!(one["needs_token"], token, "{name}");
        assert!(one["output"].is_object(), "{name}");
    }
    assert_eq!(args.as_array().unwrap().len(), 3, "{args}");
    assert!(
        commands
            .iter()
            .all(|c| !c["examples"].as_array().unwrap().is_empty())
    );
    assert_eq!(data["global_arguments"].as_array().unwrap().len(), 6);
    assert_eq!(data["exit_codes"][7]["code"], 7);
}

#[test]
fn completion_prints_a_script() {
    for shell in ["bash", "zsh", "fish"] {
        let result = run(&Fake::new(), SERVER, &format!("files completion {shell}"));
        assert_eq!(result.exit, 0);
        assert!(result.stdout.contains("rename"), "{shell}");
    }
}

#[test]
fn the_program_of_the_tests_passes_the_check() {
    check(&program(SERVER)).unwrap();
}
