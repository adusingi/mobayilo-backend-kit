//! Private message content and its validation.

use crate::InvalidInput;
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
        };
        message.validate()?;
        Ok(message)
    }

    pub(crate) fn validate(&self) -> Result<(), InvalidInput> {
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
