//! The redemption transaction: consume one challenge and rotate the session.

use crate::bearer::{as_i64, decode_hex, new_bearer, now_unix_seconds, session_digest};
use crate::{RedeemOutcome, RedeemRequest, StorageError};
use passwordless_auth::{ChallengeKeys, ChallengeRecord, Refusal, Transition, evaluate};
use sqlx::{Row, Sqlite, SqlitePool, Transaction};

/// Authoritatively consumes a proof and rotates a currently authorized session.
pub async fn redeem_and_rotate(
    pool: &SqlitePool,
    keys: &ChallengeKeys,
    request: RedeemRequest<'_>,
) -> RedeemOutcome {
    redeem_inner(pool, keys, request, TestHook::None).await
}

/// Fault-injection points for the rollback and cancellation tests. Outside
/// tests the only variant is `None`, so production code has no hook.
#[derive(Default)]
pub(crate) enum TestHook {
    #[default]
    None,
    #[cfg(test)]
    FailAfterConsumption,
    #[cfg(test)]
    FailAfterSessionInsert,
    #[cfg(test)]
    PauseBeforeCommit {
        reached: tokio::sync::oneshot::Sender<()>,
        release: std::sync::Arc<tokio::sync::Notify>,
    },
}

pub(crate) async fn redeem_inner(
    pool: &SqlitePool,
    keys: &ChallengeKeys,
    request: RedeemRequest<'_>,
    hook: TestHook,
) -> RedeemOutcome {
    // Outside tests `TestHook` has only `None`; this irrefutable match states it.
    #[cfg(not(test))]
    let TestHook::None = hook;
    // Pool::begin_with owns its acquired connection for the Transaction's life.
    let mut tx = match pool.begin_with("BEGIN IMMEDIATE").await {
        Ok(tx) => tx,
        Err(_) => return RedeemOutcome::Unavailable,
    };
    let fresh_now = now_unix_seconds();
    let record =
        match load_challenge(&mut tx, request.app, request.purpose, request.challenge_id).await {
            Ok(Some(record)) => record,
            Ok(None) => return RedeemOutcome::Refused(Refusal::ScopeMismatch),
            Err(_) => return RedeemOutcome::Unavailable,
        };
    match evaluate(
        keys,
        &record,
        request.app,
        request.purpose,
        request.challenge_id,
        request.proof,
        fresh_now,
    ) {
        Transition::Refused(reason) => RedeemOutcome::Refused(reason),
        Transition::Invalid {
            expected_revision,
            next_revision,
            next_attempts,
        } => {
            let updated = sqlx::query(
                r#"UPDATE passwordless_challenges
                   SET attempts = ?, revision = ?
                   WHERE app = ? AND purpose = ? AND identifier = ?
                     AND revision = ? AND consumed_at IS NULL
                     AND expires_at > ? AND attempts < attempt_limit"#,
            )
            .bind(i64::from(next_attempts))
            .bind(as_i64(next_revision))
            .bind(request.app)
            .bind(request.purpose)
            .bind(request.challenge_id)
            .bind(as_i64(expected_revision))
            .bind(fresh_now)
            .execute(&mut *tx)
            .await;
            if !matches!(updated, Ok(result) if result.rows_affected() == 1) {
                return RedeemOutcome::Contended;
            }
            if record.expires_at() <= now_unix_seconds() {
                return RedeemOutcome::Refused(Refusal::Expired);
            }
            match tx.commit().await {
                Ok(()) => RedeemOutcome::InvalidProof {
                    attempts: next_attempts,
                },
                Err(_) => RedeemOutcome::CommitUnknown,
            }
        }
        Transition::Proven(proposal) => {
            let current_digest = session_digest(request.current_session_token.as_bytes());
            let current = sqlx::query(
                r#"SELECT id, principal, expires_at FROM browser_sessions
                   WHERE app = ? AND token_digest = ? AND authorized = 1
                     AND retired_at IS NULL AND expires_at > ?"#,
            )
            .bind(request.app)
            .bind(current_digest.as_slice())
            .bind(fresh_now)
            .fetch_optional(&mut *tx)
            .await;
            let current = match current {
                Ok(Some(row)) => row,
                Ok(None) => return RedeemOutcome::AuthorizationDenied,
                Err(_) => return RedeemOutcome::Unavailable,
            };
            let session_id: i64 = match current.try_get("id") {
                Ok(value) => value,
                Err(_) => return RedeemOutcome::Unavailable,
            };
            let session_principal: String = match current.try_get("principal") {
                Ok(value) => value,
                Err(_) => return RedeemOutcome::Unavailable,
            };
            let current_expires_at: i64 = match current.try_get("expires_at") {
                Ok(value) => value,
                Err(_) => return RedeemOutcome::Unavailable,
            };
            if session_principal != record.principal() {
                return RedeemOutcome::AuthorizationDenied;
            }
            let consumed = sqlx::query(
                r#"UPDATE passwordless_challenges
                   SET consumed_at = ?, revision = ?
                   WHERE app = ? AND purpose = ? AND identifier = ?
                     AND revision = ? AND consumed_at IS NULL
                     AND expires_at > ? AND attempts < attempt_limit"#,
            )
            .bind(proposal.consumed_at())
            .bind(as_i64(proposal.next_revision()))
            .bind(request.app)
            .bind(request.purpose)
            .bind(request.challenge_id)
            .bind(as_i64(proposal.expected_revision()))
            .bind(fresh_now)
            .execute(&mut *tx)
            .await;
            if !matches!(consumed, Ok(result) if result.rows_affected() == 1) {
                return RedeemOutcome::Contended;
            }
            #[cfg(test)]
            if matches!(&hook, TestHook::FailAfterConsumption) {
                return RedeemOutcome::Unavailable;
            }
            let retired = sqlx::query(
                r#"UPDATE browser_sessions SET retired_at = ?
                   WHERE id = ? AND app = ? AND authorized = 1
                     AND retired_at IS NULL AND expires_at > ?"#,
            )
            .bind(fresh_now)
            .bind(session_id)
            .bind(request.app)
            .bind(fresh_now)
            .execute(&mut *tx)
            .await;
            if !matches!(retired, Ok(result) if result.rows_affected() == 1) {
                return RedeemOutcome::AuthorizationDenied;
            }
            let bearer = match new_bearer() {
                Ok(value) => value,
                Err(_) => return RedeemOutcome::Unavailable,
            };
            let replacement_expiry = request.requested_session_expires_at.min(current_expires_at);
            let inserted = sqlx::query(
                r#"INSERT INTO browser_sessions
                   (app, principal, token_digest, csrf_state, authorized, expires_at)
                   VALUES (?, ?, ?, ?, 1, ?)"#,
            )
            .bind(request.app)
            .bind(record.principal())
            .bind(session_digest(bearer.token.as_bytes()).to_vec())
            .bind(match decode_hex(&bearer.csrf) {
                Some(bytes) => bytes.to_vec(),
                None => return RedeemOutcome::Unavailable,
            })
            .bind(replacement_expiry)
            .execute(&mut *tx)
            .await;
            let replacement_id = match inserted {
                Ok(result) => result.last_insert_rowid(),
                Err(_) => return RedeemOutcome::Unavailable,
            };
            let cause = sqlx::query(
                r#"INSERT INTO authentication_causes(app, challenge_id, session_id)
                   VALUES (?, ?, ?)"#,
            )
            .bind(request.app)
            .bind(request.challenge_id)
            .bind(replacement_id)
            .execute(&mut *tx)
            .await;
            if cause.is_err() {
                return RedeemOutcome::Contended;
            }
            #[cfg(test)]
            if matches!(&hook, TestHook::FailAfterSessionInsert) {
                return RedeemOutcome::Unavailable;
            }
            // This fresh read occurs after every write and possible lock wait.
            let final_now = now_unix_seconds();
            if record.expires_at() <= final_now
                || current_expires_at <= final_now
                || replacement_expiry <= final_now
            {
                return RedeemOutcome::Refused(Refusal::Expired);
            }
            #[cfg(test)]
            if let TestHook::PauseBeforeCommit { reached, release } = hook {
                let _ = reached.send(());
                release.notified().await;
            }
            match tx.commit().await {
                Ok(()) => RedeemOutcome::Authenticated(bearer),
                Err(_) => RedeemOutcome::CommitUnknown,
            }
        }
    }
}

async fn load_challenge(
    tx: &mut Transaction<'_, Sqlite>,
    app: &str,
    purpose: &str,
    identifier: &str,
) -> Result<Option<ChallengeRecord>, StorageError> {
    let row = sqlx::query(
        r#"SELECT app, principal, purpose, identifier, revision, code_digest,
                  link_digest, expires_at, attempts, attempt_limit, consumed_at
           FROM passwordless_challenges
           WHERE app = ? AND purpose = ? AND identifier = ?"#,
    )
    .bind(app)
    .bind(purpose)
    .bind(identifier)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|_| StorageError::Unavailable)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let code: Vec<u8> = row
        .try_get("code_digest")
        .map_err(|_| StorageError::InvalidRecord)?;
    let link: Vec<u8> = row
        .try_get("link_digest")
        .map_err(|_| StorageError::InvalidRecord)?;
    let revision: i64 = row
        .try_get("revision")
        .map_err(|_| StorageError::InvalidRecord)?;
    let attempts: i64 = row
        .try_get("attempts")
        .map_err(|_| StorageError::InvalidRecord)?;
    let attempt_limit: i64 = row
        .try_get("attempt_limit")
        .map_err(|_| StorageError::InvalidRecord)?;
    ChallengeRecord::restore(
        row.try_get("app")
            .map_err(|_| StorageError::InvalidRecord)?,
        row.try_get("principal")
            .map_err(|_| StorageError::InvalidRecord)?,
        row.try_get("purpose")
            .map_err(|_| StorageError::InvalidRecord)?,
        row.try_get("identifier")
            .map_err(|_| StorageError::InvalidRecord)?,
        u64::try_from(revision).map_err(|_| StorageError::InvalidRecord)?,
        code.try_into().map_err(|_| StorageError::InvalidRecord)?,
        link.try_into().map_err(|_| StorageError::InvalidRecord)?,
        row.try_get("expires_at")
            .map_err(|_| StorageError::InvalidRecord)?,
        u32::try_from(attempts).map_err(|_| StorageError::InvalidRecord)?,
        u32::try_from(attempt_limit).map_err(|_| StorageError::InvalidRecord)?,
        row.try_get("consumed_at")
            .map_err(|_| StorageError::InvalidRecord)?,
    )
    .map(Some)
    .map_err(|_| StorageError::InvalidRecord)
}
