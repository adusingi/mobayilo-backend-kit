//! The `native` adapter against an owned plain-HTTP loopback peer: Mailpit,
//! a ZeptoMail endpoint override, and `NotConfigured`.

#![cfg(feature = "native")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test fails loudly on an unexpected error; that is the intent"
)]

mod support;

use mail_delivery::{
    DeliveryOutcome, InvalidInput, MailConfig, MailTransport, MailpitConfig, NativeTransport,
    UnknownReason, ZeptoMailEndpoint,
};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::thread::JoinHandle;
use std::time::Duration;
use support::{NAMESPACE, RECIPIENT, SENDER, TOKEN, message};

/// What the peer received.
struct Seen {
    request_line: String,
    headers: HashMap<String, String>,
    body: serde_json::Value,
}

/// Serves one request on 127.0.0.1 with `status` and `body`.
fn peer(status: &'static str, body: &'static str) -> (u16, JoinHandle<Seen>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut request_line = String::new();
        reader.read_line(&mut request_line).unwrap();
        let mut headers = HashMap::new();
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            let (name, value) = line.split_once(':').unwrap();
            headers.insert(name.to_ascii_lowercase(), value.trim().to_owned());
        }
        let length: usize = headers["content-length"].parse().unwrap();
        let mut raw = vec![0; length];
        reader.read_exact(&mut raw).unwrap();
        let reply = format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\n\
             Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        (&stream).write_all(reply.as_bytes()).unwrap();
        Seen {
            request_line: request_line.trim_end().to_owned(),
            headers,
            body: serde_json::from_slice(&raw).unwrap(),
        }
    });
    (port, handle)
}

fn mailpit(port: u16) -> NativeTransport {
    let base = format!("http://127.0.0.1:{port}");
    NativeTransport::new(MailpitConfig::new(&base, SENDER, NAMESPACE).unwrap()).unwrap()
}

async fn send(transport: &NativeTransport) -> Result<DeliveryOutcome, InvalidInput> {
    transport.send(&message(), Duration::from_secs(2)).await
}

#[tokio::test]
async fn mailpit_posts_the_send_api_without_credentials() {
    let (port, seen) = peer("200 OK", r#"{"ID":"mailpit-id-1"}"#);
    let outcome = send(&mailpit(port)).await.unwrap();
    let DeliveryOutcome::Accepted {
        provider_request_id,
    } = outcome
    else {
        panic!("expected Accepted, got {outcome:?}");
    };
    assert_eq!(provider_request_id.as_str(), "mailpit-id-1");
    let seen = seen.join().unwrap();
    assert_eq!(seen.request_line, "POST /api/v1/send HTTP/1.1");
    assert_eq!(seen.headers["host"], format!("127.0.0.1:{port}"));
    assert_eq!(seen.headers["content-type"], "application/json");
    assert_eq!(seen.headers["accept"], "application/json");
    assert!(!seen.headers.contains_key("authorization"));
    assert_eq!(seen.body["From"]["Email"], SENDER);
    assert_eq!(seen.body["To"][0]["Email"], RECIPIENT);
}

#[tokio::test]
async fn mailpit_rejection_and_redirect_are_classified() {
    let (port, seen) = peer("400 Bad Request", r#"{"Error":"synthetic"}"#);
    assert_eq!(
        send(&mailpit(port)).await,
        Ok(DeliveryOutcome::Rejected { status: 400 })
    );
    seen.join().unwrap();
    let (port, seen) = peer("302 Found\r\nLocation: http://127.0.0.1:1/", "");
    assert_eq!(
        send(&mailpit(port)).await,
        Ok(DeliveryOutcome::Unknown {
            reason: UnknownReason::UnexpectedStatus
        })
    );
    seen.join().unwrap();
}

#[tokio::test]
async fn zeptomail_endpoint_override_sends_the_token_header() {
    // A token with Base64 padding reaches the wire unchanged.
    let token = format!("{TOKEN}==");
    let (port, seen) = peer(
        "200 OK",
        r#"{"data":[{"code":"EM_104"}],"message":"OK","request_id":"req-loop-1"}"#,
    );
    let endpoint = ZeptoMailEndpoint::parse(&format!("http://127.0.0.1:{port}/v1.1/email"));
    let config = MailConfig::new(token.as_str(), SENDER, NAMESPACE)
        .unwrap()
        .with_endpoint(endpoint.unwrap());
    let outcome = send(&NativeTransport::new(config).unwrap()).await.unwrap();
    assert!(matches!(outcome, DeliveryOutcome::Accepted { .. }));
    let seen = seen.join().unwrap();
    assert_eq!(seen.request_line, "POST /v1.1/email HTTP/1.1");
    assert_eq!(
        seen.headers["authorization"],
        format!("Zoho-enczapikey {token}")
    );
    assert_eq!(seen.body["to"][0]["email_address"]["address"], RECIPIENT);
}

#[tokio::test]
async fn not_configured_fails_before_any_network_activity() {
    let transport = NativeTransport::new(MailTransport::NotConfigured).unwrap();
    assert_eq!(send(&transport).await, Err(InvalidInput::NotConfigured));
}
