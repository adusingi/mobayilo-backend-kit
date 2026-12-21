//! The ZeptoMail request: exact URL, headers and JSON; endpoint override;
//! no secret in `Debug`.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

mod support;

use mail_delivery::{MailConfig, Provider, ZEPTOMAIL_ENDPOINT, ZeptoMailEndpoint};
use serde_json::json;
use support::{NAMESPACE, RECIPIENT, SENDER, TOKEN, headers, message, text_only};

#[test]
fn default_request_has_the_exact_url_headers_and_json() {
    let request = MailConfig::new(TOKEN, SENDER, NAMESPACE)
        .unwrap()
        .prepare(&message())
        .unwrap();
    assert_eq!(ZEPTOMAIL_ENDPOINT, "https://api.zeptomail.com/v1.1/email");
    assert_eq!(request.endpoint(), ZEPTOMAIL_ENDPOINT);
    assert_eq!(request.provider(), Provider::ZeptoMail);
    let authorization = format!("Zoho-enczapikey {TOKEN}");
    assert_eq!(request.authorization(), Some(authorization.as_str()));
    assert_eq!(
        headers(&request),
        [
            ("content-type".to_owned(), "application/json".to_owned()),
            ("accept".to_owned(), "application/json".to_owned()),
            ("authorization".to_owned(), authorization),
        ]
    );
    let body: serde_json::Value = serde_json::from_slice(request.body()).unwrap();
    assert_eq!(
        body,
        json!({
            "from": { "address": SENDER },
            "to": [{ "email_address": { "address": RECIPIENT } }],
            "subject": "Sign in",
            "textbody": "Private code 012345",
            "htmlbody": "<p>Private code 012345</p>",
            "client_reference": request.client_reference(),
            "track_opens": false,
            "track_clicks": false,
        })
    );
    assert!(request.client_reference().starts_with("mail-"));
    assert_eq!(request.client_reference().len(), 5 + 64);
}

#[test]
fn text_only_message_has_no_html_field() {
    let request = MailConfig::new(TOKEN, SENDER, NAMESPACE)
        .unwrap()
        .prepare(&text_only())
        .unwrap();
    let body: serde_json::Value = serde_json::from_slice(request.body()).unwrap();
    assert!(body.get("htmlbody").is_none());
    assert_eq!(body["textbody"], "Code 6789");
}

#[test]
fn endpoint_is_configuration() {
    let endpoint = ZeptoMailEndpoint::parse("https://api.zeptomail.eu/v1.1/email").unwrap();
    let config = MailConfig::new(TOKEN, SENDER, NAMESPACE)
        .unwrap()
        .with_endpoint(endpoint.clone());
    assert_eq!(config.endpoint(), &endpoint);
    let request = config.prepare(&message()).unwrap();
    assert_eq!(request.endpoint(), "https://api.zeptomail.eu/v1.1/email");
    assert_eq!(ZeptoMailEndpoint::default().as_str(), ZEPTOMAIL_ENDPOINT);
}

#[test]
fn debug_never_shows_the_token_or_a_mailbox() {
    let config = MailConfig::new(TOKEN, SENDER, NAMESPACE).unwrap();
    let transport = mail_delivery::MailTransport::from(config.clone());
    for shown in [format!("{config:?}"), format!("{transport:?}")] {
        assert!(!shown.contains(TOKEN), "{shown}");
        assert!(!shown.contains("synthetic_send"), "{shown}");
        assert!(!shown.contains(SENDER), "{shown}");
        assert!(shown.contains(ZEPTOMAIL_ENDPOINT), "{shown}");
        assert!(shown.contains(NAMESPACE), "{shown}");
    }
}
