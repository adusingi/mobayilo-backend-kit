//! The read of the confirm page (`GET`): it changes nothing, and it tells
//! the page at once whether to ask, to say "already confirmed", or to say
//! that the link does not work.

use super::confirm::ConfirmPolicy;
use super::{Statement, Value};
use crate::subscription::check_list;
use crate::{ConfirmLink, Error, NewsletterKeys, check_time};

/// The row of a confirmation link, for the confirm page. `?1` token digest,
/// `?2` list, `?3` now (Unix seconds), `?4` validity in seconds. Returns
/// `confirmed` (1 or 0) and `name` (`NULL` when none): one row for a
/// confirmed row, or for a link that still works; no row otherwise. It
/// reads one row by the unique token index and writes nothing.
pub const CONFIRM_PAGE: &str = "SELECT state = 'confirmed' AS confirmed, name \
FROM newsletter_subscribers WHERE token_digest = ?1 AND list = ?2 \
AND (state = 'confirmed' OR token_at > ?3 - ?4)";

/// The read of one confirm page, and the reader of its result.
/// Deliberately without `Debug` and `Clone`: it holds a keyed digest.
pub struct ConfirmPage<'a> {
    list: &'a str,
    digest: [u8; 32],
    now: i64,
    valid_seconds: i64,
}

/// The read of the confirm page for `link` of `list`, for the `GET`. Use
/// the same `policy` as for [`super::confirm`].
///
/// # Errors
///
/// [`Error::InvalidList`]; [`Error::InvalidTime`] when `now` is not Unix
/// seconds.
pub fn confirm_page<'a>(
    keys: &NewsletterKeys,
    list: &'a str,
    link: &ConfirmLink,
    policy: ConfirmPolicy,
    now: i64,
) -> Result<ConfirmPage<'a>, Error> {
    check_list(list)?;
    check_time(now)?;
    Ok(ConfirmPage {
        list,
        digest: keys.confirm_digest(list, &link.token),
        now,
        valid_seconds: policy.valid_seconds(),
    })
}

impl ConfirmPage<'_> {
    /// [`CONFIRM_PAGE`] with its parameters. It changes nothing.
    pub fn statement(&self) -> Statement<'_> {
        Statement::new(
            CONFIRM_PAGE,
            vec![
                Value::Blob(&self.digest),
                Value::Text(self.list),
                Value::Integer(self.now),
                Value::Integer(self.valid_seconds),
            ],
        )
    }

    /// The decision from the rows `(confirmed, name)` of
    /// [`Self::statement`], or `Err(())` when it failed.
    ///
    /// | Rows | Decision |
    /// | --- | --- |
    /// | none | [`ConfirmPageDecision::LinkDoesNotWork`] |
    /// | `[(0, name)]` | [`ConfirmPageDecision::Ask`] with the name |
    /// | `[(1, _)]` | [`ConfirmPageDecision::AlreadyConfirmed`] |
    /// | anything else, or `Err` | [`ConfirmPageDecision::Unavailable`] |
    pub fn decide(&self, rows: Result<Vec<(i64, Option<String>)>, ()>) -> ConfirmPageDecision {
        match rows.as_deref() {
            Ok([]) => ConfirmPageDecision::LinkDoesNotWork,
            Ok([(0, name)]) => ConfirmPageDecision::Ask { name: name.clone() },
            Ok([(1, _)]) => ConfirmPageDecision::AlreadyConfirmed,
            Ok(_) | Err(()) => ConfirmPageDecision::Unavailable,
        }
    }
}

/// What the confirm page shows. Deliberately without `Debug`: it can hold a
/// name.
pub enum ConfirmPageDecision {
    /// The link works. Show a `<form method="post">` with a name field
    /// filled with `name` (the person can change or clear it), the consent
    /// sentence of the app, and the button. Its `POST` gives the field and
    /// the version of that sentence to [`crate::Consent::new`].
    Ask {
        /// The name of the newest subscribe, a suggestion that a stranger
        /// may have typed.
        name: Option<String>,
    },
    /// "You are already on the list." No button.
    AlreadyConfirmed,
    /// "This link does not work any more. Subscribe again to get a new
    /// one." No button.
    LinkDoesNotWork,
    /// The storage failed: "Try again later."
    Unavailable,
}
