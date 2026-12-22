//! The format of the ZeptoMail "Send Mail" token: Base64 text, with at
//! most two `=` of padding at its end. The `Authorization` value holds the
//! token unchanged, and no error or `Debug` output shows it.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

mod support;

use mail_delivery::{Deployment, InvalidInput, MailConfig, MailTransport};
use support::{NAMESPACE, SENDER, message, vars};

/// Synthetic tokens with Base64 padding (one and two `=`).
const PADDED: [&str; 3] = [
    "synthetic+send/mail_token-0123456789=",
    "synthetic+send/mail_token-0123456789==",
    "c3ludGhldGljLXNlbmQtbWFpbC10b2tlbg==",
];

/// A synthetic part that is valid alone, to build invalid tokens with.
const BODY: &str = "synthetic_send_mail_token_0123456789";

fn authorization_of(transport: &MailTransport) -> String {
    let request = transport.prepare(&message()).unwrap();
    request.authorization().unwrap().to_owned()
}

fn select(token: &str) -> Result<MailTransport, InvalidInput> {
    MailTransport::from_vars(
        vars(&[("ZEPTOMAIL_SEND_MAIL_TOKEN", token), ("EMAIL_FROM", SENDER)]),
        NAMESPACE,
        Deployment::Production,
    )
}

#[test]
fn a_padded_token_is_accepted_by_mail_config_and_kept_unchanged() {
    for token in PADDED {
        let config = MailConfig::new(token, SENDER, NAMESPACE).unwrap();
        let transport = MailTransport::from(config);
        assert_eq!(
            authorization_of(&transport),
            format!("Zoho-enczapikey {token}")
        );
    }
}

#[test]
fn a_padded_token_is_accepted_from_settings_with_and_without_the_prefix() {
    for token in PADDED {
        for raw in [token.to_owned(), format!("Zoho-enczapikey {token}")] {
            let transport = select(&raw).unwrap();
            assert_eq!(
                authorization_of(&transport),
                format!("Zoho-enczapikey {token}"),
                "{raw}"
            );
        }
    }
}

/// Tokens that stay refused: `=` that is not padding at the end, and bytes
/// that a token never holds.
fn refused() -> Vec<String> {
    let mut tokens = vec![
        format!("{BODY}===="),
        format!("{BODY}==="),
        "synthetic=send_mail_token_0123456789".to_owned(),
        "synthetic_send_mail_token_0123=456789==".to_owned(),
        format!("={BODY}"),
        format!("{BODY}=a"),
        format!("{BODY}=\n="),
    ];
    for inside in [
        " ", "\t", "\n", "\r\n", "\"", "'", "`", "\0", "\u{7f}", "\u{1b}", "é", "\u{a0}",
        "\u{200b}", "%", "\\", ",", ";", ":",
    ] {
        tokens.push(format!("synthetic_send{inside}mail_token_0123456789"));
        tokens.push(format!("{BODY}{inside}=="));
    }
    tokens.push(format!("\"{BODY}\""));
    tokens.push(format!("'{BODY}=='"));
    tokens
}

#[test]
fn misplaced_padding_and_foreign_bytes_are_refused_by_mail_config() {
    for token in refused() {
        let error = MailConfig::new(token.as_str(), SENDER, NAMESPACE).err();
        assert_eq!(error, Some(InvalidInput::Credential), "{token:?}");
    }
}

#[test]
fn misplaced_padding_and_foreign_bytes_are_refused_from_settings() {
    for token in refused() {
        for raw in [token.clone(), format!("Zoho-enczapikey {token}")] {
            assert_eq!(
                select(&raw).err(),
                Some(InvalidInput::Credential),
                "{raw:?}"
            );
        }
    }
}

#[test]
fn errors_and_debug_never_show_a_padded_token() {
    let token = "synthetic_secret_token_value_0123==";
    let config = MailConfig::new(token, SENDER, NAMESPACE).unwrap();
    let transport = select(token).unwrap();
    let shown = format!("{config:?} {transport:?}");
    assert!(!shown.contains("secret"), "{shown}");
    let bad = "synthetic_secret_token=value_0123==";
    let error = select(bad).err().unwrap();
    let shown = format!("{error:?} {error}");
    assert!(!shown.contains("secret"), "{shown}");
}
