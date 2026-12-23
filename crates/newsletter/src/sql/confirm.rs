//! The confirm batch, its policy, and the reader of its results.

use super::{Statement, Value};
use crate::subscription::check_list;
use crate::{ConfirmLink, Consent, Error, NewsletterKeys, check_post, check_time};

/// The shortest validity of a confirmation link, in days: a person who
/// reads email once a day can still confirm.
pub const MIN_VALID_DAYS: u32 = 2;
/// The longest validity of a confirmation link, in days: equal to the age
/// at which [`super::prune`] deletes a pending row.
pub const MAX_VALID_DAYS: u32 = 30;

/// How long a confirmation link works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConfirmPolicy {
    valid_days: u32,
}

impl ConfirmPolicy {
    /// 7 days.
    pub const DEFAULT: Self = Self { valid_days: 7 };

    /// Another validity.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidPolicy`] unless `valid_days` is [`MIN_VALID_DAYS`]
    /// to [`MAX_VALID_DAYS`].
    pub const fn new(valid_days: u32) -> Result<Self, Error> {
        if valid_days < MIN_VALID_DAYS || valid_days > MAX_VALID_DAYS {
            return Err(Error::InvalidPolicy);
        }
        Ok(Self { valid_days })
    }

    /// The validity in days, for the text of the email.
    pub const fn valid_days(self) -> u32 {
        self.valid_days
    }

    pub(crate) fn valid_seconds(self) -> i64 {
        i64::from(self.valid_days) * 86_400
    }
}

impl Default for ConfirmPolicy {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Statement 1 of the confirm batch: a `pending` or `unsubscribed` row
/// becomes `confirmed`, only for the newest token of the row, while it is
/// younger than the validity. It writes the name and the consent version of
/// the confirm `POST` ([`Consent`]) and clears `unsubscribed_at`. A
/// confirmed row is not written. An unsubscribe clears the token, so only a
/// confirmation email that went out after the unsubscribe confirms. `?1`
/// token digest, `?2` list, `?3` now (Unix seconds), `?4` validity in
/// seconds, `?5` name or `NULL`, `?6` consent version. Returns `id`; one
/// row: confirmed now.
pub const CONFIRM: &str = "UPDATE newsletter_subscribers \
SET state = 'confirmed', confirmed_at = ?3, unsubscribed_at = NULL, name = ?5, consent = ?6 \
WHERE token_digest = ?1 AND list = ?2 AND state <> 'confirmed' AND token_at > ?3 - ?4 \
RETURNING id";

/// Statement 2 of the confirm batch: whether the row of this token is
/// confirmed, after statement 1. `?1` token digest, `?2` list. One row:
/// confirmed (now or before).
pub const FIND_CONFIRMED: &str = "SELECT id FROM newsletter_subscribers \
WHERE token_digest = ?1 AND list = ?2 AND state = 'confirmed'";

/// The confirm of one link: two statements for ONE D1 `batch` (one
/// transaction on SQLite), and the reader of their results. Deliberately
/// without `Debug` and `Clone`: it holds a keyed digest and a name.
pub struct Confirm<'a> {
    list: &'a str,
    consent: &'a Consent,
    digest: [u8; 32],
    now: i64,
    valid_seconds: i64,
}

/// The confirm batch for `link` of `list`, only for a `POST` (the button
/// of the confirm page): mail scanners open links, and a `GET` changes
/// nothing. `consent` holds the name field and the consent version of that
/// page: the person who has the inbox decides them.
///
/// # Errors
///
/// [`Error::NotPost`] for another method, [`Error::InvalidList`],
/// [`Error::InvalidTime`] when `now` is not Unix seconds.
pub fn confirm<'a>(
    keys: &NewsletterKeys,
    list: &'a str,
    link: &ConfirmLink,
    consent: &'a Consent,
    method: &str,
    policy: ConfirmPolicy,
    now: i64,
) -> Result<Confirm<'a>, Error> {
    check_post(method)?;
    check_list(list)?;
    check_time(now)?;
    Ok(Confirm {
        list,
        consent,
        digest: keys.confirm_digest(list, &link.token),
        now,
        valid_seconds: policy.valid_seconds(),
    })
}

impl Confirm<'_> {
    /// The statements, in order: [`CONFIRM`], then [`FIND_CONFIRMED`]. Run
    /// them as ONE batch, never one by one.
    pub fn statements(&self) -> [Statement<'_>; 2] {
        [
            Statement::new(
                CONFIRM,
                vec![
                    Value::Blob(&self.digest),
                    Value::Text(self.list),
                    Value::Integer(self.now),
                    Value::Integer(self.valid_seconds),
                    self.consent
                        .name
                        .as_deref()
                        .map_or(Value::Null, Value::Text),
                    Value::Text(&self.consent.version),
                ],
            ),
            Statement::new(
                FIND_CONFIRMED,
                vec![Value::Blob(&self.digest), Value::Text(self.list)],
            ),
        ]
    }

    /// The decision from the number of rows of **each** statement of the
    /// batch, in order, or `Err(())` when the batch failed.
    ///
    /// | Rows | Decision |
    /// | --- | --- |
    /// | `[1, 1]` | [`ConfirmDecision::Confirmed`] |
    /// | `[0, 1]` | [`ConfirmDecision::AlreadyConfirmed`] |
    /// | `[0, 0]` | [`ConfirmDecision::LinkDoesNotWork`] |
    /// | anything else, or `Err` | [`ConfirmDecision::Unavailable`] |
    pub fn decide(&self, rows: Result<&[usize], ()>) -> ConfirmDecision {
        match rows {
            Ok([1, 1]) => ConfirmDecision::Confirmed,
            Ok([0, 1]) => ConfirmDecision::AlreadyConfirmed,
            Ok([0, 0]) => ConfirmDecision::LinkDoesNotWork,
            Ok(_) | Err(()) => ConfirmDecision::Unavailable,
        }
    }
}

/// What the confirm batch decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmDecision {
    /// Confirmed now: "You are on the list."
    Confirmed,
    /// This link was already used: "You are already on the list."
    AlreadyConfirmed,
    /// The link is older than the validity, a newer link was sent, the
    /// person unsubscribed after it or was forgotten, or the token is
    /// unknown: "This link does not work any more. Subscribe again to get a
    /// new one."
    LinkDoesNotWork,
    /// The storage failed: nothing changed for sure; "Try again later."
    Unavailable,
}
