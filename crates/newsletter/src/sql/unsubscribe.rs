//! The unsubscribe batch, and the reader of its results.

use super::{Statement, Value};
use crate::{Error, UnsubscribeLink, check_post, check_time};

/// Statement 1 of the unsubscribe batch: `state` becomes `unsubscribed`,
/// and the confirmation token is cleared, so an old confirmation link never
/// subscribes the person again. It also writes a row that is already
/// unsubscribed but has an open token (a confirmation email that went out
/// after the unsubscribe): it clears the token and keeps the first
/// `unsubscribed_at`. Any other unsubscribed row is not written.
///
/// `?1` id, `?2` list, `?3` now (Unix seconds). Returns `id`; one row:
/// unsubscribed now.
pub const UNSUBSCRIBE: &str = "UPDATE newsletter_subscribers \
SET state = 'unsubscribed', \
unsubscribed_at = CASE WHEN state = 'unsubscribed' THEN unsubscribed_at ELSE ?3 END, \
token_digest = NULL, token_at = NULL \
WHERE id = ?1 AND list = ?2 AND (state <> 'unsubscribed' OR token_digest IS NOT NULL) \
RETURNING id";

/// Statement 2 of the unsubscribe batch: whether the row of the link is
/// unsubscribed, after statement 1. `?1` id, `?2` list. One row: the row
/// exists and is unsubscribed; no row: the row no longer exists (a forget).
pub const FIND_UNSUBSCRIBED: &str = "SELECT id FROM newsletter_subscribers \
WHERE id = ?1 AND list = ?2 AND state = 'unsubscribed'";

/// The unsubscribe of one link: two statements for ONE D1 `batch` (one
/// transaction on SQLite), and the reader of their results.
pub struct Unsubscribe<'a> {
    link: &'a UnsubscribeLink,
    now: i64,
}

/// The unsubscribe batch for `link`, only for a `POST`: the button of the
/// page, or the one-click `POST` of a mail client (RFC 8058). The crate
/// does not read the body: the link alone identifies the subscriber, so the
/// body `List-Unsubscribe=One-Click` works as `multipart/form-data` and as
/// `application/x-www-form-urlencoded`. Answer `200` with a page for every
/// decision but [`UnsubscribeDecision::Unavailable`], never a redirect (RFC
/// 8058, section 3).
///
/// # Errors
///
/// [`Error::NotPost`] for another method: the page of a `GET` changes
/// nothing. [`Error::InvalidTime`] when `now` is not Unix seconds.
pub fn unsubscribe<'a>(
    link: &'a UnsubscribeLink,
    method: &str,
    now: i64,
) -> Result<Unsubscribe<'a>, Error> {
    check_post(method)?;
    check_time(now)?;
    Ok(Unsubscribe { link, now })
}

impl Unsubscribe<'_> {
    /// The statements, in order: [`UNSUBSCRIBE`], then
    /// [`FIND_UNSUBSCRIBED`]. Run them as ONE batch, never one by one.
    pub fn statements(&self) -> [Statement<'_>; 2] {
        let (id, list) = (Value::Integer(self.link.id), Value::Text(&self.link.list));
        [
            Statement::new(UNSUBSCRIBE, vec![id, list, Value::Integer(self.now)]),
            Statement::new(FIND_UNSUBSCRIBED, vec![id, list]),
        ]
    }

    /// The decision from the number of rows of **each** statement of the
    /// batch, in order, or `Err(())` when the batch failed.
    ///
    /// | Rows | Decision |
    /// | --- | --- |
    /// | `[1, 1]` | [`UnsubscribeDecision::Unsubscribed`] |
    /// | `[0, 1]` | [`UnsubscribeDecision::AlreadyUnsubscribed`] |
    /// | `[0, 0]` | [`UnsubscribeDecision::NoSuchSubscription`] |
    /// | anything else, or `Err` | [`UnsubscribeDecision::Unavailable`] |
    pub fn decide(&self, rows: Result<&[usize], ()>) -> UnsubscribeDecision {
        match rows {
            Ok([1, 1]) => UnsubscribeDecision::Unsubscribed,
            Ok([0, 1]) => UnsubscribeDecision::AlreadyUnsubscribed,
            Ok([0, 0]) => UnsubscribeDecision::NoSuchSubscription,
            Ok(_) | Err(()) => UnsubscribeDecision::Unavailable,
        }
    }
}

/// What the unsubscribe batch decided. The first three are a `200` page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnsubscribeDecision {
    /// Unsubscribed now: "You are unsubscribed."
    Unsubscribed,
    /// Unsubscribed before: "You are unsubscribed."
    AlreadyUnsubscribed,
    /// The row of the link no longer exists (a forget): "This link is from
    /// an older subscription. Use the link in your newest email." The link
    /// holder has the address already, so this tells a stranger nothing.
    NoSuchSubscription,
    /// The storage failed: nothing changed for sure; "Try again later."
    /// Answer `503`, so a mail client can try again.
    Unavailable,
}
