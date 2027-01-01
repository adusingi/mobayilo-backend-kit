//! Statements that insert a token: create (with a limit or a guarded
//! replace) and import.

use super::created::Create;
use super::{Statement, Value};
use crate::digest::TokenDigest;
use crate::format::{Hint, NewToken};
use crate::{Error, Permissions, check};

/// The highest limit of active tokens for one principal.
pub const MAX_ACTIVE_LIMIT: u32 = 1_000;

/// Inserts a new token while the principal has fewer active tokens than the
/// limit, in one statement: the count is in the `WHERE` of the insert, so
/// it cannot change between the count and the insert. `?1` app, `?2`
/// principal, `?3` digest, `?4` hint, `?5` name, `?6` now, `?7`
/// permissions, `?8` limit.
/// Returns `id`; no row: the limit is reached. A second run of the same
/// batch after an unknown outcome can also give no row (the first run took
/// the last slot): use [`Create::find_new`].
pub const CREATE_TOKEN: &str = "INSERT INTO api_tokens \
(app, principal, digest, hint, name, created_at, permissions) \
SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7 WHERE (SELECT count(*) FROM api_tokens \
WHERE app = ?1 AND principal = ?2 AND revoked_at IS NULL) < ?8 RETURNING id";

/// Step 1 of [`CreateMode::Replace`]: inserts the new token only while the
/// newest active token of the principal (the highest id) is the one that
/// the owner saw, `?8` (0: the owner saw no active token). The check is in
/// the `WHERE` of the insert. `?1` to `?7` as in [`CREATE_TOKEN`].
/// Returns `id`. No row, for a batch whose outcome is known: the active
/// tokens changed, nothing was stored and nothing was revoked. No row from a
/// second run of the same batch (after an error, a timeout or a lost reply)
/// means "maybe stored, and the older tokens maybe revoked": the first run
/// may have stored, and then the newest token is no longer `?8`. Use
/// [`Create::find_new`] to know.
pub const INSERT_REPLACING_TOKEN: &str = "INSERT INTO api_tokens \
(app, principal, digest, hint, name, created_at, permissions) \
SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7 WHERE (SELECT coalesce(max(id), 0) FROM api_tokens \
WHERE app = ?1 AND principal = ?2 AND revoked_at IS NULL) = ?8 RETURNING id";

/// Step 2 of [`CreateMode::Replace`]: revokes the active tokens of the
/// principal that are older than the token of step 1 (a lower id), only
/// when step 1 inserted it. Without that row the comparison is with `NULL`
/// and revokes nothing. A newer token (of another request after a lost
/// reply, for example) is never revoked. `?1` app, `?2` principal, `?3`
/// now, `?4` the digest of the new token.
pub const REVOKE_REPLACED_TOKENS: &str = "UPDATE api_tokens SET revoked_at = ?3 \
WHERE app = ?1 AND principal = ?2 AND revoked_at IS NULL \
AND id < (SELECT id FROM api_tokens WHERE digest = ?4 \
AND app = ?1 AND principal = ?2 AND revoked_at IS NULL)";

/// Inserts a digest that another system made, unless the digest is already
/// stored (in any app, for any principal): then it changes nothing, so a
/// second run of an import changes nothing. `?1` app, `?2` principal, `?3`
/// digest, `?4` hint, `?5` name, `?6` the creation time of the other system.
/// No limit applies, and the token has no permission. Returns `id` when it
/// inserted.
pub const IMPORT_TOKEN: &str = "INSERT INTO api_tokens \
(app, principal, digest, hint, name, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
ON CONFLICT(digest) DO NOTHING RETURNING id";

/// How [`create`] treats the active tokens that the principal has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreateMode {
    /// Insert only while the principal has fewer active tokens than this
    /// limit (1 to [`MAX_ACTIVE_LIMIT`]).
    AtMost(u32),
    /// Insert the new token and revoke every older active token of the
    /// principal, in one batch, only while the newest active token is
    /// `newest_seen`: the id of the newest active token that the owner saw
    /// (the first active row of [`super::list`]), or `None` when the owner
    /// saw no active token. Else the batch stores nothing and revokes
    /// nothing, also when another request changed the tokens between the
    /// page and this batch. Of two replaces of the same page, one stores.
    Replace {
        /// The id of the newest active token that the owner saw; `None`:
        /// none.
        newest_seen: Option<i64>,
    },
}

/// The create of `token` for `principal`, with its `name`, its
/// `permissions` and `now` as the creation time: a [`Create`] with its
/// statements, for ONE D1 `batch` (or one SQLite transaction), and the
/// reader of their results. Read them with [`Create::stored_id`] (it reads result 0 for both modes); show the
/// token ([`NewToken::reveal`]) only when it gives `Some`. After an unknown
/// outcome use [`Create::find_new`].
///
/// [`CreateMode::AtMost`] gives one statement ([`CREATE_TOKEN`]) and
/// [`CreateMode::Replace`] two ([`INSERT_REPLACING_TOKEN`],
/// [`REVOKE_REPLACED_TOKENS`]).
///
/// Take `principal` from the signed-in session, never from a form field. A
/// replace copies no permission of the older tokens.
pub fn create<'a>(
    app: &'a str,
    principal: &'a str,
    token: &'a NewToken,
    name: &'a str,
    permissions: &'a Permissions,
    mode: CreateMode,
    now: i64,
) -> Result<Create<'a>, Error> {
    let row = row(app, principal, &token.digest, &token.hint, name, now)?;
    let insert = |sql, last: i64| {
        let more = [Value::Text(permissions.as_str()), Value::Integer(last)];
        Statement::new(sql, [&row[..], &more].concat())
    };
    let statements = match mode {
        CreateMode::AtMost(limit) if (1..=MAX_ACTIVE_LIMIT).contains(&limit) => {
            vec![insert(CREATE_TOKEN, i64::from(limit))]
        }
        CreateMode::AtMost(_) => return Err(Error::InvalidInput),
        CreateMode::Replace { newest_seen } => {
            let seen = newest_seen.map_or(Ok(0), check::id)?;
            let revoke =
                Statement::new(REVOKE_REPLACED_TOKENS, vec![row[0], row[1], row[5], row[2]]);
            vec![insert(INSERT_REPLACING_TOKEN, seen), revoke]
        }
    };
    Ok(Create {
        statements,
        app,
        principal,
        digest: &token.digest,
    })
}

/// [`IMPORT_TOKEN`] for a digest of another system
/// ([`TokenDigest::from_hex`]), with its hint
/// ([`crate::TokenFormat::hint`]), name and creation time in Unix seconds.
/// Run it as one statement. One row: inserted. No row: the digest was
/// already stored, by an earlier run or for another app or principal; a
/// host that must know which runs [`super::find_active`].
///
/// An import can leave a principal with more active tokens than the limit
/// of [`CreateMode::AtMost`]; that limit then refuses new tokens until
/// some are revoked.
///
/// An imported token has no permission. Give it one with
/// [`super::set_permissions`] and the returned `id`.
pub fn import<'a>(
    app: &'a str,
    principal: &'a str,
    digest: &'a TokenDigest,
    hint: &'a Hint,
    name: &'a str,
    created_at: i64,
) -> Result<Statement<'a>, Error> {
    let row = row(app, principal, &digest.bytes, hint, name, created_at)?;
    Ok(Statement::new(IMPORT_TOKEN, row.to_vec()))
}

/// The six checked values of a new row, in the order `?1` to `?6`.
fn row<'a>(
    app: &'a str,
    principal: &'a str,
    digest: &'a [u8; 32],
    hint: &'a Hint,
    name: &'a str,
    created_at: i64,
) -> Result<[Value<'a>; 6], Error> {
    Ok([
        Value::Text(check::scope(app)?),
        Value::Text(check::scope(principal)?),
        Value::Blob(digest),
        Value::Text(hint.as_str()),
        Value::Text(check::name(name)?),
        Value::Integer(check::time(created_at)?),
    ])
}
