//! The pages that the owner reads.

use super::{Statement, Value, rows, scope};
use crate::{Error, MAX_ID, check};

/// One page of the records of one principal, newest first. `?1` app, `?2`
/// principal, `?3` cursor: only ids below it, `?4` the most rows. Returns
/// `id`, `at`, `token_id`, `token_name`, `tool`, `interface`, `outcome`,
/// `effect` and `target`.
pub const LIST_ACTIVITY: &str = "SELECT id, at, token_id, token_name, tool, interface, outcome, \
effect, target FROM agent_activity WHERE app = ?1 AND principal = ?2 AND id < ?3 \
ORDER BY id DESC LIMIT ?4";

/// [`LIST_ACTIVITY`] for one token of the principal. `?1` app, `?2`
/// principal, `?3` token id, `?4` cursor, `?5` the most rows.
pub const LIST_TOKEN_ACTIVITY: &str = "SELECT id, at, token_id, token_name, tool, interface, \
outcome, effect, target FROM agent_activity \
WHERE app = ?1 AND principal = ?2 AND token_id = ?3 AND id < ?4 ORDER BY id DESC LIMIT ?5";

/// [`LIST_ACTIVITY`] for `principal`: at most `limit` rows (1 to
/// [`super::MAX_ROWS`]). `before` is `None` for the first page, and then the
/// `id` of the last row of the page before. A page with fewer rows than
/// `limit` is the last one.
///
/// Take `principal` from the signed-in session, never from the request.
/// `before` may come from the request: it gives no row of another principal.
pub fn list<'a>(
    app: &'a str,
    principal: &'a str,
    before: Option<i64>,
    limit: u32,
) -> Result<Statement<'a>, Error> {
    Ok(Statement::new(
        LIST_ACTIVITY,
        vec![
            scope(app)?,
            scope(principal)?,
            cursor(before)?,
            rows(limit)?,
        ],
    ))
}

/// [`LIST_TOKEN_ACTIVITY`] for the token `token_id` of `principal`, in pages
/// as [`list`] does. The token can be revoked; its records stay.
pub fn list_for_token<'a>(
    app: &'a str,
    principal: &'a str,
    token_id: i64,
    before: Option<i64>,
    limit: u32,
) -> Result<Statement<'a>, Error> {
    Ok(Statement::new(
        LIST_TOKEN_ACTIVITY,
        vec![
            scope(app)?,
            scope(principal)?,
            Value::Integer(check::id(token_id)?),
            cursor(before)?,
            rows(limit)?,
        ],
    ))
}

/// The id that every row of the page is below.
fn cursor(before: Option<i64>) -> Result<Value<'static>, Error> {
    Ok(Value::Integer(check::id(before.unwrap_or(MAX_ID))?))
}
