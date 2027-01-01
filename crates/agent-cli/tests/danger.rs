//! What must never happen: a flag or a second command from the server, a
//! change without an answer, a control character in the terminal.
#![allow(clippy::unwrap_used)]

mod common;

use agent_cli::testkit::check;
use agent_cli::{Paging, ToolCommand};
use cli_base::Entry;
use cli_base::testkit::{Fake, example_args};
use common::{Server, TOKEN, json, notes, run, with_token};
use serde_json::json;

const COMMANDS: &[ToolCommand] = &[
    ToolCommand::new("list_notes")
        .words("notes list")
        .columns(&["id", "title", "owner.name", "link"])
        .paging(Paging::Next {
            input: "cursor",
            output: "next_cursor",
        }),
    ToolCommand::new("find_notes")
        .words("notes find")
        .positional(&["q"])
        .paging(Paging::Offset {
            input: "offset",
            total: "total",
        }),
    ToolCommand::new("delete_note")
        .words("notes delete")
        .positional(&["id"])
        .question("Delete the note {id}?"),
];

/// The command in the note for the next page.
fn next(stderr: &str) -> Option<&str> {
    stderr
        .lines()
        .find_map(|line| line.strip_prefix("Next page: "))
}

#[test]
fn the_next_page_is_the_exact_command() {
    let server = Server::notes("abc");
    let program = notes("https://files.example.com", COMMANDS);
    check(&program, &common::notes::REGISTRY, COMMANDS).unwrap();
    let address = &server.address;
    let line = format!("files notes list --server {address} --limit 2 --query 'a b' --state open");
    let first = run(&Fake::new(), &program, &line);
    let want = format!(
        "Shown: 2, total: 4\nNext page: files --server {address} notes list --limit 2 \
         --cursor abc --state open --query 'a b'\n"
    );
    assert_eq!(first.stderr, want);
    assert!(!first.stdout.contains("total"), "{}", first.stdout);
    let second = run(&Fake::new(), &program, next(&first.stderr).unwrap());
    assert_eq!((second.exit, next(&second.stderr)), (0, None));
    let target = "/api/v1/notes?limit=2&cursor=abc&state=open&query=a+b";
    assert_eq!(server.last_target(), target);
    // No note in the output for programs.
    let result = run(&Fake::new(), &program, &format!("{line} --json"));
    assert_eq!(result.stderr, "");
    assert_eq!(json(&result.stdout)["next_cursor"], "abc");
}

#[test]
fn an_offset_stops_at_the_total() {
    let server = Server::notes("");
    let program = notes(&server.address, COMMANDS);
    let first = run(&Fake::new(), &program, "files notes find -- '-x y'");
    let want = "Shown: 2, total: 3\nNext page: files notes find --offset 2 -- '-x y'\n";
    assert_eq!(first.stderr, want);
    let second = run(&Fake::new(), &program, next(&first.stderr).unwrap());
    assert_eq!(server.last_target(), "/api/v1/find?q=-x+y&offset=2");
    assert_eq!(second.stderr, "Shown: 1, total: 3\n");
    let after = run(&Fake::new(), &program, "files notes find x --offset 9");
    assert_eq!(after.stderr, "Shown: 0, total: 3\n");
    // An empty page would give the same command again and again.
    let empty = run(&Fake::new(), &program, "files notes find gone");
    assert_eq!(empty.stderr, "Shown: 0, total: 3\n");
}

#[test]
fn an_empty_cursor_is_the_last_page() {
    let server = Server::notes("");
    let program = notes(&server.address, COMMANDS);
    let result = run(&Fake::new(), &program, "files notes list");
    assert_eq!(result.stderr, "Shown: 2, total: 4\n");
}

#[test]
fn a_cursor_of_the_server_is_one_word() {
    for cursor in [
        "x; rm -rf ~",
        "--yes",
        "-h",
        "$(id)",
        "a' --yes '",
        "\\'; id; \\'",
        "a b",
    ] {
        let server = Server::notes(cursor);
        let program = notes(&server.address, COMMANDS);
        let first = run(&Fake::new(), &program, "files notes list");
        let command = next(&first.stderr).unwrap();
        let args = example_args("files", command).unwrap();
        let given = args[3..].join("=");
        assert_eq!(given, format!("--cursor={cursor}"), "{command}");
        let second = run(&Fake::new(), &program, command);
        assert_eq!((second.exit, next(&second.stderr)), (0, None), "{command}");
    }
}

#[test]
fn a_cursor_with_a_control_character_gives_no_command() {
    for cursor in [
        "a\u{1b}[2Jb",
        "a\nfiles notes delete 1 --yes",
        "a\u{202e}b",
        "\u{9b}",
    ] {
        let server = Server::notes(cursor);
        let program = notes(&server.address, COMMANDS);
        let result = run(&Fake::new(), &program, "files notes list");
        assert_eq!((result.exit, next(&result.stderr)), (0, None));
        assert!(result.stderr.contains("Use --json"), "{}", result.stderr);
    }
}

#[test]
fn a_value_of_another_type_gives_no_command() {
    const WRONG: &[ToolCommand] = &[ToolCommand::new("list_notes").paging(Paging::Next {
        input: "limit",
        output: "next_cursor",
    })];
    let server = Server::notes("5");
    let program = notes(&server.address, WRONG);
    let result = run(&Fake::new(), &program, "files list-notes");
    assert!(result.stderr.contains("Use --json"), "{}", result.stderr);
}

#[test]
fn no_control_character_reaches_the_terminal() {
    let server = Server::notes("");
    let program = notes(&server.address, COMMANDS);
    let bad =
        |text: &str| text.contains(|c: char| (c.is_control() && c != '\n') || c == '\u{202e}');
    for (line, want) in [
        ("files get-note --id 1", "k]0;xey z: v1 w\n"),
        ("files notes list", "1   Note 1[31m of a person"),
    ] {
        let result = run(&Fake::new(), &program, line);
        assert!(result.stdout.contains(want), "{:?}", result.stdout);
        assert!(!bad(&result.stdout), "{:?}", result.stdout);
        let result = run(&Fake::new(), &program, &format!("{line} --json"));
        assert!(!bad(&result.stdout), "{:?}", result.stdout);
    }
    let result = run(&Fake::new(), &program, "files get-note --id 409");
    assert_eq!(result.exit, 5);
    assert_eq!(
        result.stderr.lines().next(),
        Some("error: Two[2J notes (conflict)")
    );
    assert_eq!(
        run(&Fake::new(), &program, "files get-note --id 500").exit,
        7
    );
}

#[test]
fn text_is_cut_only_in_a_terminal_and_a_link_never() {
    let server = Server::notes("");
    let program = notes(&server.address, COMMANDS);
    let link = "https://files.example.com/a-very-long-path-of-a-note/1";
    let pipe = run(&Fake::new(), &program, "files notes list").stdout;
    assert!(pipe.contains(link) && !pipe.contains('…'), "{pipe}");
    assert!(pipe.starts_with("ID  TITLE"), "{pipe}");
    assert!(pipe.contains("OWNER_NAME  LINK"), "{pipe}");
    let narrow = run(&Fake::new().terminal(60), &program, "files notes list").stdout;
    assert!(narrow.contains(link) && narrow.contains('…'), "{narrow}");
}

#[test]
fn a_tool_that_removes_data_asks_first() {
    let server = Server::notes("");
    let program = notes(&server.address, COMMANDS);
    let fake = with_token(&server, TOKEN);
    let line = "files notes delete 7";
    let result = run(&fake.clone().stdin("y\n"), &program, line);
    assert_eq!(result.exit, 2);
    assert!(result.stderr.contains("--yes"), "{}", result.stderr);
    let terminal = fake.clone().terminal(80);
    let result = run(&terminal.clone().stdin("n\n"), &program, line);
    assert_eq!(result.exit, 1);
    assert!(result.stderr.starts_with("Delete the note 7? [y/N] "));
    assert_eq!(server.requests().len(), 0, "nothing was sent");

    assert_eq!(run(&terminal.stdin("y\n"), &program, line).exit, 0);
    let result = run(&fake, &program, "files notes delete 7 --yes");
    assert_eq!((result.exit, &*result.stdout), (0, ""));
    assert_eq!(result.stderr, "Done: Delete a note\n");
    assert_eq!(server.requests().len(), 2);
    assert_eq!(server.requests()[1].method, "DELETE");

    // Without a question of the product, it shows the whole command.
    let plain = notes(&server.address, &[]);
    let fake = fake.terminal(80).stdin("");
    let result = run(&fake, &plain, "files delete-note --id 7");
    let want = "Delete a note: delete-note --id 7. Continue? [y/N] ";
    assert!(result.stderr.starts_with(want), "{}", result.stderr);
}

#[test]
fn a_dry_run_is_the_real_request_and_sends_nothing() {
    let server = Server::notes("");
    let program = notes(&server.address, COMMANDS);
    let fake = with_token(&server, TOKEN);
    for line in [
        "files write-note --title 'a b' --tags x --level high",
        "files update-note --id 3 --text ''",
        "files notes delete 3",
    ] {
        let sent = server.requests().len();
        let result = run(&fake, &program, &format!("{line} --dry-run --json"));
        assert_eq!((result.exit, &*result.stderr), (0, ""), "{line}");
        assert!(!result.stdout.contains(TOKEN));
        assert_eq!(server.requests().len(), sent, "{line}");

        let yes = if line.contains("delete") {
            " --yes"
        } else {
            ""
        };
        assert_eq!(run(&fake, &program, &format!("{line}{yes}")).exit, 0);
        let (shown, real) = (json(&result.stdout), server.requests().pop().unwrap());
        assert_eq!(shown["method"], real.method);
        let url = format!("{}{}", server.address, server.last_target());
        assert_eq!(shown["url"], url);
        let body = shown["body"].as_object().map(|_| shown["body"].to_string());
        assert_eq!(body.unwrap_or_default().into_bytes(), real.body);
    }
    // A tool that only reads has no --dry-run.
    assert_eq!(run(&fake, &program, "files notes list --dry-run").exit, 2);
}

#[test]
fn a_command_by_hand_has_the_same_rules() {
    let server = Server::notes("");
    let program = notes(&server.address, COMMANDS).command(
        Entry::new("done", "Say that the note 5 is done", |session, _| {
            let tool = common::notes::REGISTRY.tool("update_note").unwrap();
            let input = json!({ "id": 5, "text": "done" });
            agent_cli::dry_run(session, tool, &input)?;
            let data = agent_cli::call(session, tool, &input)?;
            session
                .output()
                .print(&data, |_, _| cli_base::View::new("Done"))?;
            let list = common::notes::REGISTRY.tool("list_notes").unwrap();
            agent_cli::call(session, list, &json!({ "state": null })).map(drop)
        })
        .changes()
        .needs_token(true)
        .output(json!({}))
        .example("files done"),
    );
    check(&program, &common::notes::REGISTRY, COMMANDS).unwrap();
    let result = run(&with_token(&server, TOKEN), &program, "files done");
    assert!(result.stdout.starts_with("PATCH http"), "{result:?}");
    assert!(result.stdout.ends_with("\nDone\n"), "{result:?}");
    let requests = server.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].path, "/api/v1/notes/5");
    assert!(requests[0].header("authorization").is_some());
    assert_eq!(requests[1].header("authorization"), None);
    assert_eq!(server.last_target(), "/api/v1/notes");
}
