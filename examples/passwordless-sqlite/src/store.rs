//! Runs the statements of `passwordless_auth::sql` on SQLite: the schema,
//! the issue batch with the send limits, the confirm-page lookup, and a D1
//! `batch` emulation.

use crate::StorageError;
use passwordless_auth::sql::{self, SendSubject, Statement, Value};
use passwordless_auth::{
    ChallengeKeys, ChallengePolicy, ChallengeRecord, DeliverySecrets, PendingSession, SendLimits,
    SendRefusal, issue, session_digest,
};
use sqlx::sqlite::SqliteArguments;
use sqlx::{Sqlite, SqlitePool};

/// Binds the parameters of a contract statement, in the order `?1`, `?2`, ...
pub(crate) fn bound<'q>(
    statement: &Statement<'_>,
) -> sqlx::query::Query<'q, Sqlite, SqliteArguments> {
    statement
        .params()
        .iter()
        .fold(sqlx::query(statement.sql()), |query, value| match *value {
            Value::Null => query.bind(None::<i64>),
            Value::Integer(number) => query.bind(number),
            Value::Text(text) => query.bind(text.to_owned()),
            Value::Blob(bytes) => query.bind(bytes.to_vec()),
        })
}

/// Creates the schema of the storage contract ([`sql::SCHEMA`]).
pub async fn initialize(pool: &SqlitePool) -> Result<(), StorageError> {
    sqlx::raw_sql(sql::SCHEMA)
        .execute(pool)
        .await
        .map(|_| ())
        .map_err(|_| StorageError::Unavailable)
}

/// Runs statements the way a D1 `batch` does: in order, in one transaction,
/// with no branch between them; any error rolls back all of them. Returns
/// the changed-row count of each statement.
pub async fn run_batch(
    pool: &SqlitePool,
    statements: &[Statement<'_>],
) -> Result<Vec<u64>, StorageError> {
    let mut tx = pool
        .begin_with("BEGIN IMMEDIATE")
        .await
        .map_err(|_| StorageError::Unavailable)?;
    let mut changes = Vec::with_capacity(statements.len());
    for statement in statements {
        let result = bound(statement)
            .execute(&mut *tx)
            .await
            .map_err(|_| StorageError::Unavailable)?;
        changes.push(result.rows_affected());
    }
    tx.commit().await.map_err(|_| StorageError::Unavailable)?;
    Ok(changes)
}

/// One "send me a code" request.
pub struct IssueRequest<'a> {
    /// The application scope.
    pub app: &'a str,
    /// The principal to sign in, for example the normalized address.
    pub principal: &'a str,
    /// The purpose, for example `sign-in`.
    pub purpose: &'a str,
    /// Lifetime and attempt limit; the lifetime is also the pending cookie's.
    pub policy: ChallengePolicy,
    /// The send limits.
    pub limits: SendLimits,
    /// The normalized email address, for the send limits.
    pub address: &'a str,
    /// The normalized client identifier, for the send limits.
    pub client: &'a str,
    /// The pending cookie that the browser already holds, if any.
    pub previous_pending_token: Option<&'a str>,
    /// Unix seconds.
    pub now: i64,
}

/// A challenge that may be sent: the row as stored, the secrets for the
/// email, and the pending token for the browser's cookie.
pub struct Issued {
    /// The stored challenge.
    pub record: ChallengeRecord,
    /// The code and link for the email.
    pub secrets: DeliverySecrets,
    /// The pending cookie for the asking browser.
    pub pending: PendingSession,
}

/// Issues one challenge with the issue batch ([`sql::issue`]): the send
/// limit, the supersede of the browser's previous challenge, and the insert,
/// as one atomic unit. Any failure refuses: the limiter fails closed.
pub async fn issue_challenge(
    pool: &SqlitePool,
    keys: &ChallengeKeys,
    request: &IssueRequest<'_>,
) -> Result<Issued, SendRefusal> {
    let unavailable = SendRefusal::LimiterUnavailable;
    let (record, secrets, pending) = issue(
        keys,
        request.policy,
        request.app,
        request.principal,
        request.purpose,
        request.now,
    )
    .map_err(|_| unavailable)?;
    let address = keys.limit_subject(request.app, "address", request.address);
    let client = keys.limit_subject(request.app, "client", request.client);
    let send = SendSubject {
        limits: request.limits,
        address_digest: &address,
        client_digest: &client,
    };
    let previous = request.previous_pending_token.map(session_digest);
    let batch = sql::issue(&record, &send, previous.as_ref(), request.now);
    let changes = run_batch(pool, &batch).await;
    let sent = changes
        .as_ref()
        .ok()
        .and_then(|changes| changes.first().copied());
    if changes
        .as_ref()
        .is_ok_and(|changes| changes.get(2) != sent.as_ref())
    {
        return Err(unavailable);
    }
    match request.limits.decide(sent.ok_or(())) {
        passwordless_auth::SendDecision::Send => Ok(Issued {
            record,
            secrets,
            pending,
        }),
        passwordless_auth::SendDecision::Refuse(refusal) => Err(refusal),
    }
}

/// What the link's confirm page shows and carries: the principal to show
/// (HTML-escaped by the page), and the one-time nonce for the
/// `__Host-sign-in-confirm` cookie and the hidden form field. Deliberately
/// without `Debug`.
pub struct ConfirmPage {
    /// The principal that the page asks about.
    pub principal: String,
    /// The nonce, in the cookie and in the form.
    pub nonce: String,
}

/// Opens the confirm page of a link ([`sql::open_confirm`], one statement),
/// while the challenge can still be used; it needs the id and the token. `None`: show the same neutral
/// "this link no longer works" page for every cause.
pub async fn confirm_page(
    pool: &SqlitePool,
    app: &str,
    purpose: &str,
    challenge_id: &str,
    token: &str,
    now: i64,
) -> Option<ConfirmPage> {
    let page = sql::open_confirm(app, purpose, challenge_id, token, now).ok()?;
    let row = bound(&page.statement()).fetch_optional(pool).await.ok()??;
    Some(ConfirmPage {
        principal: sqlx::Row::try_get(&row, "principal").ok()?,
        nonce: page.nonce().to_owned(),
    })
}
