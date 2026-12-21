//! The Mailpit request: exact URL, headers and JSON; loopback-only base URL.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

mod support;

use mail_delivery::{InvalidInput, MailConfig, MailpitConfig, Provider};
use serde_json::json;
use support::{NAMESPACE, RECIPIENT, SENDER, TOKEN, headers, message, text_only};

#[test]
fn request_has_the_exact_url_headers_and_json() {
    let request = MailpitConfig::new("http://127.0.0.1:8025", SENDER, NAMESPACE)
        .unwrap()
        .prepare(&message())
        .unwrap();
    assert_eq!(request.endpoint(), "http://127.0.0.1:8025/api/v1/send");
    assert_eq!(request.provider(), Provider::Mailpit);
    assert_eq!(request.authorization(), None);
    assert_eq!(
        headers(&request),
        [
            ("content-type".to_owned(), "application/json".to_owned()),
            ("accept".to_owned(), "application/json".to_owned()),
        ]
    );
    let body: serde_json::Value = serde_json::from_slice(request.body()).unwrap();
    assert_eq!(
        body,
        json!({
            "From": { "Email": SENDER },
            "To": [{ "Email": RECIPIENT }],
            "Subject": "Sign in",
            "Text": "Private code 012345",
            "HTML": "<p>Private code 012345</p>",
        })
    );
}

#[test]
fn client_reference_matches_zeptomail_for_the_same_message() {
    let mailpit = MailpitConfig::new("http://localhost:8025", SENDER, NAMESPACE)
        .unwrap()
        .prepare(&message())
        .unwrap();
    let zeptomail = MailConfig::new(TOKEN, SENDER, NAMESPACE)
        .unwrap()
        .prepare(&message())
        .unwrap();
    assert_eq!(mailpit.client_reference(), zeptomail.client_reference());
}

#[test]
fn text_only_message_has_no_html_field() {
    let request = MailpitConfig::new("http://localhost:8025", SENDER, NAMESPACE)
        .unwrap()
        .prepare(&text_only())
        .unwrap();
    let body: serde_json::Value = serde_json::from_slice(request.body()).unwrap();
    assert!(body.get("HTML").is_none());
}

#[test]
fn every_loopback_form_and_a_base_path_are_accepted() {
    for (base, url) in [
        ("http://127.0.0.1:8025", "http://127.0.0.1:8025/api/v1/send"),
        (
            "http://127.0.0.1:8025/",
            "http://127.0.0.1:8025/api/v1/send",
        ),
        ("http://[::1]:8025", "http://[::1]:8025/api/v1/send"),
        ("http://localhost:8025", "http://localhost:8025/api/v1/send"),
        ("http://localhost", "http://localhost/api/v1/send"),
        (
            "https://localhost:8443",
            "https://localhost:8443/api/v1/send",
        ),
        (
            "http://localhost:8025/mailpit",
            "http://localhost:8025/mailpit/api/v1/send",
        ),
    ] {
        let config = MailpitConfig::new(base, SENDER, NAMESPACE).unwrap();
        assert_eq!(config.send_url(), url, "{base}");
    }
}

#[test]
fn a_host_that_is_not_loopback_is_refused() {
    for base in [
        "http://mailpit.example.com:8025",
        "https://mailpit.example.com",
        "http://10.0.0.5:8025",
        "http://0.0.0.0:8025",
        "http://127.0.0.2:8025",
        "http://localhost.example.com:8025",
        "http://127.0.0.1.nip.io:8025",
        "http://[::2]:8025",
        "http://user:pass@localhost:8025",
        "http://localhost@evil.example:8025",
        "http://LOCALHOST:8025",
        "http://localhost:8025?x=1",
        "http://localhost:8025#x",
        "http://localhost:0",
        "http://localhost:99999",
        "ftp://localhost:8025",
        "localhost:8025",
        "",
    ] {
        let result = MailpitConfig::new(base, SENDER, NAMESPACE);
        assert_eq!(result.err(), Some(InvalidInput::MailpitUrl), "{base}");
    }
}

#[test]
fn sender_and_namespace_are_checked() {
    assert_eq!(
        MailpitConfig::new("http://localhost:8025", "Not A Mailbox", NAMESPACE).err(),
        Some(InvalidInput::Sender)
    );
    assert_eq!(
        MailpitConfig::new("http://localhost:8025", SENDER, "Bad Namespace").err(),
        Some(InvalidInput::ApplicationNamespace)
    );
}

#[test]
fn debug_hides_the_sender() {
    let config = MailpitConfig::new("http://localhost:8025", SENDER, NAMESPACE).unwrap();
    let shown = format!("{config:?}");
    assert!(!shown.contains(SENDER), "{shown}");
    assert!(
        shown.contains("http://localhost:8025/api/v1/send"),
        "{shown}"
    );
}
