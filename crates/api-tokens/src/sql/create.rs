//! Statements that insert a token: create (with a limit or a replace) and
//! import.

use super::manage::REVOKE_PRINCIPAL_TOKENS;
use super::{Statement, Value};
use crate::digest::TokenDigest;
use crate::format::{Hint, NewToken};
use crate::{Error, check};

/// The highest limit of active tokens for one principal.
pub const MAX_ACTIVE_LIMIT: u32 = 1_000;

/// Inserts a new token while the principal has fewer active tokens than the
/// limit, in one statement: the count is in the `WHERE` of the insert, so
/// it cannot change between the count and the insert. `?1` app, `?2`
/// principal, `?3` digest, `?4` hint, `?5` name, `?6` now, `?7` limit.
/// Returns `id`; no row: the limit is reached.
pub const CREATE_TOKEN: &str = "INSERT INTO api_tokens \
(app, principal, digest, hint, name, created_at) \
SELECT ?1, ?2, ?3, ?4, ?5, ?6 WHERE (SELECT count(*) FROM api_tokens \
WHERE app = ?1 AND principal = ?2 AND revoked_at IS NULL) < ?7 RETURNING id";

/// Inserts a digest that another system made, unless the digest is already
/// stored (in any app, for any principal): then it changes nothing, so a
/// second run of an import changes nothing. `?1` app, `?2` principal, `?3`
/// digest, `?4` hint, `?5` name, `?6` the creation time of the other system.
/// No limit applies. Returns `id` when it inserted.
pub const IMPORT_TOKEN: &str = "INSERT INTO api_tokens \
(app, principal, digest, hint, name, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
ON CONFLICT(digest) DO NOTHING RETURNING id";

/// How [`create`] treats the active tokens that the principal has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreateMode {
    /// Insert only while the principal has fewer active tokens than this
    /// limit (1 to [`MAX_ACTIVE_LIMIT`]).
    AtMost(u32),
    /// Revoke every active token of the principal and insert the new one,
    /// in one batch: the principal then has exactly one active token.
    Replace,
}

/// The statements that store `token` for `principal`, with its `name` and
/// `now` as the creation time. Run them as ONE D1 `batch` (or one SQLite
/// transaction); [`CreateMode::AtMost`] gives one statement. The last
/// statement returns `id`: one row means stored; no row means the limit is
/// reached, and the token must not be shown. Show the token
/// ([`NewToken::reveal`]) only after this.
///
/// Take `principal` from the signed-in session, never from a form field.
pub fn create<'a>(
    app: &'a str,
    principal: &'a str,
    token: &'a NewToken,
    name: &'a str,
    mode: CreateMode,
    now: i64,
) -> Result<Vec<Statement<'a>>, Error> {
    let limit = match mode {
        CreateMode::AtMost(limit) if (1..=MAX_ACTIVE_LIMIT).contains(&limit) => limit,
        CreateMode::AtMost(_) => return Err(Error::InvalidInput),
        CreateMode::Replace => 1,
    };
    let row = row(app, principal, &token.digest, &token.hint, name, now)?;
    let insert = Statement::new(
        CREATE_TOKEN,
        row.into_iter()
            .chain([Value::Integer(i64::from(limit))])
            .collect(),
    );
    Ok(match mode {
        CreateMode::AtMost(_) => vec![insert],
        CreateMode::Replace => vec![
            Statement::new(
                REVOKE_PRINCIPAL_TOKENS,
                vec![
                    Value::Text(app),
                    Value::Text(principal),
                    Value::Integer(now),
                ],
            ),
            insert,
        ],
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
