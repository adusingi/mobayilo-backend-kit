//! The unsubscribe statement.

use super::{Statement, Value};
use crate::{Error, UnsubscribeLink, check_post, check_time};

/// Unsubscribes the subscriber of a checked link: `state` becomes
/// `unsubscribed`, and the confirmation token is cleared, so an old
/// confirmation link never subscribes the person again. A row that is
/// already unsubscribed is not written. A row that no longer exists (a
/// forget) changes nothing. Both are a success: show "You are unsubscribed".
///
/// `?1` id, `?2` list, `?3` now (Unix seconds). Returns no row.
pub const UNSUBSCRIBE: &str = "UPDATE newsletter_subscribers \
SET state = 'unsubscribed', unsubscribed_at = ?3, token_digest = NULL, token_at = NULL \
WHERE id = ?1 AND list = ?2 AND state <> 'unsubscribed'";

/// [`UNSUBSCRIBE`] for `link`, only for a `POST`: the button of the page,
/// or the one-click `POST` of a mail client (RFC 8058). The crate does not
/// read the body: the link alone identifies the subscriber, so the body
/// `List-Unsubscribe=One-Click` works as `multipart/form-data` and as
/// `application/x-www-form-urlencoded`. Run it as one statement; any
/// result without an error is a success. Answer `200` with a page, never a
/// redirect (RFC 8058, section 3).
///
/// # Errors
///
/// [`Error::NotPost`] for another method: the page of a `GET` changes
/// nothing. [`Error::InvalidTime`] when `now` is not Unix seconds.
pub fn unsubscribe<'a>(
    link: &'a UnsubscribeLink,
    method: &str,
    now: i64,
) -> Result<Statement<'a>, Error> {
    check_post(method)?;
    check_time(now)?;
    Ok(Statement::new(
        UNSUBSCRIBE,
        vec![
            Value::Integer(link.id),
            Value::Text(&link.list),
            Value::Integer(now),
        ],
    ))
}
