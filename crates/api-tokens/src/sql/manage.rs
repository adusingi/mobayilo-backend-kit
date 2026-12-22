//! Statements for the owner of tokens: list and revoke.

use super::{Statement, Value};
use crate::{Error, check};

/// Lists the tokens of one principal, active and revoked, newest first.
/// `?1` app, `?2` principal. Returns `id`, `name`, `hint`, `created_at`,
/// `last_used_at`, `revoked_at`; never a digest.
pub const LIST_TOKENS: &str = "SELECT id, name, hint, created_at, last_used_at, revoked_at \
FROM api_tokens WHERE app = ?1 AND principal = ?2 ORDER BY id DESC";

/// Revokes one active token by its id **and** its principal, so one account
/// cannot revoke the token of another. `?1` id, `?2` app, `?3` principal,
/// `?4` now. One changed row: revoked.
pub const REVOKE_TOKEN: &str = "UPDATE api_tokens SET revoked_at = ?4 \
WHERE id = ?1 AND app = ?2 AND principal = ?3 AND revoked_at IS NULL";

/// Revokes every active token of one principal. `?1` app, `?2` principal,
/// `?3` now. Also step 1 of [`super::CreateMode::Replace`].
pub const REVOKE_PRINCIPAL_TOKENS: &str = "UPDATE api_tokens SET revoked_at = ?3 \
WHERE app = ?1 AND principal = ?2 AND revoked_at IS NULL";

/// [`LIST_TOKENS`] for `principal`. Run it as one statement.
pub fn list<'a>(app: &'a str, principal: &'a str) -> Result<Statement<'a>, Error> {
    Ok(Statement::new(
        LIST_TOKENS,
        vec![
            Value::Text(check::scope(app)?),
            Value::Text(check::scope(principal)?),
        ],
    ))
}

/// [`REVOKE_TOKEN`] for the token `id` of `principal`. Take `principal`
/// from the signed-in session that asks (after its CSRF check), never from
/// the form; the `id` may come from the form. Run it as one statement.
pub fn revoke<'a>(
    app: &'a str,
    principal: &'a str,
    id: i64,
    now: i64,
) -> Result<Statement<'a>, Error> {
    Ok(Statement::new(
        REVOKE_TOKEN,
        vec![
            Value::Integer(check::id(id)?),
            Value::Text(check::scope(app)?),
            Value::Text(check::scope(principal)?),
            Value::Integer(check::time(now)?),
        ],
    ))
}

/// [`REVOKE_PRINCIPAL_TOKENS`] for `principal`. Run it as one statement.
pub fn revoke_all<'a>(app: &'a str, principal: &'a str, now: i64) -> Result<Statement<'a>, Error> {
    Ok(Statement::new(
        REVOKE_PRINCIPAL_TOKENS,
        vec![
            Value::Text(check::scope(app)?),
            Value::Text(check::scope(principal)?),
            Value::Integer(check::time(now)?),
        ],
    ))
}
