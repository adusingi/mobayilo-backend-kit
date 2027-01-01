//! One function per operation of the contract, each one D1 unit (one
//! statement or one batch).

use crate::HostError;
use crate::store::{changes, rows, run_batch};
use api_tokens::sql::{self, ActiveToken, CreateMode, FoundRow, TouchInterval};
use api_tokens::{NewToken, Permissions, PresentedToken, TokenDigest, TokenFormat};
use sqlx::{Row, SqlitePool};

/// Makes a token for `principal` with `permissions` and stores it with
/// `mode`, as one unit.
/// `Ok(None)`: the limit is reached, or (for a replace) the active tokens
/// changed; nothing was stored and nothing may be shown. `Ok(Some((id, token)))`: show [`NewToken::reveal`] once.
#[allow(
    clippy::too_many_arguments,
    reason = "a reference keeps each input visible"
)]
pub async fn create_token(
    pool: &SqlitePool,
    format: &TokenFormat,
    app: &str,
    principal: &str,
    name: &str,
    permissions: &Permissions,
    mode: CreateMode,
    now: i64,
) -> Result<Option<(i64, NewToken)>, HostError> {
    let token = format.generate()?;
    let create = sql::create(app, principal, &token, name, permissions, mode, now)?;
    let results = run_batch(pool, create.statements()).await?;
    let ids = results
        .iter()
        .map(|rows| rows.iter().map(|row| row.try_get("id")).collect())
        .collect::<Result<Vec<Vec<i64>>, sqlx::Error>>()
        .map_err(|_| HostError::Unavailable)?;
    let ids: Vec<&[i64]> = ids.iter().map(Vec::as_slice).collect();
    Ok(create.stored_id(&ids)?.map(|id| (id, token)))
}

/// Finds the active token that `presented` names in `app` (one statement).
pub async fn find(
    pool: &SqlitePool,
    app: &str,
    presented: &PresentedToken,
) -> Result<Option<ActiveToken>, HostError> {
    let lookup = sql::find_active(app, presented)?;
    let found = rows(pool, &lookup.statement()).await?;
    let Some(row) = found.first() else {
        return Ok(None);
    };
    let read = |row: &sqlx::sqlite::SqliteRow| -> Result<FoundRow, sqlx::Error> {
        Ok(FoundRow {
            id: row.try_get("id")?,
            principal: row.try_get("principal")?,
            name: row.try_get("name")?,
            digest: row.try_get("digest")?,
            last_used_at: row.try_get("last_used_at")?,
            permissions: row.try_get("permissions")?,
        })
    };
    let row = read(row).map_err(|_| HostError::Unavailable)?;
    Ok(Some(lookup.accepted(row)?))
}

/// Touches "last used" of `token` (one guarded statement, or nothing
/// inside the interval). Returns the number of changed rows.
pub async fn touch(
    pool: &SqlitePool,
    app: &str,
    token: &ActiveToken,
    every: TouchInterval,
    now: i64,
) -> Result<u64, HostError> {
    match sql::touch(app, token, every, now)? {
        Some(statement) => changes(pool, &statement).await,
        None => Ok(0),
    }
}

/// A request with headers: read the token (refused before any lookup when
/// malformed), find it, then touch it. `Ok(None)`: no token, or no active
/// token; refuse with 401.
#[allow(
    clippy::too_many_arguments,
    reason = "a reference keeps each input visible"
)]
pub async fn authenticate(
    pool: &SqlitePool,
    format: &TokenFormat,
    app: &str,
    authorization: Option<&str>,
    x_api_key: Option<&str>,
    every: TouchInterval,
    now: i64,
) -> Result<Option<ActiveToken>, HostError> {
    let Some(presented) = format.from_headers(authorization, x_api_key)? else {
        return Ok(None);
    };
    let Some(token) = find(pool, app, &presented).await? else {
        return Ok(None);
    };
    touch(pool, app, &token, every, now).await?;
    Ok(Some(token))
}

/// One row of the list of a principal's tokens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenInfo {
    /// Row id (the revoke form sends it).
    pub id: i64,
    /// The owner's name for it.
    pub name: String,
    /// The prefix and the first characters.
    pub hint: String,
    /// Unix seconds.
    pub created_at: i64,
    /// Unix seconds, `None`: never used.
    pub last_used_at: Option<i64>,
    /// Unix seconds, `None`: active.
    pub revoked_at: Option<i64>,
    /// What it may do.
    pub permissions: Permissions,
}

/// The tokens of `principal`, newest first (one statement).
pub async fn list_tokens(
    pool: &SqlitePool,
    app: &str,
    principal: &str,
) -> Result<Vec<TokenInfo>, HostError> {
    let found = rows(pool, &sql::list(app, principal)?).await?;
    found
        .iter()
        .map(|row| {
            Ok(TokenInfo {
                id: row.try_get("id")?,
                name: row.try_get("name")?,
                hint: row.try_get("hint")?,
                created_at: row.try_get("created_at")?,
                last_used_at: row.try_get("last_used_at")?,
                revoked_at: row.try_get("revoked_at")?,
                permissions: Permissions::from_stored(row.try_get("permissions")?),
            })
        })
        .collect::<Result<_, sqlx::Error>>()
        .map_err(|_| HostError::Unavailable)
}

/// Replaces the permissions of the token `id` of `principal` (one
/// statement). Returns the number of changed rows: 0 when the token is not
/// active or not theirs.
pub async fn set_permissions(
    pool: &SqlitePool,
    app: &str,
    principal: &str,
    id: i64,
    permissions: &Permissions,
) -> Result<u64, HostError> {
    changes(
        pool,
        &sql::set_permissions(app, principal, id, permissions)?,
    )
    .await
}

/// Revokes the token `id` of `principal` (one statement). Returns the
/// number of changed rows: 0 when the token is not active or not theirs.
pub async fn revoke(
    pool: &SqlitePool,
    app: &str,
    principal: &str,
    id: i64,
    now: i64,
) -> Result<u64, HostError> {
    changes(pool, &sql::revoke(app, principal, id, now)?).await
}

/// Revokes every active token of `principal` (one statement).
pub async fn revoke_all(
    pool: &SqlitePool,
    app: &str,
    principal: &str,
    now: i64,
) -> Result<u64, HostError> {
    changes(pool, &sql::revoke_all(app, principal, now)?).await
}

/// Imports the digest `hex` (lower-case hex SHA-256 of the full token text)
/// of another system (one statement). `Ok(true)`: inserted; `Ok(false)`:
/// already stored.
#[allow(
    clippy::too_many_arguments,
    reason = "a reference keeps each input visible"
)]
pub async fn import(
    pool: &SqlitePool,
    format: &TokenFormat,
    app: &str,
    principal: &str,
    hex: &str,
    hint: &str,
    name: &str,
    created_at: i64,
) -> Result<bool, HostError> {
    let digest = TokenDigest::from_hex(hex)?;
    let hint = format.hint(hint)?;
    let statement = sql::import(app, principal, &digest, &hint, name, created_at)?;
    Ok(!rows(pool, &statement).await?.is_empty())
}
