//! Pure request preparation and response classification for one transactional email.
//!
//! The default feature set has no async runtime or network client and is intended
//! to compile for `wasm32-unknown-unknown`. The optional `native` feature adds the
//! fixed-endpoint HTTPS adapter. Applications retain ownership of credentials,
//! queues, expiry, retries, durable receipts, and all authentication policy.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt;

#[cfg(feature = "native")]
mod native;
#[cfg(feature = "native")]
pub use native::{NativeInitError, NativeTransport};

/// The only provider destination supported by this package.
pub const PROVIDER_ENDPOINT: &str = "https://cpaas.zoho.com/v1.1/email";
/// Aggregate bound for message metadata and the text/HTML alternatives.
pub const MAX_MESSAGE_BYTES: usize = 16 * 1024;
/// Maximum serialized provider request size.
pub const MAX_REQUEST_BYTES: usize = MAX_MESSAGE_BYTES * 2 + 1024;
/// Maximum provider response body examined by the classifier.
pub const MAX_RESPONSE_BYTES: usize = 16 * 1024;

const MAX_NAMESPACE_BYTES: usize = 64;
const MAX_MESSAGE_ID_BYTES: usize = 128;
const MAX_SUBJECT_BYTES: usize = 998;

/// Non-secret invalid-input category. It never contains rejected input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvalidInput {
    Credential,
    Sender,
    ApplicationNamespace,
    MessageId,
    Recipient,
    Subject,
    Text,
    Html,
    MessageTooLarge,
    RequestTooLarge,
    Expired,
}

impl fmt::Display for InvalidInput {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("invalid mail delivery input")
    }
}

impl std::error::Error for InvalidInput {}

/// Application-owned provider configuration. Deliberately not `Debug` because
/// it retains the send credential and a private sender mailbox.
#[derive(Clone)]
pub struct MailConfig {
    send_key: String,
    sender: String,
    application_namespace: String,
}

impl MailConfig {
    /// Constructs one application-specific configuration. The endpoint is not
    /// configurable and `send_key` is the raw value without an authorization prefix.
    pub fn new(
        send_key: impl Into<String>,
        sender: impl Into<String>,
        application_namespace: impl Into<String>,
    ) -> Result<Self, InvalidInput> {
        let send_key = send_key.into();
        let sender = sender.into();
        let application_namespace = application_namespace.into();
        if !(16..=512).contains(&send_key.len())
            || !send_key.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b'+' | b'/')
            })
        {
            return Err(InvalidInput::Credential);
        }
        if canonical_production_mailbox(&sender).is_none() {
            return Err(InvalidInput::Sender);
        }
        if !bounded_opaque(&application_namespace, MAX_NAMESPACE_BYTES) {
            return Err(InvalidInput::ApplicationNamespace);
        }
        Ok(Self {
            send_key,
            sender,
            application_namespace,
        })
    }

    /// Validates and serializes exactly one fixed-provider request without I/O.
    pub fn prepare(&self, message: &Message) -> Result<PreparedRequest, InvalidInput> {
        message.validate()?;
        let total = [
            self.sender.len(),
            message.id.len(),
            message.recipient.len(),
            message.subject.len(),
            message.text.len(),
            message.html.as_ref().map_or(0, String::len),
        ]
        .into_iter()
        .try_fold(0_usize, usize::checked_add)
        .ok_or(InvalidInput::MessageTooLarge)?;
        if total > MAX_MESSAGE_BYTES - 64 {
            return Err(InvalidInput::MessageTooLarge);
        }

        let client_reference = client_reference(&self.application_namespace, &message.id);
        let body = serde_json::to_vec(&RequestBody {
            from: Address {
                address: &self.sender,
            },
            to: [Recipient {
                email_address: Address {
                    address: &message.recipient,
                },
            }],
            subject: &message.subject,
            textbody: &message.text,
            htmlbody: message.html.as_deref(),
            client_reference: &client_reference,
            track_opens: false,
            track_clicks: false,
        })
        .map_err(|_| InvalidInput::RequestTooLarge)?;
        if body.len() > MAX_REQUEST_BYTES {
            return Err(InvalidInput::RequestTooLarge);
        }
        Ok(PreparedRequest {
            authorization: format!("Zoho-enczapikey {}", self.send_key),
            body,
            client_reference,
        })
    }
}

/// Private message content. Deliberately not `Debug` or `Display`.
pub struct Message {
    id: String,
    recipient: String,
    subject: String,
    text: String,
    html: Option<String>,
}

impl Message {
    pub fn new(
        id: impl Into<String>,
        recipient: impl Into<String>,
        subject: impl Into<String>,
        text: impl Into<String>,
        html: Option<String>,
    ) -> Result<Self, InvalidInput> {
        let message = Self {
            id: id.into(),
            recipient: recipient.into(),
            subject: subject.into(),
            text: text.into(),
            html,
        };
        message.validate()?;
        Ok(message)
    }

    fn validate(&self) -> Result<(), InvalidInput> {
        if !bounded_opaque(&self.id, MAX_MESSAGE_ID_BYTES) {
            return Err(InvalidInput::MessageId);
        }
        if canonical_production_mailbox(&self.recipient).is_none() {
            return Err(InvalidInput::Recipient);
        }
        if self.subject.is_empty()
            || self.subject.len() > MAX_SUBJECT_BYTES
            || self.subject.chars().any(char::is_control)
        {
            return Err(InvalidInput::Subject);
        }
        if self.text.is_empty() || self.text.contains('\0') {
            return Err(InvalidInput::Text);
        }
        if self
            .html
            .as_ref()
            .is_some_and(|html| html.is_empty() || html.contains('\0'))
        {
            return Err(InvalidInput::Html);
        }
        Ok(())
    }
}

/// A validated request for the fixed provider. Deliberately not `Debug` or
/// `Display`: the body can contain a recipient and authentication bearer.
pub struct PreparedRequest {
    authorization: String,
    body: Vec<u8>,
    client_reference: String,
}

impl PreparedRequest {
    pub fn endpoint(&self) -> &'static str {
        PROVIDER_ENDPOINT
    }

    /// Returns the complete secret authorization value for a caller-owned adapter.
    pub fn authorization(&self) -> &str {
        &self.authorization
    }

    /// Returns the bounded JSON body for a caller-owned adapter.
    pub fn body(&self) -> &[u8] {
        &self.body
    }

    /// Returns the non-secret, app-scoped correlation value. This is not an
    /// idempotency key and does not establish provider deduplication.
    pub fn client_reference(&self) -> &str {
        &self.client_reference
    }
}

/// Bounded provider request identity carried by an accepted response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderRequestId(String);

impl ProviderRequestId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Why an observed operation cannot prove acceptance or non-delivery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnknownReason {
    Timeout,
    Network,
    ProviderUnavailable,
    AmbiguousStatus,
    UnexpectedStatus,
    MalformedSuccess,
    ResponseTooLarge,
}

/// Result of one provider attempt. `Accepted` means provider acceptance only,
/// not inbox delivery; `Unknown` must not be interpreted as safe to resend.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeliveryOutcome {
    Accepted {
        provider_request_id: ProviderRequestId,
    },
    Rejected {
        status: u16,
    },
    Unknown {
        reason: UnknownReason,
    },
}

/// Classifies a fully captured bounded response without retaining its body.
pub fn classify_response(status: u16, content_length: Option<u64>, body: &[u8]) -> DeliveryOutcome {
    if content_length.is_some_and(|length| length > MAX_RESPONSE_BYTES as u64)
        || body.len() > MAX_RESPONSE_BYTES
    {
        return DeliveryOutcome::Unknown {
            reason: UnknownReason::ResponseTooLarge,
        };
    }
    if (200..=299).contains(&status) {
        return accepted_response(body).unwrap_or(DeliveryOutcome::Unknown {
            reason: UnknownReason::MalformedSuccess,
        });
    }
    if (400..=499).contains(&status) {
        return if matches!(status, 408 | 409 | 429) {
            DeliveryOutcome::Unknown {
                reason: UnknownReason::AmbiguousStatus,
            }
        } else {
            DeliveryOutcome::Rejected { status }
        };
    }
    if (500..=599).contains(&status) {
        return DeliveryOutcome::Unknown {
            reason: UnknownReason::ProviderUnavailable,
        };
    }
    DeliveryOutcome::Unknown {
        reason: UnknownReason::UnexpectedStatus,
    }
}

#[derive(Serialize)]
struct Address<'a> {
    address: &'a str,
}

#[derive(Serialize)]
struct Recipient<'a> {
    email_address: Address<'a>,
}

#[derive(Serialize)]
struct RequestBody<'a> {
    from: Address<'a>,
    to: [Recipient<'a>; 1],
    subject: &'a str,
    textbody: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    htmlbody: Option<&'a str>,
    client_reference: &'a str,
    track_opens: bool,
    track_clicks: bool,
}

#[derive(Deserialize)]
struct SuccessBody {
    data: Vec<SuccessData>,
    request_id: String,
}

#[derive(Deserialize)]
struct SuccessData {
    code: String,
}

fn accepted_response(body: &[u8]) -> Option<DeliveryOutcome> {
    let body: SuccessBody = serde_json::from_slice(body).ok()?;
    if body.data.len() != 1 || body.data[0].code != "EM_104" || !provider_id(&body.request_id) {
        return None;
    }
    Some(DeliveryOutcome::Accepted {
        provider_request_id: ProviderRequestId(body.request_id),
    })
}

fn provider_id(value: &str) -> bool {
    (1..=128).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b':'))
}

fn client_reference(namespace: &str, message_id: &str) -> String {
    let mut digest = Sha256::new();
    digest.update(namespace.as_bytes());
    digest.update([0]);
    digest.update(message_id.as_bytes());
    let digest = digest.finalize();
    format!("mail-{digest:x}")
}

fn bounded_opaque(value: &str, maximum: usize) -> bool {
    (1..=maximum).contains(&value.len())
        && value.bytes().all(|byte| {
            byte.is_ascii_lowercase()
                || byte.is_ascii_digit()
                || matches!(byte, b'.' | b':' | b'_' | b'-')
        })
}

fn canonical_production_mailbox(value: &str) -> Option<()> {
    if value.len() > 254
        || !value.is_ascii()
        || value != value.trim()
        || value != value.to_lowercase()
    {
        return None;
    }
    let mut parts = value.split('@');
    let (Some(local), Some(domain), None) = (parts.next(), parts.next(), parts.next()) else {
        return None;
    };
    if local.is_empty()
        || local.len() > 64
        || !local
            .split('.')
            .all(|atom| !atom.is_empty() && atom.bytes().all(atom_byte))
    {
        return None;
    }
    let labels: Vec<&str> = domain.split('.').collect();
    let top = labels.last()?;
    let synthetic = domain == "localhost"
        || domain.ends_with(".localhost")
        || domain.ends_with(".test")
        || domain.ends_with(".invalid");
    (!synthetic
        && labels.len() >= 2
        && labels.iter().all(|label| domain_label(label))
        && top_level(top))
    .then_some(())
}

fn atom_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"!#$%&'*+/=?^_`{|}~-".contains(&byte)
}

fn domain_label(label: &str) -> bool {
    let bytes = label.as_bytes();
    let (Some(first), Some(last)) = (bytes.first(), bytes.last()) else {
        return false;
    };
    bytes.len() <= 63
        && first.is_ascii_alphanumeric()
        && last.is_ascii_alphanumeric()
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'-')
}

fn top_level(label: &str) -> bool {
    if let Some(rest) = label.strip_prefix("xn--") {
        return (2..=59).contains(&rest.len())
            && rest
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
    }
    (2..=63).contains(&label.len()) && label.bytes().all(|byte| byte.is_ascii_alphabetic())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(namespace: &str, sender: &str) -> MailConfig {
        MailConfig::new("synthetic_shared_send_key_0123456789", sender, namespace).unwrap()
    }

    fn message() -> Message {
        Message::new(
            "verification:opaque-123",
            "reader@example.com",
            "Sign in",
            "Private code 012345",
            Some("<p>Private code 012345</p>".to_owned()),
        )
        .unwrap()
    }

    #[test]
    fn app_namespace_and_sender_are_separate_and_tracking_is_off() {
        let first = config("app-one", "one@example.com")
            .prepare(&message())
            .unwrap();
        let second = config("app-two", "two@example.com")
            .prepare(&message())
            .unwrap();
        let first_body: serde_json::Value = serde_json::from_slice(first.body()).unwrap();
        let second_body: serde_json::Value = serde_json::from_slice(second.body()).unwrap();
        assert_eq!(first.endpoint(), PROVIDER_ENDPOINT);
        assert_eq!(first_body["from"]["address"], "one@example.com");
        assert_eq!(second_body["from"]["address"], "two@example.com");
        assert_ne!(first.client_reference(), second.client_reference());
        assert!(!first.client_reference().contains("reader"));
        assert!(!first.client_reference().contains("012345"));
        assert_eq!(first_body["track_opens"], false);
        assert_eq!(first_body["track_clicks"], false);
    }

    #[test]
    fn invalid_input_is_bounded_and_does_not_echo_private_values() {
        let private = "private-recipient@EXAMPLE.COM";
        let error = match Message::new("opaque", private, "Subject", "body", None) {
            Ok(_) => panic!("non-canonical recipient must be rejected"),
            Err(error) => error,
        };
        assert_eq!(error, InvalidInput::Recipient);
        assert!(!error.to_string().contains(private));
        assert!(!format!("{error:?}").contains(private));
        assert_eq!(error.to_string(), "invalid mail delivery input");

        assert!(MailConfig::new("short", "one@example.com", "app-one").is_err());
        assert!(Message::new("opaque", "a@example.invalid", "Subject", "body", None).is_err());
        assert!(Message::new("opaque", "a@example.com", "bad\r\nsubject", "body", None).is_err());
    }

    #[test]
    fn response_classification_requires_bounded_documented_success() {
        let accepted = br#"{"data":[{"code":"EM_104","message":"OK"}],"message":"OK","request_id":"req-owned-1"}"#;
        assert_eq!(
            classify_response(200, Some(accepted.len() as u64), accepted),
            DeliveryOutcome::Accepted {
                provider_request_id: ProviderRequestId("req-owned-1".to_owned())
            }
        );
        for body in [
            br#"{}"#.as_slice(),
            br#"{"data":[],"request_id":"req-empty"}"#.as_slice(),
            br#"{"data":[{"code":"EM_999"}],"request_id":"req-wrong"}"#.as_slice(),
            br#"{"data":[{"code":"EM_104"}],"request_id":"contains space"}"#.as_slice(),
        ] {
            assert_eq!(
                classify_response(200, None, body),
                DeliveryOutcome::Unknown {
                    reason: UnknownReason::MalformedSuccess
                }
            );
        }
        assert_eq!(
            classify_response(400, None, b"private provider body"),
            DeliveryOutcome::Rejected { status: 400 }
        );
        for status in [408, 409, 429] {
            assert_eq!(
                classify_response(status, None, b"ignored"),
                DeliveryOutcome::Unknown {
                    reason: UnknownReason::AmbiguousStatus
                }
            );
        }
        assert_eq!(
            classify_response(503, None, b"ignored"),
            DeliveryOutcome::Unknown {
                reason: UnknownReason::ProviderUnavailable
            }
        );
        assert_eq!(
            classify_response(200, Some((MAX_RESPONSE_BYTES + 1) as u64), b""),
            DeliveryOutcome::Unknown {
                reason: UnknownReason::ResponseTooLarge
            }
        );
    }
}
