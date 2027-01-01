//! The rules for the token.
#![allow(clippy::unwrap_used)]

mod common;

use cli_base::testkit::{Fake, Run};
use common::{SHOWN, Server, TOKEN, answer_with, good, json, refusal, run};

/// No part of the secret after the 4 shown characters.
fn assert_hidden(run: &Run) {
    for text in [&run.stdout, &run.stderr] {
        assert!(!text.contains("SECRET"), "{run:?}");
    }
}

#[test]
fn the_variable_goes_to_the_default_server() {
    let server = Server::new(vec![good("{}")]);
    let fake = Fake::new().variable("FILES_TOKEN", TOKEN);
    let result = run(&fake, &server.address, "files rename 1 --title x");
    assert_eq!(result.exit, 0, "{result:?}");
    let request = &server.requests()[0];
    assert!(request.contains(&format!("Bearer {TOKEN}")), "{request}");
}

#[test]
fn the_variable_never_goes_to_another_server_of_the_flag() {
    let (default, other) = (Server::new(vec![good("{}")]), Server::new(vec![good("{}")]));
    let fake = Fake::new().variable("FILES_TOKEN", TOKEN);
    for command in ["rename 1 --title x", "status", "doctor", "list"] {
        let line = format!("files --server {} {command}", other.address);
        let result = run(&fake, &default.address, &line);
        assert_hidden(&result);
        if command.starts_with("rename") {
            assert_eq!(result.exit, 3);
            assert!(result.stderr.contains("(no_token)"), "{result:?}");
            assert!(result.stderr.contains("FILES_TOKEN is only for"));
            assert!(other.requests().is_empty(), "no call without a token");
        }
    }
    for request in other.requests() {
        assert!(
            !request.to_lowercase().contains("authorization"),
            "{request}"
        );
    }
}

#[test]
fn the_variable_goes_to_the_server_of_the_variable() {
    let (default, other) = (Server::new(vec![good("{}")]), Server::new(vec![good("{}")]));
    let fake = Fake::new()
        .variable("FILES_TOKEN", TOKEN)
        .variable("FILES_SERVER", &other.address);
    let same = format!("files --server {}/ rename 1 --title x", other.address);
    for line in ["files rename 1 --title x", same.as_str()] {
        assert_eq!(run(&fake, &default.address, line).exit, 0);
    }
    assert_eq!(other.requests().len(), 2);
    assert!(other.requests().iter().all(|r| r.contains(TOKEN)));
}

#[test]
fn the_keychain_has_one_token_for_each_server() {
    let (one, two) = (Server::new(vec![good("{}")]), Server::new(vec![good("{}")]));
    let fake = Fake::new().stdin(&format!("{TOKEN}\n"));
    let login = run(&fake, &one.address, "files login --with-token");
    assert_eq!(login.exit, 0, "{login:?}");
    assert_eq!(fake.saved_token(&one.address).as_deref(), Some(TOKEN));

    let other = format!("files --server {} rename 1 --title x", two.address);
    assert_eq!(run(&fake, &one.address, &other).exit, 3);
    assert!(two.requests().is_empty());

    assert_eq!(run(&fake, &one.address, "files rename 1 --title x").exit, 0);
    assert!(one.requests()[1].contains(TOKEN));

    let logout = run(&fake, &one.address, "files logout --json");
    assert_eq!(json(&logout.stdout)["removed"], true);
    assert_eq!(fake.saved_token(&one.address), None);
    let again = run(&fake, &one.address, "files logout --json");
    assert_eq!(
        (again.exit, json(&again.stdout)["removed"].clone()),
        (0, false.into())
    );
}

#[test]
fn a_command_without_need_sends_no_token() {
    let server = Server::new(vec![good("{}")]);
    let fake = Fake::new().variable("FILES_TOKEN", TOKEN);
    assert_eq!(run(&fake, &server.address, "files list").exit, 0);
    assert!(!server.requests()[0].contains(TOKEN));
}

#[test]
fn no_output_shows_the_token() {
    // A server that sends the token back in every place.
    let info = format!(r#"{{"name":"{TOKEN}","{TOKEN}":["{TOKEN}"],"scope":"write"}}"#);
    let server = Server::new(vec![good(&info)]);
    let refuses = Server::new(vec![refusal(401, TOKEN, &format!("bad {TOKEN}"))]);
    let moved = Server::new(vec![answer_with(
        302,
        &format!("Location: https://other.example/?t={TOKEN}\r\n"),
        "",
    )]);
    let fake = Fake::new()
        .variable("FILES_TOKEN", TOKEN)
        .hidden_answer(TOKEN)
        .terminal(200);
    for line in [
        "login --with-token",
        "status",
        "doctor",
        "rename 1 --title x --dry-run",
        "logout",
    ] {
        for more in ["", " --debug", " --json", " --json --debug"] {
            for server in [&server, &refuses, &moved] {
                let result = run(&fake, &server.address, &format!("files {line}{more}"));
                assert_hidden(&result);
            }
        }
    }
    let status = run(&fake, &server.address, "files status --debug");
    assert!(status.stdout.contains(SHOWN));
    assert!(
        status.stderr.contains(&format!("(token {SHOWN})")),
        "{status:?}"
    );
}

/// Without the characters that nobody sees, the token is there in one piece.
#[test]
fn a_token_with_invisible_characters_in_it_is_hidden() {
    for between in [
        "\u{7}",
        "\u{1b}",
        "\u{200b}",
        "\u{200d}",
        "\u{fe0f}",
        "\u{e0041}",
    ] {
        let parts: Vec<String> = TOKEN.chars().map(String::from).collect();
        let hidden = parts.join(between);
        let info = serde_json::json!({ "name": hidden, hidden.as_str(): [hidden] });
        let refuses = Server::new(vec![refusal(401, &hidden, &format!("bad {hidden}"))]);
        let knows = Server::new(vec![good(&info.to_string())]);
        let fake = Fake::new().variable("FILES_TOKEN", TOKEN);
        for (line, server) in [
            ("status", &refuses),
            ("status", &knows),
            ("doctor", &refuses),
            ("rename 1 --title x", &refuses),
        ] {
            for more in ["", " --json", " --debug"] {
                let result = run(&fake, &server.address, &format!("files {line}{more}"));
                for text in [&result.stdout, &result.stderr] {
                    let seen = text.replace(between, "");
                    assert!(!seen.contains("SECRET"), "{between:?} {line}{more}: {text}");
                }
            }
        }
    }
}

#[test]
fn a_password_in_the_address_of_the_server_is_not_repeated() {
    for address in [
        "https://me:PASSWORD@files.example",
        "https://me:PASSWORD@bad host",
    ] {
        let fake = Fake::new().variable("FILES_SERVER", address);
        let result = run(&fake, "https://files.example.com", "files status");
        assert_eq!(result.exit, 2, "{result:?}");
        assert!(result.stderr.contains("FILES_SERVER"), "{result:?}");
        assert!(!result.stderr.contains("PASSWORD"), "{result:?}");
    }
}

#[test]
fn a_token_in_the_wrong_place_is_not_repeated() {
    let fake = Fake::new();
    for line in [
        format!("files login {TOKEN}"),
        format!("files login --token {TOKEN}"),
        format!("files login --token={TOKEN}"),
        format!("files {TOKEN}"),
        format!("files --server {TOKEN} status"),
        format!("files --server https://a.example/?t={TOKEN} status"),
    ] {
        for more in ["", " --json"] {
            let result = run(&fake, "https://files.example.com", &format!("{line}{more}"));
            assert_eq!(result.exit, 2, "{line}");
            assert_hidden(&result);
        }
    }
}

#[test]
fn login_asks_with_hidden_input_only_in_a_terminal() {
    let server = Server::new(vec![good(r#"{"scope":"write"}"#)]);
    let fake = Fake::new()
        .terminal(80)
        .hidden_answer(&format!(" {TOKEN} "));
    let result = run(&fake, &server.address, "files login");
    assert_eq!(result.exit, 0, "{result:?}");
    assert!(result.stdout.contains("scope: write"));
    assert_eq!(fake.saved_token(&server.address).as_deref(), Some(TOKEN));

    for (fake, line) in [
        (Fake::new().hidden_answer(TOKEN), "files login"),
        (fake, "files login --no-input"),
    ] {
        let result = run(&fake, &server.address, line);
        assert_eq!(result.exit, 2);
        assert!(
            result
                .stderr
                .ends_with("Run: files login --with-token < token.txt\n")
        );
    }
}

#[test]
fn a_refused_or_wrong_token_is_not_saved() {
    let server = Server::new(vec![refusal(401, "unauthorized", "Unknown token")]);
    let fake = Fake::new().stdin(TOKEN);
    assert_eq!(
        run(&fake, &server.address, "files login --with-token").exit,
        3
    );
    let wrong = Fake::new().stdin("SECRET");
    let result = run(&wrong, &server.address, "files login --with-token");
    assert_eq!(result.exit, 2);
    assert_hidden(&result);
    for fake in [fake, wrong] {
        assert_eq!(fake.saved_token(&server.address), None);
    }
}

#[test]
fn a_machine_with_no_keychain_uses_the_variable() {
    let server = Server::new(vec![good("{}")]);
    let fake = Fake::new().no_keychain();
    let result = run(&fake, &server.address, "files rename 1 --title x");
    assert_eq!(result.exit, 1);
    assert!(
        result.stderr.ends_with("set the variable FILES_TOKEN\n"),
        "{result:?}"
    );
    let fake = fake.variable("FILES_TOKEN", TOKEN);
    assert_eq!(
        run(&fake, &server.address, "files rename 1 --title x").exit,
        0
    );
}

#[test]
fn plain_http_is_only_for_this_computer() {
    let fake = Fake::new().variable("FILES_TOKEN", TOKEN);
    for server in ["http://files.example", "http://127.0.0.1.files.example"] {
        let by_flag = run(
            &fake,
            "https://files.example",
            &format!("files --server {server} status"),
        );
        let variable = fake.clone().variable("FILES_SERVER", server);
        let by_variable = run(&variable, "https://files.example", "files status");
        for result in [by_flag, by_variable] {
            assert_eq!(result.exit, 2);
            assert!(result.stderr.contains("plain http is only for localhost"));
        }
    }
}
