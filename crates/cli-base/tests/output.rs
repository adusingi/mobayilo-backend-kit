//! Where the output goes, and what reaches a terminal.
#![allow(clippy::unwrap_used)]

mod common;

use std::io::ErrorKind;

use cli_base::testkit::Fake;
use common::{Server, good, json, refusal, run};

/// Text that would change a terminal: ESC, BEL, DEL, a C1 character, a
/// direction mark and a line feed.
const BAD: &str = "a\u{1b}[31m\u{7}\u{7f}\u{9b}2J\u{202e}b\nc";

fn bad_list() -> String {
    let title = serde_json::to_string(BAD).unwrap();
    good(&format!(
        r#"{{"files":[{{"id":"1","title":{title},"link":"https://f.example/1"}}],"total":1}}"#
    ))
}

fn is_dangerous(c: char) -> bool {
    (c.is_control() && c != '\n') || ('\u{202a}'..='\u{202e}').contains(&c)
}

#[test]
fn people_get_plain_text() {
    let server = Server::new(vec![bad_list()]);
    let result = run(&Fake::new(), &server.address, "files list");
    assert_eq!(
        result.stdout,
        "ID  TITLE       LINK\n1   a[31m2Jb c  https://f.example/1\n"
    );
    assert_eq!(result.stderr, "Total: 1\n");
}

#[test]
fn json_is_the_same_value_with_no_dangerous_character() {
    let server = Server::new(vec![bad_list()]);
    let result = run(
        &Fake::new().terminal(20),
        &server.address,
        "files list --json",
    );
    assert!(!result.stdout.contains(is_dangerous), "{:?}", result.stdout);
    assert!(
        result.stdout.contains("\\u009b2J\\u202e"),
        "{:?}",
        result.stdout
    );
    assert_eq!(json(&result.stdout)["files"][0]["title"], BAD);
    assert_eq!(result.stderr, "");
}

#[test]
fn json_keeps_the_text_of_the_server() {
    let data = r#"{"z": 1.0,  "a":1180591620717411303424,"é":null}"#;
    let server = Server::new(vec![good(data), good("null")]);
    let result = run(&Fake::new(), &server.address, "files list --json");
    assert_eq!(result.stdout, format!("{data}\n"));
    let result = run(&Fake::new(), &server.address, "files list --json");
    assert_eq!((result.exit, result.stdout.as_str()), (0, "null\n"));
}

#[test]
fn errors_of_the_server_are_plain_text_too() {
    let server = Server::new(vec![refusal(404, BAD, BAD)]);
    for line in ["files list", "files list --json", "files list --debug"] {
        let result = run(&Fake::new(), &server.address, line);
        assert_eq!(result.exit, 4);
        assert!(!result.stderr.contains(is_dangerous), "{:?}", result.stderr);
    }
    let result = run(&Fake::new(), &server.address, "files list --json");
    assert_eq!(json(&result.stderr)["error"]["message"], "a[31m2Jb c");
}

#[test]
fn text_is_cut_only_in_a_terminal_and_never_a_link() {
    let (title, link) = (
        "t".repeat(80),
        format!("https://f.example/{}", "a".repeat(60)),
    );
    let server = Server::new(vec![good(&format!(
        r#"{{"files":[{{"id":"1","title":"{title}","link":"{link}"}}],"total":1}}"#
    ))]);
    let pipe = run(&Fake::new(), &server.address, "files list");
    assert!(pipe.stdout.contains(&title) && pipe.stdout.contains(&link));
    let terminal = run(&Fake::new().terminal(60), &server.address, "files list");
    assert!(terminal.stdout.contains('…') && terminal.stdout.contains(&link));
}

#[test]
fn quiet_has_no_notes() {
    let server = Server::new(vec![bad_list()]);
    let fake = Fake::new().terminal(80);
    let result = run(&fake, &server.address, "files list --quiet");
    assert_eq!(result.stderr, "");
    assert!(!result.stdout.is_empty());
}

#[test]
fn the_working_line_is_only_in_a_terminal_and_goes_away() {
    let server = Server::new(vec![bad_list()]);
    let calling = "Calling 127.0.0.1...\r\x1b[2K";
    let terminal = Fake::new().terminal(80);
    let result = run(&terminal, &server.address, "files list");
    assert_eq!(result.stderr, format!("{calling}Total: 1\n"));
    assert!(!result.stdout.contains("Calling"));
    let dumb = terminal.variable("TERM", "dumb");
    for fake in [dumb, Fake::new()] {
        assert_eq!(
            run(&fake, &server.address, "files list").stderr,
            "Total: 1\n"
        );
    }
}

#[test]
fn colour_is_only_for_a_terminal_that_wants_it() {
    let terminal = Fake::new().terminal(80);
    let has_colour = |fake: &Fake, line: &str| {
        let result = run(fake, "https://files.example.com", line);
        assert!(result.stderr.contains("error"), "the word is always there");
        result.stderr.contains('\x1b')
    };
    assert!(has_colour(&terminal, "files nothing"));
    assert!(!has_colour(&Fake::new(), "files nothing"));
    assert!(!has_colour(&terminal, "files nothing --no-color"));
    assert!(!has_colour(&terminal, "files nothing --json"));
    assert!(!has_colour(
        &terminal.clone().variable("NO_COLOR", "1"),
        "files nothing"
    ));
    assert!(!has_colour(
        &terminal.clone().variable("TERM", "dumb"),
        "files nothing"
    ));
    let help = |fake: &Fake| run(fake, "https://files.example.com", "files --help").stdout;
    assert!(help(&terminal).contains('\x1b') && !help(&Fake::new()).contains('\x1b'));
}

#[test]
fn a_full_disk_is_an_error_and_a_closed_pipe_is_not() {
    let server = Server::new(vec![bad_list()]);
    for (kind, exit) in [(ErrorKind::StorageFull, 1), (ErrorKind::BrokenPipe, 0)] {
        let fake = Fake::new().write_error(kind);
        for line in [
            "files list",
            "files list --json",
            "files --help",
            "files commands",
        ] {
            assert_eq!(
                run(&fake, &server.address, line).exit,
                exit,
                "{kind:?} {line}"
            );
        }
    }
}

#[test]
fn a_lost_message_is_exit_1() {
    let server = Server::new(vec![bad_list()]);
    let fake = Fake::new().message_error(ErrorKind::StorageFull);
    let result = run(&fake, &server.address, "files list");
    assert_eq!(result.exit, 1);
    assert!(!result.stdout.is_empty(), "the data is there");
    assert_eq!(run(&fake, &server.address, "files list --quiet").exit, 0);
}

#[test]
fn a_title_with_emoji_does_not_stop_a_list() {
    let title = "\u{2764}\u{fe0f}".repeat(20);
    let server = Server::new(vec![good(&format!(
        r#"{{"files":[{{"id":"1","title":"{title}","link":"https://f.example/1"}}],"total":1}}"#
    ))]);
    let result = run(&Fake::new().terminal(40), &server.address, "files list");
    assert_eq!(result.exit, 0, "{result:?}");
    assert!(
        result.stdout.contains("…  https://f.example/1"),
        "{result:?}"
    );
}

#[test]
fn a_long_message_of_the_server_is_cut() {
    let server = Server::new(vec![refusal(400, &"c".repeat(9000), &"m".repeat(9000))]);
    for line in ["files list", "files list --json"] {
        let result = run(&Fake::new(), &server.address, line);
        assert_eq!(result.exit, 5);
        assert!(result.stderr.len() < 1300, "{}", result.stderr.len());
        assert!(result.stderr.contains("mmm…"), "{}", result.stderr);
    }
}
