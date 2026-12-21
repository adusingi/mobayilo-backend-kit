//! ZeptoMail configuration and request body.

use crate::request::{bounded_json, check_message, check_sender_namespace, client_reference};
use crate::{InvalidInput, Message, PreparedRequest, Provider, ZeptoMailEndpoint};
use serde::Serialize;
use std::fmt;

/// The ZeptoMail "Send Mail" token. It has no `Display`, and its `Debug`
/// prints only `<redacted>`.
#[derive(Clone)]
struct SendKey(String);

impl fmt::Debug for SendKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("<redacted>")
    }
}

/// Application-owned ZeptoMail configuration. Its `Debug` shows the
/// endpoint and namespace only: never the token or the sender mailbox.
#[derive(Clone)]
pub struct MailConfig {
    send_key: SendKey,
    sender: String,
    application_namespace: String,
    endpoint: ZeptoMailEndpoint,
}

impl fmt::Debug for MailConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MailConfig")
            .field("endpoint", &self.endpoint.as_str())
            .field("application_namespace", &self.application_namespace)
            .finish_non_exhaustive()
    }
}

impl MailConfig {
    /// Constructs one application-specific configuration for the default
    /// endpoint ([`crate::ZEPTOMAIL_ENDPOINT`]). `send_key` is the raw token
    /// without the `Zoho-enczapikey` prefix. The error names the field only.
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
        check_sender_namespace(&sender, &application_namespace)?;
        Ok(Self {
            send_key: SendKey(send_key),
            sender,
            application_namespace,
            endpoint: ZeptoMailEndpoint::default(),
        })
    }

    /// Replaces the endpoint, for example with a regional ZeptoMail host or
    /// a loopback test peer.
    #[must_use]
    pub fn with_endpoint(mut self, endpoint: ZeptoMailEndpoint) -> Self {
        self.endpoint = endpoint;
        self
    }

    /// Returns the configured endpoint.
    pub fn endpoint(&self) -> &ZeptoMailEndpoint {
        &self.endpoint
    }

    /// Validates and serializes exactly one ZeptoMail request without I/O.
    pub fn prepare(&self, message: &Message) -> Result<PreparedRequest, InvalidInput> {
        check_message(&self.sender, message)?;
        let client_reference = client_reference(&self.application_namespace, &message.id);
        let body = bounded_json(&RequestBody {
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
        })?;
        Ok(PreparedRequest {
            provider: Provider::ZeptoMail,
            endpoint: self.endpoint.as_str().to_owned(),
            authorization: Some(format!("Zoho-enczapikey {}", self.send_key.0)),
            body,
            client_reference,
        })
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
