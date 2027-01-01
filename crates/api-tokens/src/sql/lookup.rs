//! Statements for a request with a token: find it, then touch "last used".

use super::{Statement, Value};
use crate::digest::PresentedToken;
use crate::{Error, Permissions, check};
use std::time::Duration;

/// Finds the active token with this digest in this app. `?1` app, `?2`
/// digest. Returns `id`, `principal`, `name`, `digest`, `last_used_at`,
/// `permissions`; give the row to [`FindActive::accepted`]. A revoked token
/// is not found.
pub const FIND_ACTIVE_TOKEN: &str = "SELECT id, principal, name, digest, last_used_at, permissions \
FROM api_tokens WHERE app = ?1 AND digest = ?2 AND revoked_at IS NULL";

/// Writes "last used", guarded: only on an active token, and only when the
/// last write is at least the interval old, so requests at the same time
/// write it once. `?1` id, `?2` app, `?3` now, `?4` interval in seconds.
pub const TOUCH_TOKEN: &str = "UPDATE api_tokens SET last_used_at = ?3 \
WHERE id = ?1 AND app = ?2 AND revoked_at IS NULL \
AND (last_used_at IS NULL OR last_used_at <= ?3 - ?4)";

/// The default [`TouchInterval`]: one hour.
pub const DEFAULT_TOUCH_INTERVAL: Duration = Duration::from_secs(60 * 60);
/// The longest [`TouchInterval`]: 30 days.
pub const MAX_TOUCH_INTERVAL: Duration = Duration::from_secs(30 * 86_400);

/// How often "last used" is written at most: 1 second to
/// [`MAX_TOUCH_INTERVAL`], in whole seconds. A host setting: a longer
/// interval saves D1 row writes, a shorter one shows the use more exactly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TouchInterval(i64);

impl TouchInterval {
    /// An interval of `every`. Zero, a fraction of a second or more than
    /// [`MAX_TOUCH_INTERVAL`] is [`Error::InvalidTime`].
    pub fn new(every: Duration) -> Result<Self, Error> {
        let whole = every.subsec_nanos() == 0;
        let fits = (Duration::from_secs(1)..=MAX_TOUCH_INTERVAL).contains(&every);
        let seconds = i64::try_from(every.as_secs()).map_err(|_| Error::InvalidTime)?;
        (whole && fits)
            .then_some(Self(seconds))
            .ok_or(Error::InvalidTime)
    }
}

impl Default for TouchInterval {
    fn default() -> Self {
        Self(i64::try_from(DEFAULT_TOUCH_INTERVAL.as_secs()).unwrap_or(3_600))
    }
}

/// The lookup of one presented token: the statement, and the check of the
/// row that it returns.
pub struct FindActive<'a> {
    app: &'a str,
    presented: &'a PresentedToken,
}

/// [`FIND_ACTIVE_TOKEN`] for `presented` in `app`. Run
/// [`FindActive::statement`] as one statement.
pub fn find_active<'a>(
    app: &'a str,
    presented: &'a PresentedToken,
) -> Result<FindActive<'a>, Error> {
    Ok(FindActive {
        app: check::scope(app)?,
        presented,
    })
}

impl<'a> FindActive<'a> {
    /// The statement with its parameters.
    pub fn statement(&self) -> Statement<'a> {
        Statement::new(
            FIND_ACTIVE_TOKEN,
            vec![Value::Text(self.app), Value::Blob(&self.presented.digest)],
        )
    }

    /// The token of the row that [`FindActive::statement`] returned. The
    /// stored digest is compared with the presented one in constant time
    /// (`subtle`); a row that does not match, or has an invalid id or time,
    /// is an error. A damaged text of permissions is no error: the token has
    /// no permission ([`Permissions::from_stored`]). No row: refuse the
    /// request (401) with one message.
    pub fn accepted(&self, row: FoundRow) -> Result<ActiveToken, Error> {
        if !self.presented.matches(&row.digest) {
            return Err(Error::InvalidDigest);
        }
        let last_used_at = row.last_used_at.map(check::time).transpose()?;
        Ok(ActiveToken {
            id: check::id(row.id)?,
            principal: row.principal,
            name: row.name,
            last_used_at,
            permissions: Permissions::from_stored(&row.permissions),
        })
    }
}

/// The columns of the row of [`FIND_ACTIVE_TOKEN`], as the host read them.
/// D1 returns the BLOB as an array of numbers; a `Vec<u8>` field read with
/// `serde` accepts it. It deliberately has no `Debug`.
pub struct FoundRow {
    /// Column `id`.
    pub id: i64,
    /// Column `principal`.
    pub principal: String,
    /// Column `name`.
    pub name: String,
    /// Column `digest`.
    pub digest: Vec<u8>,
    /// Column `last_used_at`.
    pub last_used_at: Option<i64>,
    /// Column `permissions`.
    pub permissions: String,
}

/// An active token that a request presented. It deliberately has no
/// `Debug`: the principal can be an email address.
pub struct ActiveToken {
    id: i64,
    principal: String,
    name: String,
    last_used_at: Option<i64>,
    permissions: Permissions,
}

impl ActiveToken {
    /// The row id.
    pub fn id(&self) -> i64 {
        self.id
    }

    /// The principal that owns the token: the request acts for it.
    pub fn principal(&self) -> &str {
        &self.principal
    }

    /// The name that the owner gave the token, for a page or a record that
    /// says which agent did something. Two tokens can have the same name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The last write of "last used", in Unix seconds (`None`: never used).
    pub fn last_used_at(&self) -> Option<i64> {
        self.last_used_at
    }

    /// The permissions of the token.
    pub fn permissions(&self) -> &Permissions {
        &self.permissions
    }

    /// Whether the token has exactly this permission. `write` does not
    /// include `read`. An active token without the permission is known but
    /// may not do this: answer 403, not 401.
    pub fn allows(&self, permission: &str) -> bool {
        self.permissions.allows(permission)
    }
}

/// [`TOUCH_TOKEN`] for `token`, or `None` when its last write is younger
/// than `every`, so the host saves the write. Run it as one statement,
/// after the request was accepted; a failure of it need not fail the
/// request. A token that was revoked after the lookup is not touched.
pub fn touch<'a>(
    app: &'a str,
    token: &ActiveToken,
    every: TouchInterval,
    now: i64,
) -> Result<Option<Statement<'a>>, Error> {
    let app = check::scope(app)?;
    let now = check::time(now)?;
    if token.last_used_at.is_some_and(|last| last > now - every.0) {
        return Ok(None);
    }
    Ok(Some(Statement::new(
        TOUCH_TOKEN,
        vec![
            Value::Integer(token.id),
            Value::Text(app),
            Value::Integer(now),
            Value::Integer(every.0),
        ],
    )))
}
