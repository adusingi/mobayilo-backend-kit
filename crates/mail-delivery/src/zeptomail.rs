//! ZeptoMail configuration and request body.

use crate::request::{
    bounded_json, check_message, check_sender_name, check_sender_namespace, client_reference,
};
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
/// endpoint and namespace only: never the token or the sender.
#[derive(Clone)]
pub struct MailConfig {
    send_key: SendKey,
    sender: String,
    sender_name: Option<String>,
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
    /// without the `Zoho-enczapikey` prefix: 16 to 512 bytes of ASCII
    /// letters, digits and `_ - . + /`, then at most two `=` of Base64
    /// padding. Any other token is [`InvalidInput::Credential`]; the error
    /// names the field only.
    pub fn new(
        send_key: impl Into<String>,
        sender: impl Into<String>,
        application_namespace: impl Into<String>,
    ) -> Result<Self, InvalidInput> {
        let send_key = send_key.into();
        let sender = sender.into();
        let application_namespace = application_namespace.into();
        if !is_send_key(&send_key) {
            return Err(InvalidInput::Credential);
        }
        check_sender_namespace(&sender, &application_namespace)?;
        Ok(Self {
            send_key: SendKey(send_key),
            sender,
            sender_name: None,
            application_namespace,
            endpoint: ZeptoMailEndpoint::default(),
        })
    }

    /// Sets the sender display name (`from.name`), for example the product
    /// name. The error is [`InvalidInput::SenderName`].
    pub fn with_sender_name(mut self, name: impl Into<String>) -> Result<Self, InvalidInput> {
        self.sender_name = Some(check_sender_name(name.into())?);
        Ok(self)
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
        let sender_name = self.sender_name.as_deref();
        check_message(&self.sender, sender_name, message)?;
        let client_reference = client_reference(&self.application_namespace, &message.id);
        let body = bounded_json(&RequestBody {
            from: Address::new(&self.sender, sender_name),
            to: [Recipient {
                email_address: Address::new(&message.recipient, None),
            }],
            reply_to: message
                .reply_to
                .as_deref()
                .map(|mailbox| [Address::new(mailbox, None)]),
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

/// True when `token` has the format of a "Send Mail" token: 16 to 512
/// bytes of ASCII letters, digits and `_ - . + /`, then at most two `=`
/// (Base64 padding, only at the end).
fn is_send_key(token: &str) -> bool {
    let text = token.trim_end_matches('=');
    token.len() - text.len() <= 2
        && (16..=512).contains(&token.len())
        && text.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b'+' | b'/')
        })
}

#[derive(Serialize)]
struct Address<'a> {
    address: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
}

impl<'a> Address<'a> {
    fn new(address: &'a str, name: Option<&'a str>) -> Self {
        Self { address, name }
    }
}

#[derive(Serialize)]
struct Recipient<'a> {
    email_address: Address<'a>,
}

#[derive(Serialize)]
struct RequestBody<'a> {
    from: Address<'a>,
    to: [Recipient<'a>; 1],
    #[serde(skip_serializing_if = "Option::is_none")]
    reply_to: Option<[Address<'a>; 1]>,
    subject: &'a str,
    textbody: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    htmlbody: Option<&'a str>,
    client_reference: &'a str,
    track_opens: bool,
    track_clicks: bool,
}
