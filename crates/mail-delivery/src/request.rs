//! The prepared HTTP request that a host sends with its own client, and the
//! checks that every provider shares.

use crate::display::display_name;
use crate::mailbox::{bounded_opaque, canonical_production_mailbox};
use crate::response::{classify_mailpit_response, classify_response};
use crate::{
    DeliveryOutcome, InvalidInput, MAX_MESSAGE_BYTES, MAX_REQUEST_BYTES, MAX_SENDER_NAME_BYTES,
    Message,
};
use sha2::{Digest, Sha256};

const MAX_NAMESPACE_BYTES: usize = 64;
const JSON: &str = "application/json";

/// Which HTTP API a prepared request targets. Not secret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    /// The ZeptoMail send API (production).
    ZeptoMail,
    /// A local Mailpit send API (development and tests).
    Mailpit,
}

/// A validated HTTP `POST` for one provider: the transport port. The host
/// sends [`Self::endpoint`] with [`Self::headers`] and [`Self::body`] using
/// any client (a Worker `fetch`, the `native` feature, a test fake) and passes
/// the answer to [`Self::classify`]. Deliberately not `Debug` or `Display`:
/// the body holds the recipient and content, and a header holds the token.
pub struct PreparedRequest {
    pub(crate) provider: Provider,
    pub(crate) endpoint: String,
    pub(crate) authorization: Option<String>,
    pub(crate) body: Vec<u8>,
    pub(crate) client_reference: String,
}

impl PreparedRequest {
    /// Returns the provider this request targets.
    pub fn provider(&self) -> Provider {
        self.provider
    }

    /// Returns the validated URL to `POST` to.
    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    /// Returns the secret `Authorization` value (`Zoho-enczapikey <token>`)
    /// for ZeptoMail, or `None` for Mailpit, which takes no credential.
    pub fn authorization(&self) -> Option<&str> {
        self.authorization.as_deref()
    }

    /// Returns every header to send, as `(name, value)` pairs with lowercase
    /// names: `content-type`, `accept` and, for ZeptoMail, the secret
    /// `authorization`. Never log the values.
    pub fn headers(&self) -> impl Iterator<Item = (&'static str, &str)> {
        [("content-type", JSON), ("accept", JSON)]
            .into_iter()
            .chain(self.authorization().map(|value| ("authorization", value)))
    }

    /// Returns the bounded JSON body. It holds private content: never log it.
    pub fn body(&self) -> &[u8] {
        &self.body
    }

    /// Returns the non-secret, app-scoped correlation value. This is not an
    /// idempotency key and does not establish provider deduplication.
    pub fn client_reference(&self) -> &str {
        &self.client_reference
    }

    /// Classifies the fully captured answer with the rules of this
    /// request's provider. The body is not retained.
    pub fn classify(
        &self,
        status: u16,
        content_length: Option<u64>,
        body: &[u8],
    ) -> DeliveryOutcome {
        match self.provider {
            Provider::ZeptoMail => classify_response(status, content_length, body),
            Provider::Mailpit => classify_mailpit_response(status, content_length, body),
        }
    }
}

/// Checks the sender and application namespace that every provider shares.
pub(crate) fn check_sender_namespace(sender: &str, namespace: &str) -> Result<(), InvalidInput> {
    if canonical_production_mailbox(sender).is_none() {
        return Err(InvalidInput::Sender);
    }
    if !bounded_opaque(namespace, MAX_NAMESPACE_BYTES) {
        return Err(InvalidInput::ApplicationNamespace);
    }
    Ok(())
}

/// Checks a sender display name ([`InvalidInput::SenderName`]).
pub(crate) fn check_sender_name(name: String) -> Result<String, InvalidInput> {
    if display_name(&name, MAX_SENDER_NAME_BYTES) {
        Ok(name)
    } else {
        Err(InvalidInput::SenderName)
    }
}

/// Validates the message and the aggregate size bound before serializing.
pub(crate) fn check_message(
    sender: &str,
    sender_name: Option<&str>,
    message: &Message,
) -> Result<(), InvalidInput> {
    message.validate()?;
    let total = [
        sender.len(),
        sender_name.map_or(0, str::len),
        message.id.len(),
        message.recipient.len(),
        message.reply_to.as_ref().map_or(0, String::len),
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
    Ok(())
}

/// Serializes `body` and applies [`MAX_REQUEST_BYTES`].
pub(crate) fn bounded_json(body: &impl serde::Serialize) -> Result<Vec<u8>, InvalidInput> {
    let body = serde_json::to_vec(body).map_err(|_| InvalidInput::RequestTooLarge)?;
    if body.len() > MAX_REQUEST_BYTES {
        return Err(InvalidInput::RequestTooLarge);
    }
    Ok(body)
}

/// `mail-<sha256(namespace NUL id)>`: scoped to the application, and free
/// of the recipient and content.
pub(crate) fn client_reference(namespace: &str, message_id: &str) -> String {
    let mut digest = Sha256::new();
    digest.update(namespace.as_bytes());
    digest.update([0]);
    digest.update(message_id.as_bytes());
    let digest = digest.finalize();
    format!("mail-{digest:x}")
}
