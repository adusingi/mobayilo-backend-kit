//! The selection rule: ZeptoMail when a token is set, else Mailpit when
//! explicitly enabled outside production, else an explicit `NotConfigured`.
//! Invalid settings are errors.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

mod support;

use mail_delivery::{Deployment, InvalidInput, MailTransport, Provider};
use support::{NAMESPACE, SENDER, TOKEN, message, vars};

const ZEPTO: &str = "ZEPTOMAIL_SEND_MAIL_TOKEN";
const FROM: &str = "EMAIL_FROM";
const MAILPIT: &str = "MAILPIT_URL";
const ENABLED: &str = "MAILPIT_ENABLED";

fn select(pairs: &[(&str, &str)]) -> Result<MailTransport, InvalidInput> {
    MailTransport::from_vars(vars(pairs), NAMESPACE, Deployment::Development)
}

fn select_in_production(pairs: &[(&str, &str)]) -> Result<MailTransport, InvalidInput> {
    MailTransport::from_vars(vars(pairs), NAMESPACE, Deployment::Production)
}

fn provider(transport: &MailTransport) -> Provider {
    transport.prepare(&message()).unwrap().provider()
}

#[test]
fn variable_names_are_the_documented_ones() {
    assert_eq!(mail_delivery::ZEPTOMAIL_TOKEN_VAR, ZEPTO);
    assert_eq!(mail_delivery::EMAIL_FROM_VAR, FROM);
    assert_eq!(mail_delivery::MAILPIT_URL_VAR, MAILPIT);
    assert_eq!(mail_delivery::MAILPIT_ENABLED_VAR, ENABLED);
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
        (ENABLED, "true"),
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
    let transport = select(&[
        (FROM, SENDER),
        (MAILPIT, "http://127.0.0.1:8025"),
        (ENABLED, "true"),
    ])
    .unwrap();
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
        &[(FROM, SENDER), (ENABLED, "false")][..],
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
        select(&[(MAILPIT, "http://localhost:8025"), (ENABLED, "true")]).err(),
        Some(InvalidInput::Sender)
    );
    assert_eq!(
        select(&[
            (FROM, SENDER),
            (MAILPIT, "http://mailpit.example.com:8025"),
            (ENABLED, "true")
        ])
        .err(),
        Some(InvalidInput::MailpitUrl)
    );
    for (pairs, error) in [
        (
            &[(FROM, SENDER), (ENABLED, "true")][..],
            InvalidInput::MailpitUrl,
        ),
        (
            &[(FROM, SENDER), (MAILPIT, "  "), (ENABLED, "true")][..],
            InvalidInput::MailpitUrl,
        ),
        (
            &[(FROM, SENDER), (ENABLED, "yes")][..],
            InvalidInput::MailpitSwitch,
        ),
        (
            &[(FROM, SENDER), (ENABLED, "")][..],
            InvalidInput::MailpitSwitch,
        ),
    ] {
        assert_eq!(select(pairs).err(), Some(error));
    }
    assert_eq!(
        MailTransport::from_vars(
            vars(&[(ZEPTO, TOKEN), (FROM, SENDER)]),
            "Bad Space",
            Deployment::Development
        )
        .err(),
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

/// L4: a deployment that lost its token but kept a development URL does
/// not send to a sink; Mailpit needs the explicit switch.
#[test]
fn l4_mailpit_url_alone_does_not_select_mailpit() {
    for deployment in [Deployment::Development, Deployment::Production] {
        let selected = MailTransport::from_vars(
            vars(&[(FROM, SENDER), (MAILPIT, "http://127.0.0.1:8025")]),
            NAMESPACE,
            deployment,
        );
        assert_eq!(selected.err(), Some(InvalidInput::MailpitDisabled));
    }
}

/// L4: a token variable that is present but empty or blank is an error,
/// not "unset", and never falls through to Mailpit.
#[test]
fn l4_a_blank_token_is_an_error() {
    for blank in ["", "   ", "\n", "Zoho-enczapikey ", "Zoho-enczapikey   "] {
        let selected = select(&[
            (FROM, SENDER),
            (ZEPTO, blank),
            (MAILPIT, "http://127.0.0.1:8025"),
            (ENABLED, "true"),
        ]);
        assert_eq!(selected.err(), Some(InvalidInput::Credential), "{blank:?}");
    }
}

/// L4: a host that declares production refuses Mailpit with an explicit
/// error, even when a token is also set.
#[test]
fn l4_production_refuses_mailpit() {
    let mailpit = [
        (FROM, SENDER),
        (MAILPIT, "http://127.0.0.1:8025"),
        (ENABLED, "true"),
    ];
    assert_eq!(
        select_in_production(&mailpit).err(),
        Some(InvalidInput::MailpitInProduction)
    );
    let both = [mailpit[0], mailpit[1], mailpit[2], (ZEPTO, TOKEN)];
    assert_eq!(
        select_in_production(&both).err(),
        Some(InvalidInput::MailpitInProduction)
    );
    let production = select_in_production(&[(FROM, SENDER), (ZEPTO, TOKEN)]).unwrap();
    assert_eq!(provider(&production), Provider::ZeptoMail);
    let unset = select_in_production(&[(FROM, SENDER), (ENABLED, "false")]).unwrap();
    assert!(matches!(unset, MailTransport::NotConfigured));
}
