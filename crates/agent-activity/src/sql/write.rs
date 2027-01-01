//! The insert of a record, and the prune of old ones.

use super::{Statement, Value, rows, scope};
use crate::{Action, Error, MAX_NAME_BYTES, MAX_TARGET_BYTES, MAX_WORD_BYTES, check};

/// Adds one record. `?1` app, `?2` principal, `?3` time, `?4` token id, `?5`
/// token name, `?6` tool, `?7` interface, `?8` outcome, `?9` effect, `?10`
/// target or `NULL`.
pub const INSERT_ACTIVITY: &str = "INSERT INTO agent_activity \
(app, principal, at, token_id, token_name, tool, interface, outcome, effect, target) \
VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)";

/// Removes the oldest records of one app that are older than `?2`, at most
/// `?3` rows. `?1` app.
pub const PRUNE_ACTIVITY: &str = "DELETE FROM agent_activity WHERE id IN \
(SELECT id FROM agent_activity WHERE app = ?1 AND at < ?2 ORDER BY at LIMIT ?3)";

/// Looks at the first `?4` records of one principal and removes the ones that
/// are older than `?3`. `?1` app, `?2` principal.
pub const PRUNE_PRINCIPAL_ACTIVITY: &str = "DELETE FROM agent_activity WHERE at < ?3 AND id IN \
(SELECT id FROM agent_activity WHERE app = ?1 AND principal = ?2 ORDER BY id LIMIT ?4)";

/// [`INSERT_ACTIVITY`] for `action`. Only a wrong app, principal, time or
/// token id is an error. A long token name, tool, interface, outcome or
/// target is cut and ends with `…`.
pub fn insert<'a>(action: &Action<'a>) -> Result<Statement<'a>, Error> {
    let text = |value, max| Value::Text(check::kept(value, max));
    let target = action.target.filter(|target| !target.is_empty());
    Ok(Statement::new(
        INSERT_ACTIVITY,
        vec![
            scope(action.app)?,
            scope(action.principal)?,
            Value::Integer(check::time(action.at)?),
            Value::Integer(check::id(action.token_id)?),
            text(action.token_name, MAX_NAME_BYTES),
            text(action.tool, MAX_WORD_BYTES),
            text(action.interface, MAX_WORD_BYTES),
            text(action.outcome, MAX_WORD_BYTES),
            Value::Text(action.effect.as_str().into()),
            target.map_or(Value::Null, |target| text(target, MAX_TARGET_BYTES)),
        ],
    ))
}

/// [`PRUNE_ACTIVITY`]: removes the records of every principal of `app` from
/// before `before` (Unix seconds), at most `limit` rows (1 to
/// [`super::MAX_ROWS`]). For a cron trigger. When the number of changed rows
/// is `limit`, there can be more: run it again.
pub fn prune(app: &str, before: i64, limit: u32) -> Result<Statement<'_>, Error> {
    Ok(Statement::new(
        PRUNE_ACTIVITY,
        vec![
            scope(app)?,
            Value::Integer(check::time(before)?),
            rows(limit)?,
        ],
    ))
}

/// [`PRUNE_PRINCIPAL_ACTIVITY`]: the same for one principal only. For an
/// account that closes, give the largest time
/// (`LATEST_UNIX_SECONDS - 1`), and run it again while it changes `limit`
/// rows.
pub fn prune_principal<'a>(
    app: &'a str,
    principal: &'a str,
    before: i64,
    limit: u32,
) -> Result<Statement<'a>, Error> {
    Ok(Statement::new(
        PRUNE_PRINCIPAL_ACTIVITY,
        vec![
            scope(app)?,
            scope(principal)?,
            Value::Integer(check::time(before)?),
            rows(limit)?,
        ],
    ))
}
