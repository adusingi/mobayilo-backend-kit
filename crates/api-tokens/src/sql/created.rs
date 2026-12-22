//! The statements of one create and the reader of their results
//! (review 20, L1 and M3).

use super::{Statement, Value};
use crate::Error;
use crate::check;

/// After an unknown outcome of a create: finds the new token by the digest
/// of the token that the host made, only while it is active. `?1` app,
/// `?2` principal, `?3` digest. Returns `id`; one row: stored and active.
pub const FIND_NEW_TOKEN: &str = "SELECT id FROM api_tokens \
WHERE app = ?1 AND principal = ?2 AND digest = ?3 AND revoked_at IS NULL";

/// One create from [`super::create`]: its statements, for ONE D1 `batch`,
/// and the reader of their results. It keeps the digest of the new token,
/// so that after an unknown outcome the host can ask whether it was stored
/// ([`Self::find_new`]). Deliberately without `Debug` and `Clone`.
pub struct Create<'a> {
    pub(crate) statements: Vec<Statement<'a>>,
    pub(crate) app: &'a str,
    pub(crate) principal: &'a str,
    pub(crate) digest: &'a [u8; 32],
}

impl<'a> Create<'a> {
    /// The statements, in order, for ONE D1 `batch` (or one SQLite
    /// transaction): one for [`super::CreateMode::AtMost`], two for
    /// [`super::CreateMode::Replace`].
    pub fn statements(&self) -> &[Statement<'a>] {
        &self.statements
    }

    /// Reads the results of the batch: `ids` holds, for **each** statement
    /// in order, the `id` values of its rows. `Some(id)`: stored; show the
    /// token once. `None`: not stored (the limit is reached, or the tokens
    /// changed since the page was shown); show no token. An `ids` with
    /// another number of results than [`Self::statements`] (for example
    /// only the last result) is [`Error::InvalidInput`], as is more than
    /// one row or an id out of range.
    ///
    /// Use it only for a batch whose outcome is known. After an error, a
    /// timeout or a lost reply, "no row" from a second run of the same batch
    /// means "maybe stored, and the older tokens maybe revoked": run
    /// [`Self::find_new`] instead.
    pub fn stored_id(&self, ids: &[&[i64]]) -> Result<Option<i64>, Error> {
        if ids.len() != self.statements.len() {
            return Err(Error::InvalidInput);
        }
        match ids[0] {
            [] => Ok(None),
            [id] => check::id(*id).map(Some),
            _ => Err(Error::InvalidInput),
        }
    }

    /// [`FIND_NEW_TOKEN`] for the new token of this create: run it as one
    /// statement after an unknown outcome, and read it with
    /// [`Self::found_new_id`]. It tells "stored" from "not stored" by the
    /// digest of the host's own token, which no other request has.
    pub fn find_new(&self) -> Statement<'a> {
        Statement::new(
            FIND_NEW_TOKEN,
            vec![
                Value::Text(self.app),
                Value::Text(self.principal),
                Value::Blob(self.digest),
            ],
        )
    }

    /// Reads the `id` values of the rows of [`Self::find_new`]. `Some(id)`:
    /// the token is stored and active (and for a replace, the older tokens
    /// are revoked); the host may show the token that it still holds.
    /// `None`: not stored, or already revoked; show no token, never retry
    /// with it, and show the list. More than one row or a bad id:
    /// [`Error::InvalidInput`].
    pub fn found_new_id(&self, ids: &[i64]) -> Result<Option<i64>, Error> {
        match ids {
            [] => Ok(None),
            [id] => check::id(*id).map(Some),
            _ => Err(Error::InvalidInput),
        }
    }
}
