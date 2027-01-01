//! The neutral registry of `agent-surface` as a command line, with no more
//! information and then with some, over real HTTP.
#![allow(clippy::unwrap_used)]

mod common;

use agent_cli::ToolCommand;
use agent_cli::testkit::check;
use cli_base::testkit::Fake;
use common::{READ_ONLY, Server, TOKEN, TOO_MANY, items, json, run, surface, with_token};
use serde_json::json;

#[test]
fn a_registry_alone_is_a_good_command_line() {
    let server = Server::items();
    let program = items(&server.address, &[]);
    let commands = [ToolCommand::new("save_item")];
    check(&program, &surface::REGISTRY, &[]).unwrap();
    check(&program, &surface::REGISTRY, &commands).unwrap();

    let fake = with_token(&server, TOKEN);
    for (line, stdout, stderr) in [
        (
            "files list-items --limit 2 --tag tools",
            "ID  SLUG    TITLE   TAGS\n1   hammer  Hammer  tools\n2   saw     Saw     tools\n",
            "Shown: 2, limit: 2\n",
        ),
        (
            "files search-items --q saw",
            "ID  SLUG  TITLE  TAGS\n2   saw   Saw    tools\n",
            "Shown: 1, limit: 10\n",
        ),
        (
            "files get-item --id 1",
            "id: 1\nslug: hammer\ntitle: Hammer\ntags: tools\n",
            "",
        ),
        (
            "files get-item --id saw",
            "id: 2\nslug: saw\ntitle: Saw\ntags: tools\n",
            "",
        ),
        ("files list-tags", "tools\n", "Shown: 1\n"),
        (
            "files save-item --id 9 --slug plane --title Plane --tags a --tags 'b c'",
            "created: true\nitem.id: 9\nitem.slug: plane\nitem.title: Plane\nitem.tags: a, b c\n",
            "",
        ),
        (
            "files rename-item --id 9 --title 'Big plane'",
            "id: 9\nslug: plane\ntitle: Big plane\ntags: a, b c\n",
            "",
        ),
    ] {
        let result = run(&fake, &program, line);
        assert_eq!(result.exit, 0, "{line}: {}", result.stderr);
        assert_eq!(
            (&*result.stdout, &*result.stderr),
            (stdout, stderr),
            "{line}"
        );
    }
    let result = run(&fake, &program, "files get-item --id 9 --json");
    let want = r#"{"id":9,"slug":"plane","title":"Big plane","tags":["a","b c"]}"#;
    assert_eq!(result.stdout, format!("{want}\n"));
}

#[test]
fn the_commands_have_the_order_of_the_registry() {
    let program = items("https://files.example.com", &[]);
    let words: Vec<String> = program.entries().map(|e| e.words().join(" ")).collect();
    let want = [
        "list-items",
        "search-items",
        "get-item",
        "list-tags",
        "save-item",
        "rename-item",
        "login",
    ];
    assert_eq!(words[..7], want);
}

#[test]
fn each_error_has_its_code_and_its_exit_code() {
    let server = Server::items();
    let program = items(&server.address, &[]);
    let rename = "files rename-item --id 1 --title x";
    for (token, line, exit, code) in [
        (TOKEN, "files get-item --id nothing", 4, "not_found"),
        (TOKEN, "files rename-item --id 77 --title x", 4, "not_found"),
        ("files_OLDSECRETSECRETSECRET", rename, 3, "unauthorized"),
        (READ_ONLY, rename, 3, "forbidden"),
        (TOO_MANY, rename, 6, "rate_limited"),
        (TOKEN, "files list-items --limit x", 2, "usage_error"),
        (TOKEN, "files list-items --limit -1", 2, "usage_error"),
        (TOKEN, "files get-item", 2, "usage_error"),
        (TOKEN, "files get-item --id ..", 2, "usage_error"),
        (TOKEN, "files get-item --id ''", 2, "usage_error"),
        (
            TOKEN,
            "files --server http://127.0.0.1:1 list-tags",
            7,
            "network_error",
        ),
    ] {
        let fake = with_token(&server, token);
        let result = run(&fake, &program, &line.replacen("files", "files --json", 1));
        assert_eq!((result.exit, &*result.stdout), (exit, ""), "{line}");
        let error = &json(&result.stderr)["error"];
        assert_eq!(error["code"], code, "{line}");
        assert!(error["hint"].is_string(), "{line}");
    }
    let before = server.requests().len();
    let result = run(&Fake::new(), &program, rename);
    assert_eq!(result.exit, 3);
    assert!(result.stderr.contains("no_token"), "{}", result.stderr);
    assert_eq!(server.requests().len(), before, "nothing was sent");
}

#[test]
fn digits_are_an_id_and_all_else_is_a_slug() {
    let server = Server::items();
    let program = items(&server.address, &[]);
    for (given, target) in [
        ("1", "/api/v1/items/1"),
        ("saw", "/api/v1/items/saw"),
        ("+1", "/api/v1/items/%2B1"),
        (
            "99999999999999999999999",
            "/api/v1/items/99999999999999999999999",
        ),
    ] {
        run(
            &Fake::new(),
            &program,
            &format!("files get-item --id {given}"),
        );
        assert_eq!(server.last_target(), target);
    }
    let sent = server.requests().len();
    let result = run(&Fake::new(), &program, "files get-item --id 007");
    assert_eq!(result.exit, 2);
    assert!(
        result.stderr.ends_with("with the id 7, give 7\n"),
        "{result:?}"
    );
    assert_eq!(server.requests().len(), sent, "nothing was sent");
}

#[test]
fn a_missing_argument_shows_an_example() {
    let program = items("https://files.example.com", &[]);
    let result = run(&Fake::new(), &program, "files rename-item --id 1");
    assert_eq!(
        result.stderr,
        "error: Missing: --title <title> (usage_error)\n\
         Example: files rename-item --id 1 --title 'Big hammer'\n"
    );
    let result = run(&Fake::new(), &program, "files get-item --id .");
    let start = "error: --id needs a value that is not empty";
    assert!(result.stderr.starts_with(start), "{}", result.stderr);
}

#[test]
fn the_token_goes_only_to_a_tool_that_needs_it() {
    let server = Server::items();
    let program = items(&server.address, &[]);
    let fake = with_token(&server, TOKEN);
    run(&fake, &program, "files list-items");
    run(&fake, &program, "files rename-item --id 1 --title x");
    let requests = server.requests();
    assert_eq!(requests[0].header("authorization"), None);
    assert!(requests[1].header("authorization").is_some());
    for request in requests {
        assert_eq!(request.header("x-agent-surface"), Some("cli"));
    }
}

const COMMANDS: &[ToolCommand] = &[
    ToolCommand::new("list_items")
        .words("items list")
        .columns(&["title", "id"]),
    ToolCommand::new("search_items")
        .words("items search")
        .positional(&["q"])
        .rename(&[("q", "text")])
        .examples(&["files items search saw", "files items search saw --json"]),
    ToolCommand::new("get_item")
        .words("items get")
        .positional(&["id"])
        .rename(&[("id", "item")])
        .view(|data, _| cli_base::View::new(format!("It is {}", data["title"]))),
    ToolCommand::new("save_item")
        .words("items save")
        .positional(&["title", "tags"]),
];

#[test]
fn a_tool_command_changes_the_words_and_the_arguments() {
    let server = Server::items();
    let program = items(&server.address, COMMANDS).group("items", "Read and change the items");
    check(&program, &surface::REGISTRY, COMMANDS).unwrap();
    let fake = with_token(&server, TOKEN);
    for (line, want) in [
        ("files items list --limit 1", "TITLE   ID\nHammer  1\n"),
        ("files items get drill", "It is \"Drill\"\n"),
        (
            "files items search DRI",
            "ID  SLUG   TITLE  TAGS\n3   drill  Drill  tools\n",
        ),
    ] {
        assert_eq!(run(&fake, &program, line).stdout, want, "{line}");
    }
    run(
        &fake,
        &program,
        "files items save --id 5 --slug x Axe one two",
    );
    let want = json!({ "id": 5, "slug": "x", "title": "Axe", "tags": ["one", "two"] });
    assert_eq!(server.last_body(), want);
    let result = run(&fake, &program, "files items get ..");
    assert!(result.stderr.starts_with("error: <item> needs a value"));
    let help = run(&fake, &program, "files items search --help").stdout;
    assert!(help.contains("files items search saw --json"), "{help}");
}
