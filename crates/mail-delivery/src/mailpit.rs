//! Mailpit configuration and request body (development and tests only).

use crate::endpoint::mailpit_send_url;
use crate::request::{
    bounded_json, check_message, check_sender_name, check_sender_namespace, client_reference,
};
use crate::{InvalidInput, Message, PreparedRequest, Provider};
use serde::Serialize;
use std::fmt;

/// A local Mailpit, reached over its HTTP send API (never SMTP). Only a
/// loopback base URL is accepted. Its `Debug` hides the sender.
#[derive(Clone)]
pub struct MailpitConfig {
    send_url: String,
    sender: String,
    sender_name: Option<String>,
    application_namespace: String,
}

impl fmt::Debug for MailpitConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MailpitConfig")
            .field("send_url", &self.send_url)
            .field("application_namespace", &self.application_namespace)
            .finish_non_exhaustive()
    }
}

impl MailpitConfig {
    /// Builds the configuration. `base_url` is Mailpit's web address, for
    /// example `http://127.0.0.1:8025`; the host must be `127.0.0.1`, `[::1]`
    /// or `localhost`, or the error is [`InvalidInput::MailpitUrl`].
    pub fn new(
        base_url: &str,
        sender: impl Into<String>,
        application_namespace: impl Into<String>,
    ) -> Result<Self, InvalidInput> {
        let send_url = mailpit_send_url(base_url)?;
        let sender = sender.into();
        let application_namespace = application_namespace.into();
        check_sender_namespace(&sender, &application_namespace)?;
        Ok(Self {
            send_url,
            sender,
            sender_name: None,
            application_namespace,
        })
    }

    /// Sets the sender display name (`From.Name`). The error is
    /// [`InvalidInput::SenderName`].
    pub fn with_sender_name(mut self, name: impl Into<String>) -> Result<Self, InvalidInput> {
        self.sender_name = Some(check_sender_name(name.into())?);
        Ok(self)
    }

    /// Returns the send URL, `<base>/api/v1/send`.
    pub fn send_url(&self) -> &str {
        &self.send_url
    }

    /// Validates and serializes exactly one Mailpit request without I/O.
    pub fn prepare(&self, message: &Message) -> Result<PreparedRequest, InvalidInput> {
        let sender_name = self.sender_name.as_deref();
        check_message(&self.sender, sender_name, message)?;
        let body = bounded_json(&RequestBody {
            from: Address::new(&self.sender, sender_name),
            to: [Address::new(&message.recipient, None)],
            reply_to: message
                .reply_to
                .as_deref()
                .map(|mailbox| [Address::new(mailbox, None)]),
            subject: &message.subject,
            text: &message.text,
            html: message.html.as_deref(),
        })?;
        Ok(PreparedRequest {
            provider: Provider::Mailpit,
            endpoint: self.send_url.clone(),
            authorization: None,
            body,
            client_reference: client_reference(&self.application_namespace, &message.id),
        })
    }
}

#[derive(Serialize)]
struct Address<'a> {
    #[serde(rename = "Email")]
    email: &'a str,
    #[serde(rename = "Name", skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
}

impl<'a> Address<'a> {
    fn new(email: &'a str, name: Option<&'a str>) -> Self {
        Self { email, name }
    }
}

#[derive(Serialize)]
struct RequestBody<'a> {
    #[serde(rename = "From")]
    from: Address<'a>,
    #[serde(rename = "To")]
    to: [Address<'a>; 1],
    #[serde(rename = "ReplyTo", skip_serializing_if = "Option::is_none")]
    reply_to: Option<[Address<'a>; 1]>,
    #[serde(rename = "Subject")]
    subject: &'a str,
    #[serde(rename = "Text")]
    text: &'a str,
    #[serde(rename = "HTML", skip_serializing_if = "Option::is_none")]
    html: Option<&'a str>,
}
