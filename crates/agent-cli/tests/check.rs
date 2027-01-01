//! `testkit::check` finds each mistake of a product, and a tool with a
//! mistake has no command.
#![allow(clippy::unwrap_used)]

mod common;

use agent_cli::testkit::check;
use agent_cli::{Paging, ToolCommand, add_tools};
use agent_surface::{Effects, Method, Registry, Rest, Tool, ToolDef, ToolError};
use cli_base::testkit::Fake;
use cli_base::{Entry, Program};
use common::notes::{REGISTRY, UpdateInput, UpdateNote};
use common::{app, notes, run};

const SERVER: &str = "https://files.example.com";

const fn tool(name: &'static str) -> ToolCommand {
    ToolCommand::new(name)
}

/// The mistake is found, and it leaves the tool out of the program.
fn mistake(commands: &[ToolCommand], want: &str) {
    let program = notes(SERVER, commands);
    let problems = check(&program, &REGISTRY, commands).unwrap_err();
    assert!(problems.contains(want), "{want}: {problems}");
    let own = program.entries().filter(|e| {
        let line = e.examples().first();
        line.is_some_and(|line| line.contains("note"))
    });
    let bad = commands.iter().filter(|c| want.starts_with(&name(c)));
    let missing = bad.filter(|c| REGISTRY.tool(&name(c)).is_some()).count();
    assert_eq!(own.count(), REGISTRY.tools.len() - missing, "{want}");
}

/// The name of the tool, from the `Debug` form: the field is not public.
fn name(command: &ToolCommand) -> String {
    let text = format!("{command:?}");
    text.split('"').nth(1).unwrap().to_owned()
}

#[test]
fn a_wrong_name_is_found() {
    mistake(&[tool("list_note")], "list_note: there is no tool");
    let twice = [tool("get_note"), tool("get_note").words("notes get")];
    let problems = check(&notes(SERVER, &twice), &REGISTRY, &twice).unwrap_err();
    assert!(problems.contains("get_note: it has two ToolCommands"));
    for (command, want) in [
        (
            tool("get_note").positional(&["ids"]),
            "no input field `ids`",
        ),
        (tool("get_note").rename(&[("x", "y")]), "no input field `x`"),
        (tool("get_note").clear(&["z"]), "no input field `z`"),
        (
            tool("get_note").question("Get {it}?"),
            "no input field `it`",
        ),
        (
            tool("get_note").paging(Paging::Next {
                input: "after",
                output: "x",
            }),
            "no input field `after`",
        ),
    ] {
        mistake(&[command], &format!("get_note: it has {want}"));
    }
}

#[test]
fn a_clash_of_words_is_found() {
    for words in ["login", "status now", "help", "notes help"] {
        let want = format!("get_note: `{words}` is a command of every program");
        mistake(&[tool("get_note").words(words)], &want);
    }
    for (one, other) in [("notes get", "notes get"), ("notes", "notes find")] {
        let both = [tool("get_note").words(one), tool("find_notes").words(other)];
        let program = notes(SERVER, &both);
        let problems = check(&program, &REGISTRY, &both).unwrap_err();
        for (tool, clash) in [("get_note", other), ("find_notes", one)] {
            let want = format!("{tool}: its words clash with the command `{clash}`");
            assert!(problems.contains(&want), "{want}: {problems}");
        }
        assert_eq!(run(&Fake::new(), &program, &format!("files {one}")).exit, 2);
    }
    mistake(
        &[tool("get_note").words("Get")],
        "get_note: `Get` is not a word",
    );
    mistake(&[tool("get_note").words("")], "get_note: `` is not a word");
    // A command by hand with the same words is found by the check of cli-base.
    let hand = Entry::new("get-note", "Get it", |_, _| Ok(()))
        .reads()
        .needs_token(false)
        .output(serde_json::json!({}))
        .example("files get-note");
    let problems = check(&notes(SERVER, &[]).command(hand), &REGISTRY, &[]).unwrap_err();
    assert!(
        problems.contains("two commands have these words"),
        "{problems}"
    );
}

#[test]
fn a_clash_of_flags_is_found() {
    for flag in ["json", "server", "help", "version", "dry-run", "yes"] {
        let names: &'static [(&str, &str)] = Box::leak(Box::new([("id", flag)]));
        let want = format!("get_note: --{flag} is a flag of every command");
        mistake(&[tool("get_note").rename(names)], &want);
    }
    for (command, want) in [
        (
            tool("find_notes").rename(&[("q", "offset")]),
            "find_notes: two fields have the name `offset`",
        ),
        (
            tool("find_notes").rename(&[("q", "--q")]),
            "find_notes: `--q` is not a name",
        ),
        (
            tool("write_note").rename(&[("title", "clear-tags")]),
            "write_note: two fields have the name `clear-tags`",
        ),
    ] {
        mistake(&[command], want);
    }
}

#[test]
fn a_field_that_cannot_do_it_is_found() {
    let next = |input| Paging::Next {
        input,
        output: "next_cursor",
    };
    let offset = |input| Paging::Offset {
        input,
        total: "total",
    };
    for (command, want) in [
        (
            tool("write_note").clear(&["title"]),
            "write_note: the field `title` cannot be null",
        ),
        (
            tool("list_notes").clear(&["query"]),
            "list_notes: the field `query` cannot be null",
        ),
        (
            tool("list_notes").paging(next("state")),
            "list_notes: the field `state` cannot ask for a page",
        ),
        (
            tool("list_notes").paging(offset("query")),
            "list_notes: the field `query` cannot ask for a page",
        ),
        (
            tool("get_note").paging(next("id")),
            "get_note: the field `id` cannot ask for a page",
        ),
        (
            tool("write_note").positional(&["level", "title"]),
            "write_note: the positional field `level` must be the last one",
        ),
        (
            tool("write_note").positional(&["tags", "title"]),
            "write_note: the positional field `tags` must be the last one",
        ),
    ] {
        mistake(&[command], want);
    }
}

#[test]
fn a_field_that_the_answer_does_not_have_is_found() {
    for (command, want) in [
        (
            tool("list_notes").columns(&["id", "owner.nam"]),
            "list_notes: no list in the answer has the field `owner.nam`",
        ),
        (
            tool("list_notes").columns(&["total"]),
            "list_notes: no list in the answer has the field `total`",
        ),
        (
            tool("list_notes").paging(Paging::Next {
                input: "cursor",
                output: "cursor",
            }),
            "list_notes: the answer has no field `cursor`",
        ),
    ] {
        let commands = [command];
        let problems = check(&notes(SERVER, &commands), &REGISTRY, &commands).unwrap_err();
        assert!(problems.contains(want), "{want}: {problems}");
    }
}

#[test]
fn an_example_belongs_to_its_own_tool() {
    for (line, want) in [
        ("files find-notes --q x", "is the command find-notes"),
        ("files get-note --ids 1", "does not parse"),
    ] {
        let lines: &'static [&str] = Box::leak(Box::new([line]));
        let commands = [tool("get_note").examples(lines)];
        let problems = check(&notes(SERVER, &commands), &REGISTRY, &commands).unwrap_err();
        assert!(problems.contains(want), "{want}: {problems}");
    }
}

#[test]
fn a_program_without_the_tools_is_found() {
    let problems = check(&Program::new(app(SERVER)), &REGISTRY, &[]).unwrap_err();
    assert!(problems.contains("get_note: the program has no command `get-note`"));
}

/// A tool with the name of a command that every program has.
struct Serve;
impl Tool<common::notes::Board> for Serve {
    const NAME: &'static str = "status";
    const TITLE: &'static str = "Serve";
    const DESCRIPTION: &'static str = "Serve.";
    const ACCESS: agent_surface::Access = agent_surface::Access::Public;
    const REST: Rest = Rest::body(Method::Post, "/api/v1/serve", &[]);
    const EFFECTS: Effects = Effects::WRITE;
    const TAGS: &'static [&'static str] = &["x"];
    const EXAMPLE: &'static str = "{}";
    type Input = UpdateInput;
    type Output = ();
    async fn call(_: &common::notes::Board, _: UpdateInput) -> Result<(), ToolError> {
        Ok(())
    }
}

#[test]
fn a_tool_never_takes_the_place_of_a_built_in_command() {
    static TOOLS: [ToolDef<common::notes::Board>; 2] =
        [ToolDef::of::<Serve>(), ToolDef::of::<UpdateNote>()];
    let registry = Registry::new(REGISTRY.service, &TOOLS);
    let program = add_tools(Program::new(app(SERVER)), &registry, &[]);
    let problems = check(&program, &registry, &[]).unwrap_err();
    let want = "status: `status` is a command of every program";
    assert!(problems.contains(want), "{problems}");
    let status = run(&Fake::new(), &program, "files status --help").stdout;
    assert!(!status.contains("Serve"), "{status}");
}
