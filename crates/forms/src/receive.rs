//! The layers of one `POST` in their order, and the typed answer:
//! [`Accepted`] or a [`Refusal`].

use crate::entry::{Checked, Entry};
use crate::read::{self, ReadError};
use crate::stamp::{StampCheck, StampPolicy};
use crate::{Error, Form, FormKeys, check_time};

/// Why a `POST` is refused. Nothing was sent for any of them.
///
/// What to show: never "sent". A person can be behind each one (a page
/// that was open too long, a password manager that filled the trap), and a
/// person who reads "sent" loses the message. [`Refusal::entry`] gives the
/// typed values when the page can show them again.
#[derive(Debug)]
pub enum Refusal {
    /// Not from this site (`Sec-Fetch-Site`, `Origin`). Status 403.
    CrossSite,
    /// The body is larger than the form allows, or has no
    /// `Content-Length`. Status 413.
    TooLarge,
    /// A field comes twice. Status 400.
    Malformed,
    /// The trap field has a value. A password manager can do this for a
    /// person: show the values again with a new stamp (and an empty trap),
    /// and say that the message was not sent. Status 400.
    Trap(Entry),
    /// The stamp is missing, changed, of another form or of another key
    /// (for example a page that was open during a change of the master
    /// key). Show the values again with a new stamp, and say that the
    /// message was not sent. Status 400.
    BadStamp(Entry),
    /// The form came back less than the shortest time after the page was
    /// made. Not proof of a bot: show the values again with a new stamp and
    /// ask the person to send again. Status 422.
    TooFast(Entry),
    /// The form came back more than the longest time after the page was
    /// made. Show the values again with a new stamp. Status 422.
    TooOld(Entry),
    /// One or more fields have a problem. Show the values again with the
    /// problems and a new stamp. Status 422.
    Invalid(Entry),
}

impl Refusal {
    /// The HTTP status of the answer.
    pub fn status(&self) -> u16 {
        match self {
            Self::CrossSite => 403,
            Self::TooLarge => 413,
            Self::Malformed | Self::Trap(_) | Self::BadStamp(_) => 400,
            Self::TooFast(_) | Self::TooOld(_) | Self::Invalid(_) => 422,
        }
    }

    /// The typed values, for the refusals that show the form again.
    pub fn entry(&self) -> Option<&Entry> {
        match self {
            Self::Trap(entry)
            | Self::BadStamp(entry)
            | Self::TooFast(entry)
            | Self::TooOld(entry)
            | Self::Invalid(entry) => Some(entry),
            _ => None,
        }
    }
}

/// A `POST` that passed every layer of [`Form::receive`]. Record it
/// ([`crate::sql::record`]) before the send. Its `Debug` shows only the
/// form name.
pub struct Accepted {
    form: Form,
    values: Checked,
    nonce: [u8; 16],
    turnstile: Option<String>,
}

impl Accepted {
    /// The form.
    pub fn form(&self) -> &Form {
        &self.form
    }

    /// The checked values.
    pub fn values(&self) -> &Checked {
        &self.values
    }

    /// The Turnstile token of the body (`cf-turnstile-response`), if any,
    /// for [`crate::turnstile::siteverify`].
    pub fn turnstile_token(&self) -> Option<&str> {
        self.turnstile.as_deref()
    }

    pub(crate) fn nonce(&self) -> &[u8] {
        &self.nonce
    }
}

impl std::fmt::Debug for Accepted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Accepted")
            .field("form", &self.form.name())
            .finish_non_exhaustive()
    }
}

impl Form {
    /// Reads and checks one `POST` body at `now` (Unix seconds), after
    /// [`crate::check_request`]. The layers, in order: the size, a field
    /// that comes twice, the trap field, the stamp (signature and form,
    /// then its age), and the fields with their link limits.
    ///
    /// # Errors
    ///
    /// The outer `Err` is [`Error::InvalidTime`] when `now` is not Unix
    /// seconds. The inner `Err` is the [`Refusal`] of the first layer
    /// that refused the body.
    pub fn receive(
        &self,
        keys: &FormKeys,
        body: &[u8],
        now: i64,
        policy: StampPolicy,
    ) -> Result<Result<Accepted, Refusal>, Error> {
        check_time(now)?;
        let posted = match read::read(self, body) {
            Ok(posted) => posted,
            Err(ReadError::TooLarge) => return Ok(Err(Refusal::TooLarge)),
            Err(ReadError::Repeated) => return Ok(Err(Refusal::Malformed)),
        };
        let trapped = posted
            .trap
            .as_deref()
            .is_some_and(|value| !value.is_empty());
        let stamp = posted.stamp.as_deref().unwrap_or("");
        let checked = keys.check_stamp(self.name(), stamp, now, policy);
        // The typed values stay for the page, with the problems of the
        // fields, whatever the reason of a refusal.
        let typed = read::typed(&posted.values);
        let fields = read::check(self, &posted.values);
        let entry = |fields: Result<Checked, Entry>| match fields {
            Err(entry) => entry,
            Ok(_) => Entry::from_parts(self, typed, vec![None; self.fields().len()]),
        };
        if trapped {
            return Ok(Err(Refusal::Trap(entry(fields))));
        }
        Ok(match (checked, fields) {
            (StampCheck::Invalid, fields) => Err(Refusal::BadStamp(entry(fields))),
            (StampCheck::TooFast, fields) => Err(Refusal::TooFast(entry(fields))),
            (StampCheck::TooOld, fields) => Err(Refusal::TooOld(entry(fields))),
            (StampCheck::Valid(_), Err(entry)) => Err(Refusal::Invalid(entry)),
            (StampCheck::Valid(nonce), Ok(values)) => Ok(Accepted {
                form: *self,
                values,
                nonce,
                turnstile: posted.turnstile,
            }),
        })
    }
}
