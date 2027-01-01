//! The repair for a token that the server refused.
#![allow(clippy::unwrap_used)]

mod common;

use cli_base::testkit::Fake;
use common::{Server, TOKEN, answer_with, json, refusal, run};

const CHANGE: &str = "files rename 1 --title x";

fn forbidden(challenge: &str) -> Server {
    let body = r#"{"success":false,"error":{"code":"forbidden","message":"Not allowed"}}"#;
    let header = format!("WWW-Authenticate: {challenge}\r\n");
    Server::new(vec![answer_with(403, &header, body)])
}

#[test]
fn the_repair_is_for_the_place_of_the_token() {
    let server = Server::new(vec![refusal(401, "unauthorized", "Unknown token")]);
    let page = format!("Make a token at {}/settings/tokens, then", server.address);
    let variable = Fake::new().variable("FILES_TOKEN", TOKEN);
    let keychain = Fake::new().token(&server.address, TOKEN);
    for (fake, want) in [
        (&variable, "put it in the variable FILES_TOKEN"),
        (&keychain, "run: files login"),
    ] {
        for line in [CHANGE, "files status", "files doctor"] {
            let result = run(fake, &server.address, line);
            assert_eq!(result.exit, 3);
            let want = format!("\n{page} {want}\n");
            assert!(result.stderr.ends_with(&want), "{line}: {result:?}");
        }
    }
    // The same for a text that is not a token.
    let wrong = Fake::new().variable("FILES_TOKEN", "nothing");
    let result = run(&wrong, &server.address, CHANGE);
    assert!(result.stderr.contains("(invalid_token)"), "{result:?}");
    assert!(result.stderr.ends_with("in the variable FILES_TOKEN\n"));
}

#[test]
fn a_missing_permission_has_its_name() {
    let fake = Fake::new().variable("FILES_TOKEN", TOKEN);
    for (challenge, want) in [
        (
            r#"Bearer error="insufficient_scope", scope="write""#,
            "The token needs the permission \"write\". Make a token that has it at ",
        ),
        (
            r#"Bearer realm="a, scope=no", scope=write, error=insufficient_scope"#,
            "The token needs the permission \"write\". Make a token that has it at ",
        ),
        (
            r#"Bearer error="insufficient_scope""#,
            "The token does not have the permission for this. Make a token that has it at ",
        ),
    ] {
        let server = forbidden(challenge);
        let result = run(&fake, &server.address, &format!("{CHANGE} --json"));
        let hint = json(&result.stderr)["error"]["hint"].clone();
        let hint = hint.as_str().unwrap();
        assert!(hint.starts_with(want), "{hint}");
        assert!(hint.ends_with("in the variable FILES_TOKEN"), "{hint}");
        let status = run(&fake, &server.address, "files status");
        assert!(status.stdout.contains("no permission"), "{status:?}");
        assert!(!status.stdout.contains("refused"), "{status:?}");
    }
    // With a 401 the token itself is bad, whatever the header says.
    let body = r#"{"success":false,"error":{"code":"unauthorized","message":"Unknown"}}"#;
    let header = "WWW-Authenticate: Bearer error=\"insufficient_scope\", scope=\"write\"\r\n";
    let server = Server::new(vec![answer_with(401, header, body)]);
    let status = run(&fake, &server.address, "files status");
    assert!(status.stdout.contains("refused"), "{status:?}");
    // Another 403 says nothing about a permission.
    let server = forbidden(r#"Bearer error="invalid_token", scope="write""#);
    let result = run(&fake, &server.address, CHANGE);
    assert!(!result.stderr.contains("permission"), "{result:?}");
}

#[test]
fn the_name_of_a_permission_is_text_of_a_server() {
    let fake = Fake::new().variable("FILES_TOKEN", TOKEN);
    for scope in [TOKEN.to_owned(), "x".repeat(5000)] {
        let server = forbidden(&format!(
            r#"Bearer error="insufficient_scope", scope="{scope}""#
        ));
        for line in [CHANGE, "files doctor", "files doctor --json"] {
            let result = run(&fake, &server.address, line);
            let text = format!("{}{}", result.stdout, result.stderr);
            assert!(text.contains("needs the permission"), "{line}: {text}");
            assert!(!text.contains("SECRET"), "{line}: {text}");
            assert!(text.len() < 3000, "{line}: {text}");
        }
    }
}
