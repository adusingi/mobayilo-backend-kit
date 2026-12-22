//! The optional sender display name: `EMAIL_FROM_NAME`, the JSON of both
//! providers, and the refusal of control characters, line breaks and long
//! names.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

mod support;

use mail_delivery::{
    Deployment, EMAIL_FROM_NAME_VAR, InvalidInput, MAX_MESSAGE_BYTES, MAX_SENDER_NAME_BYTES,
    MailConfig, MailTransport, MailpitConfig, Message, PreparedRequest,
};
use serde_json::{Value, json};
use support::{NAMESPACE, RECIPIENT, SENDER, TOKEN, message, vars};

const NAME: &str = "Example Support";

fn body(request: &PreparedRequest) -> Value {
    serde_json::from_slice(request.body()).unwrap()
}

fn zeptomail() -> MailConfig {
    MailConfig::new(TOKEN, SENDER, NAMESPACE).unwrap()
}

fn mailpit() -> MailpitConfig {
    MailpitConfig::new("http://127.0.0.1:8025", SENDER, NAMESPACE).unwrap()
}

#[test]
fn the_variable_name_is_the_documented_one() {
    assert_eq!(EMAIL_FROM_NAME_VAR, "EMAIL_FROM_NAME");
    assert_eq!(MAX_SENDER_NAME_BYTES, 80);
}

#[test]
fn both_providers_send_the_name_beside_the_sender() {
    let config = zeptomail().with_sender_name(NAME).unwrap();
    let zepto = body(&config.prepare(&message()).unwrap());
    assert_eq!(zepto["from"], json!({ "address": SENDER, "name": NAME }));
    let config = mailpit().with_sender_name(NAME).unwrap();
    let pit = body(&config.prepare(&message()).unwrap());
    assert_eq!(pit["From"], json!({ "Email": SENDER, "Name": NAME }));
}

#[test]
fn without_a_name_the_sender_has_only_its_address() {
    assert_eq!(
        body(&zeptomail().prepare(&message()).unwrap())["from"],
        json!({ "address": SENDER })
    );
    assert_eq!(
        body(&mailpit().prepare(&message()).unwrap())["From"],
        json!({ "Email": SENDER })
    );
}

#[test]
fn names_with_control_characters_line_breaks_or_too_many_bytes_are_refused() {
    let long = "n".repeat(MAX_SENDER_NAME_BYTES + 1);
    let long_unicode = "é".repeat(MAX_SENDER_NAME_BYTES / 2 + 1);
    for bad in [
        "",
        "   ",
        " Example",
        "Example ",
        "Example\r\nBcc: other@example.org",
        "Example\nSupport",
        "Example\rSupport",
        "Example\tSupport",
        "Example\0Support",
        "Example\u{7f}Support",
        "Example\u{85}Support",
        "Example\u{2028}Support",
        "Example\u{2029}Support",
        long.as_str(),
        long_unicode.as_str(),
    ] {
        let result = zeptomail().with_sender_name(bad);
        assert_eq!(result.err(), Some(InvalidInput::SenderName), "{bad:?}");
        let result = mailpit().with_sender_name(bad);
        assert_eq!(result.err(), Some(InvalidInput::SenderName), "{bad:?}");
    }
    let exact = "n".repeat(MAX_SENDER_NAME_BYTES);
    for good in [
        "Café \"Example\" <Support>",
        "Example, Inc.",
        exact.as_str(),
    ] {
        assert!(zeptomail().with_sender_name(good).is_ok(), "{good:?}");
        assert!(mailpit().with_sender_name(good).is_ok(), "{good:?}");
    }
}

#[test]
fn email_from_name_sets_the_name_for_both_providers() {
    let zepto = [
        ("ZEPTOMAIL_SEND_MAIL_TOKEN", TOKEN),
        ("EMAIL_FROM", SENDER),
        ("EMAIL_FROM_NAME", NAME),
    ];
    let transport = MailTransport::from_vars(vars(&zepto), NAMESPACE, Deployment::Production);
    let request = transport.unwrap().prepare(&message()).unwrap();
    assert_eq!(body(&request)["from"]["name"], NAME);
    let pit = [
        ("MAILPIT_ENABLED", "true"),
        ("MAILPIT_URL", "http://127.0.0.1:8025"),
        ("EMAIL_FROM", SENDER),
        ("EMAIL_FROM_NAME", NAME),
    ];
    let transport = MailTransport::from_vars(vars(&pit), NAMESPACE, Deployment::Development);
    let request = transport.unwrap().prepare(&message()).unwrap();
    assert_eq!(body(&request)["From"]["Name"], NAME);
}

#[test]
fn a_present_but_invalid_email_from_name_is_an_error() {
    let long = "n".repeat(MAX_SENDER_NAME_BYTES + 1);
    for bad in ["Example\nSupport", "Ac\u{202e}me", long.as_str()] {
        let pairs = [
            ("ZEPTOMAIL_SEND_MAIL_TOKEN", TOKEN),
            ("EMAIL_FROM", SENDER),
            ("EMAIL_FROM_NAME", bad),
        ];
        let result = MailTransport::from_vars(vars(&pairs), NAMESPACE, Deployment::Production);
        assert_eq!(result.err(), Some(InvalidInput::SenderName), "{bad:?}");
    }
}

/// Compose files pass an empty value for a variable that is listed but not
/// set: that is no name, not an error.
#[test]
fn an_empty_or_blank_email_from_name_counts_as_absent() {
    for blank in ["", "  ", "\t", " \n "] {
        let zepto = [
            ("ZEPTOMAIL_SEND_MAIL_TOKEN", TOKEN),
            ("EMAIL_FROM", SENDER),
            ("EMAIL_FROM_NAME", blank),
        ];
        let transport = MailTransport::from_vars(vars(&zepto), NAMESPACE, Deployment::Production);
        let request = transport.unwrap().prepare(&message()).unwrap();
        assert_eq!(
            body(&request)["from"],
            json!({ "address": SENDER }),
            "{blank:?}"
        );
        let pit = [
            ("MAILPIT_ENABLED", "true"),
            ("MAILPIT_URL", "http://127.0.0.1:8025"),
            ("EMAIL_FROM", SENDER),
            ("EMAIL_FROM_NAME", blank),
        ];
        let transport = MailTransport::from_vars(vars(&pit), NAMESPACE, Deployment::Development);
        let request = transport.unwrap().prepare(&message()).unwrap();
        assert_eq!(
            body(&request)["From"],
            json!({ "Email": SENDER }),
            "{blank:?}"
        );
    }
}

#[test]
fn the_name_counts_in_the_message_bound() {
    let (id, subject) = ("contact:1", "Contact");
    let fixed = SENDER.len() + id.len() + RECIPIENT.len() + subject.len();
    let text = "x".repeat(MAX_MESSAGE_BYTES - 64 - fixed);
    let full = Message::new(id, RECIPIENT, subject, text, None).unwrap();
    assert!(zeptomail().prepare(&full).is_ok());
    let named = zeptomail().with_sender_name(NAME).unwrap();
    assert_eq!(
        named.prepare(&full).err(),
        Some(InvalidInput::MessageTooLarge)
    );
}

#[test]
fn debug_does_not_show_the_name() {
    let shown = format!("{:?}", zeptomail().with_sender_name(NAME).unwrap());
    assert!(!shown.contains(NAME), "{shown}");
    let shown = format!("{:?}", mailpit().with_sender_name(NAME).unwrap());
    assert!(!shown.contains(NAME), "{shown}");
}
