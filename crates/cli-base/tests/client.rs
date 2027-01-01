//! One call to the server: the envelope, the limits, and no redirect.
#![allow(clippy::unwrap_used)]

mod common;

use std::io::Write;
use std::time::{Duration, Instant};

use cli_base::testkit::Fake;
use common::{Server, TOKEN, answer, answer_with, good, json, refusal, run};

#[test]
fn a_call_says_who_calls() {
    let server = Server::new(vec![good("{}")]);
    let fake = Fake::new().variable("FILES_TOKEN", TOKEN);
    run(&fake, &server.address, "files rename 1 --title castle");
    let request = server.requests()[0].to_lowercase();
    assert!(request.starts_with("patch /api/v1/files/1 http/1.1"));
    assert!(request.contains("x-agent-surface: cli"));
    assert!(request.contains("user-agent: files/1.2.3"));
    assert!(request.ends_with(r#"{"title":"castle"}"#));
}

#[test]
fn a_refusal_gives_its_code_and_exit_code() {
    for (status, exit) in [
        (400, 5),
        (401, 3),
        (403, 3),
        (404, 4),
        (409, 5),
        (429, 6),
        (500, 7),
    ] {
        let server = Server::new(vec![refusal(status, "some_code", "Some message")]);
        let result = run(&Fake::new(), &server.address, "files list --json");
        assert_eq!(result.exit, exit, "{status}");
        assert_eq!(result.stdout, "");
        let error = &json(&result.stderr)["error"];
        assert_eq!(error["code"], "some_code");
        assert_eq!(error["message"], "Some message");
        assert_eq!(error["status"], status);
        assert!(
            error["hint"].is_string(),
            "{status}: every error has a hint"
        );
        let text = run(&Fake::new(), &server.address, "files list").stderr;
        assert!(
            text.starts_with("error: Some message (some_code)\n"),
            "{text}"
        );
        assert_eq!(text.lines().count(), 2);
    }
}

#[test]
fn the_rate_limit_says_how_long_to_wait() {
    let body = r#"{"success":false,"error":{"code":"rate_limited","message":"Slow"}}"#;
    let server = Server::new(vec![answer_with(429, "Retry-After: 30\r\n", body)]);
    let result = run(&Fake::new(), &server.address, "files list");
    assert!(result.stderr.ends_with("Wait 30 seconds, then try again\n"));
}

#[test]
fn a_redirect_is_not_followed() {
    let other = Server::new(vec![good("{}")]);
    for status in [301, 302, 307, 308] {
        let location = format!("Location: {}/x\r\n", other.address);
        let server = Server::new(vec![answer_with(status, &location, "")]);
        let fake = Fake::new().variable("FILES_TOKEN", TOKEN);
        let result = run(&fake, &server.address, "files rename 1 --title x");
        assert_eq!(result.exit, 7);
        assert!(result.stderr.contains("redirect"), "{result:?}");
    }
    assert!(other.requests().is_empty());
}

#[test]
fn another_answer_is_a_problem_of_the_server() {
    for body in [
        answer(200, "<html>"),
        answer(404, "<html>"),
        answer(200, r#"{"data":{}}"#),
        answer(200, r#"{"success":false,"data":{}}"#),
        answer(200, r#"{"success":true}"#),
    ] {
        let server = Server::new(vec![body.clone()]);
        let result = run(&Fake::new(), &server.address, "files list");
        assert_eq!(result.exit, 7, "{body}");
        assert!(result.stderr.contains("(unexpected_answer)"), "{result:?}");
    }
}

#[test]
fn a_server_that_is_not_there_is_exit_7() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    for command in ["list", "status", "doctor"] {
        let result = run(&Fake::new(), &address, &format!("files {command}"));
        assert_eq!(result.exit, 7, "{command}");
        assert!(
            result.stderr.contains(&format!("Cannot reach {address}")),
            "{result:?}"
        );
    }
}

#[test]
fn a_call_has_a_time_limit_and_a_size_limit() {
    let limits = |fake: Fake| fake.limits(Duration::from_millis(300), 1000);
    let silent = Server::with(|_, _| std::thread::sleep(Duration::from_secs(5)));
    // One byte at a time: each read is quick, the whole answer is not.
    let slow = Server::with(|stream, _| {
        let _ = stream.write_all(b"HTTP/1.1 200 X\r\nContent-Length: 900\r\n\r\n");
        for _ in 0..900 {
            std::thread::sleep(Duration::from_millis(20));
            if stream.write_all(b" ").is_err() {
                return;
            }
        }
    });
    for server in [silent, slow] {
        let started = Instant::now();
        let result = run(&limits(Fake::new()), &server.address, "files list");
        assert_eq!(result.exit, 7, "{result:?}");
        assert!(started.elapsed() < Duration::from_secs(3));
    }
    let large = Server::new(vec![good(&format!("\"{}\"", "x".repeat(2000)))]);
    let result = run(&limits(Fake::new()), &large.address, "files list");
    assert!(result.stderr.contains("(answer_too_large)"), "{result:?}");
    assert_eq!(result.exit, 7);
}

#[test]
fn a_proxy_gets_no_token_and_no_local_call() {
    let proxy = Server::new(vec![answer(502, "")]);
    let fake = Fake::new()
        .variable("FILES_TOKEN", TOKEN)
        .variable("HTTP_PROXY", &proxy.address)
        .variable("HTTPS_PROXY", &proxy.address);
    let server = Server::new(vec![good("{}")]);
    assert_eq!(
        run(&fake, &server.address, "files rename 1 --title x").exit,
        0
    );
    assert!(proxy.requests().is_empty(), "a local call has no proxy");

    let result = run(&fake, "https://files.invalid", "files rename 1 --title x");
    assert_eq!(result.exit, 7);
    assert!(proxy.requests()[0].starts_with("CONNECT files.invalid:443"));
    assert!(!proxy.requests()[0].contains(TOKEN));
}

#[test]
fn a_host_in_no_proxy_is_called_directly() {
    let proxy = Server::new(vec![answer(502, "")]);
    // Nobody listens here, so the direct call fails at once.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("https://{}", listener.local_addr().unwrap());
    drop(listener);
    let fake = Fake::new().variable("HTTPS_PROXY", &proxy.address);
    assert_eq!(run(&fake, &address, "files list").exit, 7);
    assert_eq!(proxy.requests().len(), 1, "without NO_PROXY");
    let fake = fake.variable("NO_PROXY", "127.0.0.1");
    assert_eq!(run(&fake, &address, "files list").exit, 7);
    assert_eq!(proxy.requests().len(), 1, "with NO_PROXY");
}

/// The HTTP client can read the proxy of the process by itself. This test runs
/// a call again in a process with such a proxy, which does not exist.
#[test]
fn the_proxy_of_the_process_is_not_read() {
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "a_call_says_who_calls"])
        .env("HTTP_PROXY", "http://127.0.0.1:9")
        .env("http_proxy", "http://127.0.0.1:9")
        .env("ALL_PROXY", "http://127.0.0.1:9")
        .status()
        .unwrap();
    assert!(status.success());
}
