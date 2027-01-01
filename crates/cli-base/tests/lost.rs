//! An answer that did not come back: a change is never sent two times because
//! of a hint.
#![allow(clippy::unwrap_used)]

mod common;

use std::io::Write;
use std::time::Duration;

use cli_base::testkit::Fake;
use common::{Server, TOKEN, answer, good, json, refusal, run};

const CHANGE: &str = "files rename 1 --title x";
const LOOK: &str = "The change may have happened. Look if it is there before you run this command \
                    again. All commands: files commands";

fn computer() -> Fake {
    Fake::new()
        .variable("FILES_TOKEN", TOKEN)
        .limits(Duration::from_millis(300), 1000)
}

#[test]
fn a_change_with_a_lost_answer_is_not_sent_again() {
    let closed = Server::with(|_, _| {});
    let half = Server::with(|stream, _| {
        let _ = stream.write_all(b"HTTP/1.1 200 X\r\nContent-Length: 900\r\n\r\n{");
    });
    let silent = Server::with(|_, _| std::thread::sleep(Duration::from_secs(1)));
    for server in [&closed, &half, &silent] {
        let result = run(&computer(), &server.address, &format!("{CHANGE} --json"));
        assert_eq!(result.exit, 7, "{result:?}");
        let error = &json(&result.stderr)["error"];
        assert_eq!(error["code"], "answer_lost", "{error}");
        assert_eq!(error["hint"], LOOK);
        assert_eq!(server.requests().len(), 1);

        // A command that only reads can run again.
        let result = run(&computer(), &server.address, "files list");
        assert!(result.stderr.contains("(network_error)"), "{result:?}");
        assert!(result.stderr.ends_with("then try again\n"), "{result:?}");
    }
}

#[test]
fn a_change_that_was_not_sent_can_run_again() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let result = run(&computer(), &address, CHANGE);
    assert!(result.stderr.contains("(network_error)"), "{result:?}");
    assert!(result.stderr.ends_with("then try again\n"), "{result:?}");
}

#[test]
fn a_server_that_fails_can_have_made_the_change() {
    for (raw, unsure) in [
        (refusal(500, "internal", "Failed"), true),
        (refusal(503, "busy", "Busy"), true),
        (refusal(408, "timeout", "Slow"), true),
        (answer(502, "<html>"), true),
        (answer(303, ""), true),
        (answer(308, ""), false),
        (answer(200, "<html>"), true),
        (good(&format!("\"{}\"", "x".repeat(2000))), true),
        (refusal(409, "conflict", "No"), false),
        (refusal(429, "rate_limited", "Slow"), false),
        (answer(404, "<html>"), false),
    ] {
        let server = Server::new(vec![raw.clone()]);
        let result = run(&computer(), &server.address, CHANGE);
        assert_ne!(result.exit, 0, "{raw}");
        assert_eq!(result.stderr.contains(LOOK), unsure, "{raw}: {result:?}");
        let result = run(&computer(), &server.address, "files list");
        assert!(!result.stderr.contains(LOOK), "{raw}: {result:?}");
    }
}
