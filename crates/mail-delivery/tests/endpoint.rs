//! ZeptoMail endpoint validation: https only, no credentials in the URL,
//! http only on a loopback host.

#![allow(
    clippy::unwrap_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

use mail_delivery::{InvalidInput, ZeptoMailEndpoint};

#[test]
fn https_endpoints_and_http_loopback_peers_are_accepted() {
    for value in [
        "https://api.zeptomail.com/v1.1/email",
        "https://api.zeptomail.eu/v1.1/email",
        "https://api.zeptomail.com",
        "https://api.zeptomail.com:443/v1.1/email",
        "https://203.0.113.7/v1.1/email",
        "http://127.0.0.1:9000/v1.1/email",
        "http://[::1]:9000/v1.1/email",
        "http://localhost:9000/v1.1/email",
    ] {
        assert_eq!(ZeptoMailEndpoint::parse(value).unwrap().as_str(), value);
    }
}

#[test]
fn unsafe_or_unusual_endpoints_are_refused() {
    let long = format!("https://api.zeptomail.com/{}", "a".repeat(2048));
    for value in [
        "http://api.zeptomail.com/v1.1/email",
        "http://10.0.0.1/v1.1/email",
        "https://user:secret@api.zeptomail.com/v1.1/email",
        "https://token@api.zeptomail.com/v1.1/email",
        "https://api.zeptomail.com/v1.1/email?token=secret",
        "https://api.zeptomail.com/v1.1/email#fragment",
        "https://api.zeptomail.com/v1.1/%65mail",
        "https://api.zeptomail.com/v1.1/../email",
        "https://api.zeptomail.com/./email",
        "https://API.zeptomail.com/v1.1/email",
        "https://api.zeptomail.com:0/v1.1/email",
        "https://api.zeptomail.com:65536/v1.1/email",
        "https://api.zeptomail.com:/v1.1/email",
        "https://-api.zeptomail.com/v1.1/email",
        "https://api..zeptomail.com/v1.1/email",
        "https://api.zeptomail.com\\@evil.example/",
        "https://[::2]/v1.1/email",
        "https:///v1.1/email",
        "https://api.zeptomail.com/v1.1/e mail",
        "HTTPS://api.zeptomail.com/v1.1/email",
        " https://api.zeptomail.com/v1.1/email",
        "api.zeptomail.com/v1.1/email",
        "",
        long.as_str(),
    ] {
        let error = ZeptoMailEndpoint::parse(value).err();
        assert_eq!(error, Some(InvalidInput::Endpoint), "{value}");
        let shown = format!("{:?} {}", error.unwrap(), error.unwrap());
        assert!(!shown.contains("secret"), "{shown}");
    }
}
