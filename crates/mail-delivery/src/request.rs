//! Application configuration, message validation and the prepared provider request.

use crate::mailbox::{bounded_opaque, canonical_production_mailbox};
use crate::{InvalidInput, MAX_MESSAGE_BYTES, MAX_REQUEST_BYTES, PROVIDER_ENDPOINT};
use serde::Serialize;
use sha2::{Digest, Sha256};

const MAX_NAMESPACE_BYTES: usize = 64;
const MAX_MESSAGE_ID_BYTES: usize = 128;
const MAX_SUBJECT_BYTES: usize = 998;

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
    /// Validates and builds one message. `id` is the caller's opaque, stable
    /// message id (1 to 128 bytes of `[a-z0-9.:_-]`); with the application
    /// namespace it forms the [`PreparedRequest::client_reference`]. The
    /// recipient must be a canonical lowercase mailbox on a real domain. The
    /// error says only which field failed; it never contains the value.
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
    /// Returns [`PROVIDER_ENDPOINT`], the only destination for this request.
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

fn client_reference(namespace: &str, message_id: &str) -> String {
    let mut digest = Sha256::new();
    digest.update(namespace.as_bytes());
    digest.update([0]);
    digest.update(message_id.as_bytes());
    let digest = digest.finalize();
    format!("mail-{digest:x}")
}
