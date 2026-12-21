//! The selection rule: ZeptoMail when a token is set, else Mailpit when
//! enabled, else an explicit `NotConfigured`. Invalid settings are errors.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

mod support;

use mail_delivery::{InvalidInput, MailTransport, Provider};
use support::{NAMESPACE, SENDER, TOKEN, message, vars};

const ZEPTO: &str = "ZEPTOMAIL_SEND_MAIL_TOKEN";
const FROM: &str = "EMAIL_FROM";
const MAILPIT: &str = "MAILPIT_URL";

fn select(pairs: &[(&str, &str)]) -> Result<MailTransport, InvalidInput> {
    MailTransport::from_vars(vars(pairs), NAMESPACE)
}

fn provider(transport: &MailTransport) -> Provider {
    transport.prepare(&message()).unwrap().provider()
}

#[test]
fn variable_names_are_the_documented_ones() {
    assert_eq!(mail_delivery::ZEPTOMAIL_TOKEN_VAR, ZEPTO);
    assert_eq!(mail_delivery::EMAIL_FROM_VAR, FROM);
    assert_eq!(mail_delivery::MAILPIT_URL_VAR, MAILPIT);
}

#[test]
fn zeptomail_when_a_token_is_set() {
    let transport = select(&[(ZEPTO, TOKEN), (FROM, SENDER)]).unwrap();
    assert!(matches!(transport, MailTransport::ZeptoMail(_)));
    assert_eq!(provider(&transport), Provider::ZeptoMail);
    assert!(transport.is_configured());
}

#[test]
fn zeptomail_wins_when_both_are_set() {
    let transport = select(&[
        (ZEPTO, TOKEN),
        (FROM, SENDER),
        (MAILPIT, "http://localhost:8025"),
    ])
    .unwrap();
    assert_eq!(provider(&transport), Provider::ZeptoMail);
    // ZeptoMail also wins over a Mailpit URL that would be refused.
    let transport = select(&[
        (ZEPTO, TOKEN),
        (FROM, SENDER),
        (MAILPIT, "http://mailpit.example.com"),
    ])
    .unwrap();
    assert_eq!(provider(&transport), Provider::ZeptoMail);
}

#[test]
fn the_authorization_prefix_and_spaces_are_removed_from_the_token() {
    for raw in [
        format!("Zoho-enczapikey {TOKEN}"),
        format!("zoho-ENCZAPIKEY {TOKEN}"),
        format!("  {TOKEN}\n"),
    ] {
        let transport = select(&[(ZEPTO, &raw), (FROM, SENDER)]).unwrap();
        let request = transport.prepare(&message()).unwrap();
        let expected = format!("Zoho-enczapikey {TOKEN}");
        assert_eq!(request.authorization(), Some(expected.as_str()));
    }
}

#[test]
fn mailpit_when_enabled_and_no_token() {
    let transport = select(&[(FROM, SENDER), (MAILPIT, "http://127.0.0.1:8025")]).unwrap();
    assert!(matches!(transport, MailTransport::Mailpit(_)));
    let request = transport.prepare(&message()).unwrap();
    assert_eq!(request.provider(), Provider::Mailpit);
    assert_eq!(request.endpoint(), "http://127.0.0.1:8025/api/v1/send");
}

#[test]
fn not_configured_is_explicit_and_never_sends() {
    for pairs in [
        &[][..],
        &[(FROM, SENDER)][..],
        &[(ZEPTO, ""), (MAILPIT, "  "), (FROM, SENDER)][..],
    ] {
        let transport = select(pairs).unwrap();
        assert!(matches!(transport, MailTransport::NotConfigured));
        assert!(!transport.is_configured());
        assert_eq!(
            transport.prepare(&message()).err(),
            Some(InvalidInput::NotConfigured)
        );
    }
}

#[test]
fn invalid_settings_are_errors_not_a_fall_through() {
    // A token without a sender does not fall back to Mailpit.
    assert_eq!(
        select(&[(ZEPTO, TOKEN), (MAILPIT, "http://localhost:8025")]).err(),
        Some(InvalidInput::Sender)
    );
    // A malformed token does not fall back to Mailpit.
    assert_eq!(
        select(&[
            (ZEPTO, "short"),
            (FROM, SENDER),
            (MAILPIT, "http://localhost:8025")
        ])
        .err(),
        Some(InvalidInput::Credential)
    );
    assert_eq!(
        select(&[(MAILPIT, "http://localhost:8025")]).err(),
        Some(InvalidInput::Sender)
    );
    assert_eq!(
        select(&[(FROM, SENDER), (MAILPIT, "http://mailpit.example.com:8025")]).err(),
        Some(InvalidInput::MailpitUrl)
    );
    assert_eq!(
        MailTransport::from_vars(vars(&[(ZEPTO, TOKEN), (FROM, SENDER)]), "Bad Space").err(),
        Some(InvalidInput::ApplicationNamespace)
    );
}

#[test]
fn errors_and_debug_never_show_the_token() {
    let secret = "synthetic_but_secret_token_value!";
    let error = select(&[(ZEPTO, secret), (FROM, SENDER)]).err().unwrap();
    assert_eq!(error, InvalidInput::Credential);
    assert!(!format!("{error:?} {error}").contains("secret"));
    let transport = select(&[(ZEPTO, TOKEN), (FROM, SENDER)]).unwrap();
    assert!(!format!("{transport:?}").contains(TOKEN));
}
