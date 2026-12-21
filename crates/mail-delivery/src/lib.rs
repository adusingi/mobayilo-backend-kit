//! Pure request preparation and response classification for one transactional email.
//!
//! The default feature set has no async runtime or network client and is intended
//! to compile for `wasm32-unknown-unknown`. The optional `native` feature adds the
//! fixed-endpoint HTTPS adapter. Applications retain ownership of credentials,
//! queues, expiry, retries, durable receipts, and all authentication policy.
//!
//! Modules: `request` validates input and builds the provider request,
//! `response` classifies the provider answer, `mailbox` checks addresses.

#![forbid(unsafe_code)]

use std::fmt;

mod mailbox;
#[cfg(feature = "native")]
mod native;
mod request;
mod response;

#[cfg(feature = "native")]
pub use native::{NativeInitError, NativeTransport};
pub use request::{MailConfig, Message, PreparedRequest};
pub use response::{DeliveryOutcome, ProviderRequestId, UnknownReason, classify_response};

/// The only provider destination supported by this package.
pub const PROVIDER_ENDPOINT: &str = "https://cpaas.zoho.com/v1.1/email";
/// Aggregate bound for message metadata and the text/HTML alternatives.
pub const MAX_MESSAGE_BYTES: usize = 16 * 1024;
/// Maximum serialized provider request size.
pub const MAX_REQUEST_BYTES: usize = MAX_MESSAGE_BYTES * 2 + 1024;
/// Maximum provider response body examined by the classifier.
pub const MAX_RESPONSE_BYTES: usize = 16 * 1024;

/// Non-secret invalid-input category. It never contains rejected input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvalidInput {
    /// The send key is not 16 to 512 bytes of `[A-Za-z0-9_.+/-]`.
    Credential,
    /// The sender is not a canonical, lowercase, non-synthetic mailbox.
    Sender,
    /// The application namespace is not 1 to 64 bytes of `[a-z0-9.:_-]`.
    ApplicationNamespace,
    /// The message id is not 1 to 128 bytes of `[a-z0-9.:_-]`.
    MessageId,
    /// The recipient is not a canonical, lowercase, non-synthetic mailbox.
    Recipient,
    /// The subject is empty, longer than 998 bytes or has a control character.
    Subject,
    /// The text body is empty or contains a NUL byte.
    Text,
    /// The HTML body is present but empty, or contains a NUL byte.
    Html,
    /// Sender, id, recipient, subject and bodies together exceed the message bound.
    MessageTooLarge,
    /// The serialized provider request exceeds [`MAX_REQUEST_BYTES`].
    RequestTooLarge,
    /// The host gave no remaining time, so no request was made.
    Expired,
}

impl fmt::Display for InvalidInput {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("invalid mail delivery input")
    }
}

impl std::error::Error for InvalidInput {}

#[cfg(test)]
mod tests;
