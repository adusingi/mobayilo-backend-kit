//! Private message content and its validation.

use crate::InvalidInput;
use crate::display::is_display_text;
use crate::mailbox::{bounded_opaque, canonical_production_mailbox};

const MAX_MESSAGE_ID_BYTES: usize = 128;
const MAX_SUBJECT_BYTES: usize = 998;

/// Private message content. Deliberately not `Debug` or `Display`.
pub struct Message {
    pub(crate) id: String,
    pub(crate) recipient: String,
    pub(crate) subject: String,
    pub(crate) text: String,
    pub(crate) html: Option<String>,
    pub(crate) reply_to: Option<String>,
}

impl Message {
    /// Validates and builds one message. `id` is the caller's opaque, stable
    /// message id (1 to 128 bytes of `[a-z0-9.:_-]`); with the application
    /// namespace it forms the [`crate::PreparedRequest::client_reference`]. The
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
            reply_to: None,
        };
        message.validate()?;
        Ok(message)
    }

    /// Sets the mailbox that a reply goes to, for example the visitor of a
    /// contact form. It has the check of the recipient: a canonical
    /// lowercase mailbox on a real domain, without a display name. The error
    /// is [`InvalidInput::ReplyTo`]; it never contains the value.
    pub fn with_reply_to(mut self, mailbox: impl Into<String>) -> Result<Self, InvalidInput> {
        let mailbox = mailbox.into();
        if canonical_production_mailbox(&mailbox).is_none() {
            return Err(InvalidInput::ReplyTo);
        }
        self.reply_to = Some(mailbox);
        Ok(self)
    }

    pub(crate) fn validate(&self) -> Result<(), InvalidInput> {
        if !bounded_opaque(&self.id, MAX_MESSAGE_ID_BYTES) {
            return Err(InvalidInput::MessageId);
        }
        if canonical_production_mailbox(&self.recipient).is_none() {
            return Err(InvalidInput::Recipient);
        }
        if self
            .reply_to
            .as_ref()
            .is_some_and(|mailbox| canonical_production_mailbox(mailbox).is_none())
        {
            return Err(InvalidInput::ReplyTo);
        }
        if self.subject.is_empty()
            || self.subject.len() > MAX_SUBJECT_BYTES
            || !is_display_text(&self.subject)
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
