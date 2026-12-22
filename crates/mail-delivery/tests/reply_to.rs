//! The optional reply-to mailbox of a message: the JSON of both providers,
//! the mailbox check of the recipient, and the size bound.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

mod support;

use mail_delivery::{InvalidInput, MAX_MESSAGE_BYTES, MailConfig, MailpitConfig, Message};
use serde_json::{Value, json};
use support::{NAMESPACE, RECIPIENT, SENDER, TOKEN, message};

const VISITOR: &str = "visitor@example.org";

fn body(request: &mail_delivery::PreparedRequest) -> Value {
    serde_json::from_slice(request.body()).unwrap()
}

#[test]
fn zeptomail_sends_reply_to_as_a_list_of_addresses() {
    let message = message().with_reply_to(VISITOR).unwrap();
    let request = MailConfig::new(TOKEN, SENDER, NAMESPACE)
        .unwrap()
        .prepare(&message)
        .unwrap();
    let body = body(&request);
    assert_eq!(body["reply_to"], json!([{ "address": VISITOR }]));
    assert_eq!(body["from"], json!({ "address": SENDER }));
    assert_eq!(
        body["to"],
        json!([{ "email_address": { "address": RECIPIENT } }])
    );
}

#[test]
fn mailpit_sends_reply_to_as_a_list_of_addresses() {
    let message = message().with_reply_to(VISITOR).unwrap();
    let request = MailpitConfig::new("http://127.0.0.1:8025", SENDER, NAMESPACE)
        .unwrap()
        .prepare(&message)
        .unwrap();
    let body = body(&request);
    assert_eq!(body["ReplyTo"], json!([{ "Email": VISITOR }]));
    assert_eq!(body["From"], json!({ "Email": SENDER }));
}

#[test]
fn without_reply_to_neither_body_has_the_field() {
    let zeptomail = MailConfig::new(TOKEN, SENDER, NAMESPACE)
        .unwrap()
        .prepare(&message())
        .unwrap();
    assert!(body(&zeptomail).get("reply_to").is_none());
    let mailpit = MailpitConfig::new("http://127.0.0.1:8025", SENDER, NAMESPACE)
        .unwrap()
        .prepare(&message())
        .unwrap();
    assert!(body(&mailpit).get("ReplyTo").is_none());
}

#[test]
fn reply_to_has_the_mailbox_check_of_the_recipient() {
    for bad in [
        "",
        " visitor@example.org",
        "visitor@example.org ",
        "Visitor@example.org",
        "visitor@EXAMPLE.org",
        "visitor@example.org\r\nBcc: other@example.org",
        "Visitor <visitor@example.org>",
        "visitor@@example.org",
        "visitor@example",
        "visitor@localhost",
        "visitor@example.test",
        "visitor@example.invalid",
        "vïsitor@example.org",
        "visitor@example.org,other@example.org",
    ] {
        assert!(Message::new("id", bad, "s", "t", None).is_err(), "{bad:?}");
        let result = message().with_reply_to(bad);
        assert_eq!(result.err(), Some(InvalidInput::ReplyTo), "{bad:?}");
    }
}

#[test]
fn reply_to_counts_in_the_message_bound() {
    let (id, subject) = ("contact:1", "Contact");
    let fixed = SENDER.len() + id.len() + RECIPIENT.len() + subject.len();
    let text = "x".repeat(MAX_MESSAGE_BYTES - 64 - fixed);
    let config = MailConfig::new(TOKEN, SENDER, NAMESPACE).unwrap();
    let full = Message::new(id, RECIPIENT, subject, text.clone(), None).unwrap();
    assert!(config.prepare(&full).is_ok());
    let over = Message::new(id, RECIPIENT, subject, text, None)
        .unwrap()
        .with_reply_to(VISITOR)
        .unwrap();
    assert_eq!(
        config.prepare(&over).err(),
        Some(InvalidInput::MessageTooLarge)
    );
}
