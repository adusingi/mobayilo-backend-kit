//! Pure request preparation and response classification for one transactional email.
//!
//! The transport port is three steps: [`MailTransport::prepare`] builds a
//! [`PreparedRequest`] (URL, headers, JSON body) without I/O, the host sends
//! it with its own HTTP client, and [`PreparedRequest::classify`] turns the
//! answer into a [`DeliveryOutcome`]. Providers: the ZeptoMail HTTP API and,
//! for development, a loopback Mailpit over HTTP. Never SMTP.
//!
//! The default feature set has no async runtime or network client and
//! compiles for `wasm32-unknown-unknown`, so a Cloudflare Worker sends with
//! its own `fetch`. The optional `native` feature adds a reqwest adapter.
//! Applications retain ownership of credentials, queues, expiry, retries,
//! durable receipts, and all authentication policy.
//!
//! Modules: `endpoint` validates URLs, `message` validates content,
//! `zeptomail` and `mailpit` build the provider requests, `request` holds the
//! prepared request, `response` classifies answers, `transport` applies the
//! selection rule, `mailbox` checks addresses, `display` holds the rule for
//! display text ([`is_display_text`], [`clean_display_text`]) and checks the sender
//! name and the subject.

#![forbid(unsafe_code)]

use std::fmt;

mod display;
mod endpoint;
mod mailbox;
mod mailpit;
mod message;
#[cfg(feature = "native")]
mod native;
mod request;
mod response;
mod transport;
mod zeptomail;

pub use display::{clean_display_text, is_display_text};
pub use endpoint::ZeptoMailEndpoint;
pub use mailpit::MailpitConfig;
pub use message::Message;
#[cfg(feature = "native")]
pub use native::{NativeInitError, NativeTransport, REQUEST_TIMEOUT};
pub use request::{PreparedRequest, Provider};
pub use response::{
    DeliveryOutcome, ProviderRequestId, UnknownReason, classify_mailpit_response, classify_response,
};
pub use transport::{
    Deployment, EMAIL_FROM_NAME_VAR, EMAIL_FROM_VAR, MAILPIT_ENABLED_VAR, MAILPIT_URL_VAR,
    MailTransport, ZEPTOMAIL_TOKEN_VAR,
};
pub use zeptomail::MailConfig;

/// The default ZeptoMail send endpoint.
pub const ZEPTOMAIL_ENDPOINT: &str = "https://api.zeptomail.com/v1.1/email";
/// Longest accepted sender display name, in bytes.
pub const MAX_SENDER_NAME_BYTES: usize = 80;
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
    /// The reply-to mailbox fails the check of [`Self::Recipient`].
    ReplyTo,
    /// The sender display name is empty, longer than
    /// [`MAX_SENDER_NAME_BYTES`], has a space at either end, or breaks the
    /// rule for display text: a control character, U+2028, U+2029, an
    /// invisible character (U+00AD, U+180E, U+200B, U+2060 to U+2064,
    /// U+FEFF), U+061C, a bidi embedding, override or isolate (U+202A to
    /// U+202E, U+2066 to U+2069), a blank-looking character (U+115F,
    /// U+1160, U+3164, U+FFA0, U+206A to U+206F, U+FFF9 to U+FFFB, U+2800)
    /// or a tag character (U+E0000 to U+E007F).
    SenderName,
    /// The subject is empty, longer than 998 bytes, or breaks the rule for
    /// display text of [`Self::SenderName`].
    Subject,
    /// The text body is empty or contains a NUL byte.
    Text,
    /// The HTML body is present but empty, or contains a NUL byte.
    Html,
    /// Sender, sender name, id, recipient, reply-to, subject and bodies
    /// together exceed the message bound.
    MessageTooLarge,
    /// The serialized provider request exceeds [`MAX_REQUEST_BYTES`].
    RequestTooLarge,
    /// The host gave no remaining time, so no request was made.
    Expired,
    /// The ZeptoMail endpoint is not `https` (or `http` on a loopback host),
    /// or has user info, a query, a fragment or an unusual character.
    Endpoint,
    /// The Mailpit URL is malformed, blank, missing while Mailpit is
    /// enabled, or its host is not loopback.
    MailpitUrl,
    /// `MAILPIT_URL` is set, but `MAILPIT_ENABLED` is not `true`.
    MailpitDisabled,
    /// `MAILPIT_ENABLED` is neither `true` nor `false`.
    MailpitSwitch,
    /// Mailpit is enabled, but the host declared production.
    MailpitInProduction,
    /// No mail provider is configured, so no request was made.
    NotConfigured,
}

impl fmt::Display for InvalidInput {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("invalid mail delivery input")
    }
}

impl std::error::Error for InvalidInput {}

#[cfg(test)]
mod tests;
