//! Answers that are large, deep or not as the registry says.
#![allow(clippy::unwrap_used)]

mod common;

use std::time::{Duration, Instant};

use agent_cli::{Paging, ToolCommand};
use cli_base::testkit::Fake;
use common::{Server, notes, run};

const fn paged(output: &'static str) -> ToolCommand {
    ToolCommand::new("list_notes").paging(Paging::Next {
        input: "cursor",
        output,
    })
}

/// The notes of `list-notes` for an answer with this cursor.
fn messages(cursor: &str) -> String {
    let data = format!(r#"{{"notes":[{{"id":1}}],"next_cursor":{cursor}}}"#);
    let server = Server::raw(&data);
    let program = notes(&server.address, &[paged("next_cursor")]);
    run(&Fake::new(), &program, "files list-notes").stderr
}

#[test]
fn a_cursor_is_never_changed_and_never_very_long() {
    for (cursor, want) in [
        ("4", "4"),
        ("-4", "-4"),
        ("18446744073709551615", "18446744073709551615"),
    ] {
        let text = messages(cursor);
        let equals = if want.starts_with('-') { "=" } else { " " };
        let want = format!("Next page: files list-notes --cursor{equals}{want}\n");
        assert!(text.ends_with(&want), "{text}");
    }
    let long = format!("\"{}\"", "x".repeat(4096));
    assert!(messages(&long).contains("Next page: files"));
    let longer = format!("\"{}\"", "x".repeat(4097));
    for cursor in ["18446744073709551616", "1.5", "1e3", "true", &longer] {
        let text = messages(cursor);
        assert!(text.ends_with("Use --json to read it\n"), "{text}");
        assert!(text.len() < 300);
    }
}

#[test]
fn a_note_does_not_repeat_a_long_text() {
    let long = "x".repeat(9000);
    let server = Server::raw(&format!(r#"{{"notes":[{{"id":1}}],"about":"{long}"}}"#));
    let program = notes(&server.address, &[]);
    let result = run(&Fake::new(), &program, "files list-notes");
    assert!(result.stderr.starts_with("Shown: 1, about: xxx"));
    assert!(result.stderr.len() < 600, "{}", result.stderr.len());
}

#[test]
fn a_view_that_fails_does_not_say_that_the_call_failed() {
    for data in [
        r#"{"a":1e999}"#.to_owned(),
        format!("{}{}", "[".repeat(200), "]".repeat(200)),
    ] {
        let server = Server::raw(&data);
        let program = notes(&server.address, &[]);
        let result = run(&Fake::new(), &program, "files list-notes");
        assert_eq!(result.exit, 1, "{result:?}");
        let start = "error: The call is done, but its answer cannot be shown: ";
        assert!(result.stderr.starts_with(start), "{result:?}");
        assert!(result.stderr.contains("(unreadable_answer)\n"));
        assert!(result.stderr.contains("do not run it again"));
        let result = run(&Fake::new(), &program, "files list-notes --json");
        assert_eq!((result.exit, result.stdout), (0, format!("{data}\n")));
    }
}

/// With a search of the whole answer for each name, this takes minutes.
#[test]
fn the_time_does_not_grow_with_the_square_of_the_fields() {
    let fields: Vec<String> = (0..20_000)
        .rev()
        .map(|i| format!("\"field_{i:05}\":\"text\""))
        .collect();
    let one = format!("{{{}}}", fields.join(","));
    for data in [one.clone(), format!("[{one}]")] {
        let server = Server::raw(&data);
        let program = notes(&server.address, &[]);
        let started = Instant::now();
        let result = run(&Fake::new(), &program, "files list-notes");
        assert_eq!(result.exit, 0);
        assert!(started.elapsed() < Duration::from_secs(5));
        let text = result.stdout.to_lowercase();
        let first = text.find("field_19999").unwrap();
        assert!(first < text.find("field_00000").unwrap(), "the order");
    }
}
