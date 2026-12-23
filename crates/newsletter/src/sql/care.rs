//! The statements to send and to care for a list: the confirmed
//! subscribers in pages, the counts by state, the forget of one address,
//! and the prune of old pending rows.

use super::{MAX_ID, Statement, Value};
use crate::subscription::{check_address, check_list, mailbox};
use crate::{Error, check_time};

/// The largest page of [`confirmed_page`].
pub const MAX_PAGE_ROWS: u32 = 1_000;

/// One page of the confirmed subscribers of a list, by id: the ids above
/// `?2`, at most `?3` rows. `?1` list. Returns `id`, `address`, `name`
/// (`NULL` when none). For the next page, bind the last `id` as `?2`; an
/// empty page is the end. Each page reads at most `?3` rows of the index.
pub const CONFIRMED_PAGE: &str = "SELECT id, address, name FROM newsletter_subscribers \
WHERE list = ?1 AND state = 'confirmed' AND id > ?2 ORDER BY id LIMIT ?3";

/// The number of rows of each state of a list, in ONE statement, so the
/// numbers agree with each other. `?1` list. Returns `state` and
/// `subscribers`; a state without rows has no row. It reads one index entry
/// per row of the list: run it on an admin page, not on each request.
pub const COUNT_BY_STATE: &str = "SELECT state, count(*) AS subscribers \
FROM newsletter_subscribers WHERE list = ?1 GROUP BY state ORDER BY state";

/// Deletes every row of an inbox, in every list: a request to be forgotten.
/// `?1` mailbox ([`crate::Subscription::mailbox`]), so every alias of the
/// inbox goes. The send limits of the inbox go too. Its old links then
/// change nothing.
pub const FORGET: &str = "DELETE FROM newsletter_subscribers WHERE mailbox = ?1";

/// Deletes the pending rows whose newest confirmation email is older than
/// `?1`. Confirmed and unsubscribed rows stay. A row that was ever
/// unsubscribed is never `pending` again, so the record of an unsubscribe
/// stays.
pub const PRUNE_PENDING: &str = "DELETE FROM newsletter_subscribers \
WHERE state = 'pending' AND token_at < ?1";

/// The age after which [`prune`] deletes a pending row: 30 days, equal to
/// the longest validity of a confirmation link
/// ([`super::MAX_VALID_DAYS`]), so a prune never deletes a link that still
/// works.
pub const PRUNE_KEEP_SECONDS: i64 = super::MAX_VALID_DAYS as i64 * 86_400;

/// [`CONFIRMED_PAGE`] for `list`: the ids above `after` (0 for the first
/// page), at most `limit` rows.
///
/// # Errors
///
/// [`Error::InvalidList`]; [`Error::InvalidPolicy`] unless `after` is 0 to
/// [`MAX_ID`] and `limit` is 1 to [`MAX_PAGE_ROWS`].
pub fn confirmed_page(list: &str, after: i64, limit: u32) -> Result<Statement<'_>, Error> {
    check_list(list)?;
    if !(0..=MAX_ID).contains(&after) || !(1..=MAX_PAGE_ROWS).contains(&limit) {
        return Err(Error::InvalidPolicy);
    }
    Ok(Statement::new(
        CONFIRMED_PAGE,
        vec![
            Value::Text(list),
            Value::Integer(after),
            Value::Integer(i64::from(limit)),
        ],
    ))
}

/// [`COUNT_BY_STATE`] for `list`.
///
/// # Errors
///
/// [`Error::InvalidList`].
pub fn count_by_state(list: &str) -> Result<Statement<'_>, Error> {
    check_list(list)?;
    Ok(Statement::new(COUNT_BY_STATE, vec![Value::Text(list)]))
}

/// The mailbox of a forget, as the table stores it. Deliberately without
/// `Debug`.
pub struct Forget {
    mailbox: String,
}

impl Forget {
    /// [`FORGET`] with its parameter. Run it as one statement.
    pub fn statement(&self) -> Statement<'_> {
        Statement::new(FORGET, vec![Value::Text(&self.mailbox)])
    }
}

/// The forget of the inbox of `address` (any of its aliases) in every list.
///
/// # Errors
///
/// [`Error::InvalidAddress`] when `mail-delivery` does not accept the
/// address, or its local part is empty without the `+tag`: such an address
/// is never stored.
pub fn forget(address: &str) -> Result<Forget, Error> {
    Ok(Forget {
        mailbox: mailbox(&check_address(address)?)?,
    })
}

/// [`PRUNE_PENDING`] at `now`: deletes the pending rows older than
/// [`PRUNE_KEEP_SECONDS`].
///
/// # Errors
///
/// [`Error::InvalidTime`] when `now` is not Unix seconds.
pub fn prune(now: i64) -> Result<Statement<'static>, Error> {
    check_time(now)?;
    Ok(Statement::new(
        PRUNE_PENDING,
        vec![Value::Integer(now.saturating_sub(PRUNE_KEEP_SECONDS))],
    ))
}
